//! Checks what comes out of the engine against the original samples. ffmpeg makes the files.

use amadeus_audio::{Decoder, Engine, Event, Renderer, Source, fingerprint};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const RATE: usize = 44100;
/// Uneven lengths, so no join falls on a codec's block edge.
const CUTS: [usize; 4] = [0, 70_001, 150_503, 220_500];

/// Two wandering tones. Smooth enough for any codec, and never repeating.
fn music() -> Vec<f32> {
    tones(CUTS[3])
}
fn tones(frames: usize) -> Vec<f32> {
    let (mut a, mut b) = (0f64, 0f64);
    (0..frames)
        .flat_map(|i| {
            let t = i as f64 / RATE as f64;
            a += (440.0 + 200.0 * (t * 1.3).sin()) / RATE as f64;
            b += (700.0 + 300.0 * (t * 0.7).cos()) / RATE as f64;
            let s = |p: f64| (p * std::f64::consts::TAU).sin() * 0.4;
            [s(a) as f32, s(b) as f32]
        })
        .collect()
}

fn encode(dir: &Path, name: &str, samples: &[f32], args: &[&str]) -> PathBuf {
    let raw = dir.join(format!("{name}.f32"));
    std::fs::write(&raw, samples.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>()).unwrap();
    let path = dir.join(name);
    let ok = Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "f32le", "-ar", "44100", "-ac", "2", "-i"])
        .arg(&raw)
        .args(args)
        .arg(&path)
        .status()
        .expect("ffmpeg is on PATH")
        .success();
    assert!(ok, "ffmpeg made {name}");
    path
}

fn source(token: u64, path: &Path) -> Source {
    Source { token, path: path.into(), gain: 1.0 }
}

/// Plays the files one after another into memory, as the engine does.
fn play(files: &[PathBuf], rate: u32) -> (Vec<f32>, Vec<u64>) {
    let (mut r, mut out, mut starts) = (Renderer::new(rate), Vec::new(), Vec::new());
    for (i, f) in files.iter().enumerate() {
        starts.push(r.begin(source(i as u64, f), 0.0, &mut out).unwrap().at);
        while r.render(&mut out).unwrap() {}
    }
    r.flush(&mut out).unwrap();
    (out, starts)
}

fn worst(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

const FORMATS: [(&str, &[&str], f32); 6] = [
    ("wav", &["-c:a", "pcm_s24le"], 1e-5),
    ("flac", &["-c:a", "flac", "-sample_fmt", "s32"], 1e-5),
    ("mp3", &["-c:a", "libmp3lame", "-b:a", "320k"], 0.05),
    ("m4a", &["-c:a", "aac", "-b:a", "256k"], 0.05),
    ("ogg", &["-c:a", "libvorbis", "-q:a", "8"], 0.05),
    ("opus", &["-c:a", "libopus", "-b:a", "256k"], 0.05),
];

#[test]
fn split_tracks_join_back_into_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let original = music();
    for (ext, args, close) in FORMATS {
        let files: Vec<_> = (0..3).map(|i| encode(dir.path(), &format!("{i}.{ext}"), &original[2 * CUTS[i]..2 * CUTS[i + 1]], args)).collect();
        // Opus files are always 48 kHz, so they come back at that rate.
        let rate = Decoder::open(&files[0]).unwrap().rate();
        let (out, starts) = play(&files, rate);
        let scale = |n: usize| (n as f64 * rate as f64 / RATE as f64) as i64;
        for (i, s) in starts.iter().enumerate() {
            assert!((*s as i64 - scale(CUTS[i])).abs() <= 2, "{ext}: track {i} starts at {s}, not {}", scale(CUTS[i]));
        }
        assert!((out.len() as i64 / 2 - scale(CUTS[3])).abs() <= 3, "{ext}: {} frames, not {}", out.len() / 2, scale(CUTS[3]));
        if rate as usize == RATE {
            let off = worst(&out, &original);
            assert!(off < close, "{ext}: off by {off}");
        }
    }
}

#[test]
fn joins_stay_seamless_when_the_output_rate_differs() {
    let dir = tempfile::tempdir().unwrap();
    let original = music();
    let whole = encode(dir.path(), "whole.flac", &original, FORMATS[1].1);
    let parts: Vec<_> = (0..3).map(|i| encode(dir.path(), &format!("{i}.flac"), &original[2 * CUTS[i]..2 * CUTS[i + 1]], FORMATS[1].1)).collect();
    let (a, _) = play(&[whole], 48000);
    let (b, _) = play(&parts, 48000);
    assert_eq!(a.len() / 2, CUTS[3] * 48000 / RATE);
    assert_eq!(a.len(), b.len());
    assert!(worst(&a, &b) < 1e-6, "off by {}", worst(&a, &b));
}

#[test]
fn seeking_lands_exactly() {
    let dir = tempfile::tempdir().unwrap();
    let original = tones(30 * RATE);
    for (ext, args, close) in FORMATS {
        let file = encode(dir.path(), &format!("seek.{ext}"), &original, args);
        let mut d = Decoder::open(&file).unwrap();
        let mut all = vec![0f32; 2 * 31 * 48000];
        let n = d.read(&mut all).unwrap();
        for target in [0usize, 5_000, 12_345, 400_000, 777_777, 1_000_000, 1_315_000] {
            d.seek(target as u64).unwrap();
            let mut part = vec![0f32; 2 * 4000];
            assert_eq!(d.read(&mut part).unwrap(), 4000);
            let off = worst(&part, &all[2 * target..2 * n]);
            assert!(off < close, "{ext}: seek to {target} is off by {off}");
        }
    }
}

#[test]
fn the_fingerprint_ignores_tags_but_not_audio() {
    let dir = tempfile::tempdir().unwrap();
    let original = music();
    for (ext, args, _) in FORMATS {
        let a = encode(dir.path(), &format!("a.{ext}"), &original, args);
        let b = dir.path().join(format!("b.{ext}"));
        let ok = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(&a).args(["-c", "copy", "-metadata", "title=A much longer title"]).arg(&b).status().unwrap();
        assert!(ok.success());
        let other = encode(dir.path(), &format!("c.{ext}"), &original[2000..], args);
        assert!(fingerprint(&a).is_some(), "{ext}");
        assert_eq!(fingerprint(&a), fingerprint(&b), "{ext}: retagged");
        assert_ne!(fingerprint(&a), fingerprint(&other), "{ext}: other audio");
    }
}

fn wait(events: &Receiver<Event>, want: Event) {
    let until = Instant::now() + Duration::from_secs(10);
    while let Ok(e) = events.recv_timeout(until.saturating_duration_since(Instant::now())) {
        if e == want {
            return;
        }
    }
    panic!("never saw {want:?}");
}

#[test]
fn the_engine_plays_through_changes_of_mind() {
    let dir = tempfile::tempdir().unwrap();
    let original = music();
    let file = |i: usize| encode(dir.path(), &format!("{i}.flac"), &original[2 * CUTS[i]..2 * CUTS[i + 1]], FORMATS[1].1);
    let (a, b, c) = (file(0), file(1), file(2));
    let (send, events) = channel();
    let engine = Engine::silent(move |e| drop(send.send(e)));
    let near = |want: f64| {
        let until = Instant::now() + Duration::from_millis(500);
        while (engine.status().position - want).abs() > 0.15 {
            assert!(Instant::now() < until, "at {} not {want}", engine.status().position);
            std::thread::sleep(Duration::from_millis(5));
        }
    };

    engine.play(source(1, &a), 0.0, false);
    engine.set_next(Some(source(2, &b)));
    wait(&events, Event::Started(1));
    // Track 1 is 1.6 s long, so by now track 2 is already joined on. Swap it for track 3.
    std::thread::sleep(Duration::from_millis(1100));
    near(1.15);
    engine.set_next(Some(source(3, &c)));
    near(1.2);
    wait(&events, Event::Started(3));

    engine.pause();
    std::thread::sleep(Duration::from_millis(100));
    let held = engine.status().position;
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(engine.status().position, held);
    engine.seek(0.5);
    near(0.5);
    engine.resume();
    wait(&events, Event::Finished);
    assert_eq!(engine.status().token, None);
    assert_eq!(engine.status().underruns, 0);

    engine.play(source(9, &dir.path().join("nothing.flac")), 0.0, false);
    let failed = events.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(matches!(failed, Event::Failed { token: 9, .. }), "{failed:?}");
}
