//! Safe wrappers around `sound.c`.

use anyhow::{Result, anyhow, bail};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::NonNull;

#[allow(non_camel_case_types)]
type am_ptr = *mut c_void;

unsafe extern "C" {
    fn am_dec_open(path: *const c_char, err: *mut c_char, err_len: c_int) -> am_ptr;
    fn am_dec_rate(d: am_ptr) -> c_int;
    fn am_dec_frames(d: am_ptr) -> i64;
    fn am_dec_read(d: am_ptr, out: *mut f32, max: c_int) -> c_int;
    fn am_dec_seek(d: am_ptr, frame: i64) -> c_int;
    fn am_dec_close(d: am_ptr);
    fn am_fingerprint(path: *const c_char, out: *mut i64) -> c_int;
    fn am_rs_new(in_rate: c_int, out_rate: c_int) -> am_ptr;
    fn am_rs_process(s: am_ptr, input: *const f32, in_frames: c_int, out: *mut f32, cap: c_int) -> c_int;
    fn am_rs_free(s: am_ptr);
    fn am_out_open(silent: c_int, err: *mut c_char, err_len: c_int) -> am_ptr;
    fn am_out_close(o: am_ptr);
    fn am_out_rate(o: am_ptr) -> c_int;
    fn am_out_room(o: am_ptr) -> c_int;
    fn am_out_write(o: am_ptr, input: *const f32, frames: c_int) -> c_int;
    fn am_out_set_volume(o: am_ptr, v: f32);
    fn am_out_set_ended(o: am_ptr, v: c_int);
    fn am_out_changed(o: am_ptr) -> c_int;
    fn am_out_played(o: am_ptr) -> u64;
    fn am_out_underruns(o: am_ptr) -> u64;
    fn am_out_play(o: am_ptr);
    fn am_out_pause(o: am_ptr);
    fn am_out_clear(o: am_ptr) -> c_int;
}

fn open(what: &str, f: impl FnOnce(*mut c_char, c_int) -> am_ptr) -> Result<NonNull<c_void>> {
    let mut err = [0 as c_char; 256];
    NonNull::new(f(err.as_mut_ptr(), err.len() as c_int)).ok_or_else(|| {
        let reason = unsafe { CStr::from_ptr(err.as_ptr()) }.to_string_lossy();
        anyhow!("{what}: {reason}")
    })
}

fn url(path: &Path) -> Result<CString> {
    let text = path.to_str().ok_or_else(|| anyhow!("unreadable file name: {}", path.display()))?;
    Ok(CString::new(format!("file:{text}"))?)
}

/// Identifies a file by its audio. Moving, renaming or retagging it doesn't change the answer.
pub fn fingerprint(path: &Path) -> Option<i64> {
    let mut out = 0;
    (unsafe { am_fingerprint(url(path).ok()?.as_ptr(), &mut out) } >= 0).then_some(out)
}

/// Reads one audio file as interleaved stereo `f32` at the file's own sample rate.
pub struct Decoder(NonNull<c_void>);

impl Decoder {
    pub fn open(path: &Path) -> Result<Self> {
        let url = url(path)?;
        open("can't play this file", |e, n| unsafe { am_dec_open(url.as_ptr(), e, n) }).map(Self)
    }
    pub fn rate(&self) -> u32 {
        unsafe { am_dec_rate(self.0.as_ptr()) as u32 }
    }
    /// Length in frames as the file states it. Some files only give an estimate.
    pub fn frames(&self) -> u64 {
        unsafe { am_dec_frames(self.0.as_ptr()).max(0) as u64 }
    }
    /// Fills `out` and returns the number of frames. Zero means the track is over.
    pub fn read(&mut self, out: &mut [f32]) -> Result<usize> {
        match unsafe { am_dec_read(self.0.as_ptr(), out.as_mut_ptr(), (out.len() / 2) as c_int) } {
            n if n >= 0 => Ok(n as usize),
            n => bail!("decoding failed ({n})"),
        }
    }
    pub fn seek(&mut self, frame: u64) -> Result<()> {
        match unsafe { am_dec_seek(self.0.as_ptr(), frame as i64) } {
            n if n >= 0 => Ok(()),
            n => bail!("seeking failed ({n})"),
        }
    }
}
impl Drop for Decoder {
    fn drop(&mut self) {
        unsafe { am_dec_close(self.0.as_ptr()) }
    }
}

pub struct Resampler(NonNull<c_void>);

impl Resampler {
    pub fn new(from: u32, to: u32) -> Result<Self> {
        let raw = unsafe { am_rs_new(from as c_int, to as c_int) };
        NonNull::new(raw).map(Self).ok_or_else(|| anyhow!("can't convert {from} Hz to {to} Hz"))
    }
    /// Converts `input`, appending to `out`. `None` gives back what is still held inside.
    pub fn process(&mut self, input: Option<&[f32]>, out: &mut Vec<f32>) -> Result<()> {
        let mut next = input;
        loop {
            let at = out.len();
            out.resize(at + 2 * 8192, 0.0);
            let (ptr, n) = next.map_or((std::ptr::null(), 0), |i| (i.as_ptr(), (i.len() / 2) as c_int));
            let got = unsafe { am_rs_process(self.0.as_ptr(), ptr, n, out[at..].as_mut_ptr(), 8192) };
            if got < 0 {
                bail!("sample rate conversion failed ({got})");
            }
            out.truncate(at + 2 * got as usize);
            if got < 8192 {
                return Ok(());
            }
            // The output was full, so ask again with no new input to collect the rest.
            next = input.map(|_| &[][..]);
        }
    }
}
impl Drop for Resampler {
    fn drop(&mut self) {
        unsafe { am_rs_free(self.0.as_ptr()) }
    }
}

pub struct Output(NonNull<c_void>);

impl Output {
    pub fn open(silent: bool) -> Result<Self> {
        open("can't open the sound output", |e, n| unsafe { am_out_open(silent as c_int, e, n) }).map(Self)
    }
    pub fn rate(&self) -> u32 {
        unsafe { am_out_rate(self.0.as_ptr()) as u32 }
    }
    pub fn room(&self) -> usize {
        unsafe { am_out_room(self.0.as_ptr()) as usize }
    }
    pub fn write(&self, samples: &[f32]) -> usize {
        unsafe { am_out_write(self.0.as_ptr(), samples.as_ptr(), (samples.len() / 2) as c_int) as usize }
    }
    pub fn set_volume(&self, v: f32) {
        unsafe { am_out_set_volume(self.0.as_ptr(), v) }
    }
    pub fn set_ended(&self, ended: bool) {
        unsafe { am_out_set_ended(self.0.as_ptr(), ended as c_int) }
    }
    /// True once after Windows moved or stopped the output.
    pub fn take_changed(&self) -> bool {
        unsafe { am_out_changed(self.0.as_ptr()) != 0 }
    }
    pub fn played(&self) -> u64 {
        unsafe { am_out_played(self.0.as_ptr()) }
    }
    pub fn underruns(&self) -> u64 {
        unsafe { am_out_underruns(self.0.as_ptr()) }
    }
    pub fn play(&self) {
        unsafe { am_out_play(self.0.as_ptr()) }
    }
    pub fn pause(&self) {
        unsafe { am_out_pause(self.0.as_ptr()) }
    }
    pub fn clear(&self) {
        unsafe { am_out_clear(self.0.as_ptr()) };
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        unsafe { am_out_close(self.0.as_ptr()) }
    }
}
