//! Turns a run of tracks into one unbroken stream of samples at the output's rate.

use crate::ffi::{Decoder, Resampler};
use anyhow::Result;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    /// Chosen by the app, and handed back in events so it knows which entry they are about.
    pub token: u64,
    pub path: PathBuf,
    /// Volume levelling, as a multiplier.
    pub gain: f32,
}

struct Current {
    decoder: Decoder,
    source: Source,
}

/// Where a track begins in the output stream.
#[derive(Clone, Debug)]
pub struct Start {
    pub token: u64,
    /// Output frames made before this track's first sample.
    pub at: u64,
    /// How far into the track that first sample is, in seconds.
    pub offset: f64,
    pub length: f64,
}

pub struct Renderer {
    rate: u32,
    current: Option<Current>,
    resampler: Option<(u32, Resampler)>,
    /// Output frames made so far, and input frames given to the running resampler.
    made: u64,
    resampler_base: u64,
    resampler_in: u64,
    scratch: Vec<f32>,
}

impl Renderer {
    pub fn new(rate: u32) -> Self {
        Self { rate, current: None, resampler: None, made: 0, resampler_base: 0, resampler_in: 0, scratch: vec![0.0; 2 * 4096] }
    }

    /// Makes `source` the track being read, joined directly to whatever came before it.
    pub fn begin(&mut self, source: Source, offset: f64, out: &mut Vec<f32>) -> Result<Start> {
        let mut decoder = Decoder::open(&source.path)?;
        let file_rate = decoder.rate();
        if offset > 0.0 {
            decoder.seek((offset * file_rate as f64).round() as u64)?;
        }
        if self.resampler.as_ref().is_some_and(|(from, _)| *from != file_rate) {
            self.flush(out)?;
        }
        if file_rate != self.rate && self.resampler.is_none() {
            self.resampler = Some((file_rate, Resampler::new(file_rate, self.rate)?));
            self.resampler_base = self.made;
            self.resampler_in = 0;
        }
        let at = match &self.resampler {
            Some((from, _)) => self.resampler_base + self.resampler_in * self.rate as u64 / *from as u64,
            None => self.made,
        };
        let start = Start { token: source.token, at, offset, length: decoder.frames() as f64 / file_rate as f64 };
        self.current = Some(Current { decoder, source });
        Ok(start)
    }

    /// Adds the next stretch of the current track to `out`. False means the track is over.
    pub fn render(&mut self, out: &mut Vec<f32>) -> Result<bool> {
        let Some(current) = &mut self.current else { return Ok(false) };
        let n = current.decoder.read(&mut self.scratch)?;
        if n == 0 {
            self.current = None;
            return Ok(false);
        }
        let samples = &mut self.scratch[..2 * n];
        if current.source.gain != 1.0 {
            samples.iter_mut().for_each(|s| *s *= current.source.gain);
        }
        let before = out.len();
        match &mut self.resampler {
            Some((_, r)) => {
                r.process(Some(samples), out)?;
                self.resampler_in += n as u64;
            }
            None => out.extend_from_slice(samples),
        }
        self.made += ((out.len() - before) / 2) as u64;
        Ok(true)
    }

    /// Gets the last samples out of the resampler. Call when nothing follows, or the rate changes.
    pub fn flush(&mut self, out: &mut Vec<f32>) -> Result<()> {
        if let Some((_, mut r)) = self.resampler.take() {
            let before = out.len();
            r.process(None, out)?;
            self.made += ((out.len() - before) / 2) as u64;
        }
        Ok(())
    }

    pub fn drop_current(&mut self) {
        self.current = None;
    }
}
