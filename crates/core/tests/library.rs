//! Scans real files in a temporary folder. The audio is made by ffmpeg.

use amadeus_core::{scan::{Summary, scan}, store::{Play, Store}};
use std::path::Path;
use std::process::Command;

fn make(path: &Path, freq: u32, tags: &[&str]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-y", "-f", "lavfi", "-i", &format!("sine=frequency={freq}:duration=1")]);
    for t in tags {
        c.args(["-metadata", t]);
    }
    assert!(c.arg(path).status().expect("ffmpeg is on PATH").success());
}
/// Stands in for the sound engine's fingerprint: the decoded audio, ignoring tags.
fn print(path: &Path) -> Option<i64> {
    let out = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(path).args(["-map", "0:a", "-c", "copy", "-f", "hash", "-hash", "adler32", "-"]).output().ok()?;
    i64::from_str_radix(String::from_utf8(out.stdout).ok()?.trim().split('=').nth(1)?, 16).ok()
}
fn run(store: &mut Store) -> Summary {
    scan(store, &print, &mut |_, _| {}).unwrap()
}

#[test]
fn a_track_keeps_its_plays_when_its_file_is_moved_retagged_or_gone() {
    let dir = tempfile::tempdir().unwrap();
    let music = dir.path().join("music");
    make(&music.join("a/one.mp3"), 440, &["title=One", "artist=X feat. Y", "album=First", "track=1/2", "disc=1", "date=2001-05-04"]);
    make(&music.join("a/two.flac"), 550, &["title=Two", "artist=X", "album=First", "track=2", "REPLAYGAIN_TRACK_GAIN=-6.02 dB", "REPLAYGAIN_TRACK_PEAK=0.5"]);
    std::fs::write(music.join("a/broken.mp3"), b"not music").unwrap();
    let mut store = Store::open(&dir.path().join("db/library.db")).unwrap();
    store.add_folder(&music).unwrap();

    assert_eq!(run(&mut store), Summary { added: 3, ..Default::default() });
    assert_eq!(run(&mut store), Summary::default());

    let tracks = store.tracks().unwrap();
    let one = tracks.iter().find(|t| t.tags.title == "One").unwrap().clone();
    assert_eq!((one.tags.artist.as_str(), one.tags.guests.as_str(), one.tags.no, one.tags.year), ("X", "Y", Some(1), Some(2001)));
    assert!((one.tags.seconds - 1.0).abs() < 0.1);
    let two = tracks.iter().find(|t| t.tags.title == "Two").unwrap();
    assert!((two.tags.levels.multiplier(false) - 0.5).abs() < 0.001);
    let play = Play { track: one.id, started_at: 1, heard: 0.5, finished: false, was_pick: false, lineup: "First".into(), lineup_is_album: true, shuffled: false };
    store.record(&play).unwrap();

    std::fs::create_dir_all(music.join("b")).unwrap();
    std::fs::rename(music.join("a/one.mp3"), music.join("b/renamed.mp3")).unwrap();
    assert_eq!(run(&mut store), Summary { moved: 1, ..Default::default() });

    let retagged = music.join("b/new.mp3");
    assert!(Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(music.join("b/renamed.mp3")).args(["-c", "copy", "-metadata", "title=Uno"]).arg(&retagged).status().unwrap().success());
    std::fs::rename(&retagged, music.join("b/renamed.mp3")).unwrap();
    assert_eq!(run(&mut store), Summary { updated: 1, ..Default::default() });
    let now = store.tracks().unwrap().into_iter().find(|t| t.id == one.id).unwrap();
    assert_eq!((now.tags.title.as_str(), now.missing), ("Uno", false));

    let away = dir.path().join("away.mp3");
    std::fs::rename(music.join("b/renamed.mp3"), &away).unwrap();
    assert_eq!(run(&mut store), Summary { missing: 1, ..Default::default() });
    assert!(store.tracks().unwrap().iter().find(|t| t.id == one.id).unwrap().missing);
    std::fs::rename(&away, music.join("b/back.mp3")).unwrap();
    assert_eq!(run(&mut store), Summary { moved: 1, ..Default::default() });

    assert_eq!(store.plays().unwrap(), [play]);
}

#[test]
fn identical_copies_that_both_exist_stay_two_tracks() {
    let dir = tempfile::tempdir().unwrap();
    let music = dir.path().join("music");
    make(&music.join("one.flac"), 440, &["title=One"]);
    std::fs::copy(music.join("one.flac"), music.join("copy.flac")).unwrap();
    let mut store = Store::open(&dir.path().join("library.db")).unwrap();
    store.add_folder(&music).unwrap();
    run(&mut store);
    assert_eq!(store.tracks().unwrap().len(), 2);
}
