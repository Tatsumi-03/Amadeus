//! Reads tags from a file. `lofty` stays behind this module because its API changes often.

use crate::{Levels, Tags};
use anyhow::Result;
use lofty::config::ParseOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag};
use std::path::Path;

pub const EXTENSIONS: &[&str] = &["mp3", "flac", "m4a", "mp4", "aac", "ogg", "oga", "opus", "wav", "aif", "aiff", "ape", "wv", "wma"];

/// Never fails for a file that exists: an unreadable tag still leaves a playable track.
pub fn read(path: &Path) -> Tags {
    read_tags(path).unwrap_or_else(|_| Tags { title: file_title(path), ..Default::default() })
}

fn read_tags(path: &Path) -> Result<Tags> {
    let mut options = ParseOptions::new();
    options.read_cover_art(false);
    let file = Probe::open(path)?.options(options).guess_file_type()?.read()?;
    let seconds = file.properties().duration().as_secs_f64();
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else {
        return Ok(Tags { title: file_title(path), seconds, ..Default::default() });
    };
    let text = |key| tag.get_string(key).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let title = text(ItemKey::TrackTitle).unwrap_or_else(|| file_title(path));
    let (artist, mut guests) = split_guests(&text(ItemKey::TrackArtist).unwrap_or_default());
    if guests.is_empty() {
        guests = title_guests(&title);
    }
    Ok(Tags {
        artist,
        guests,
        album: text(ItemKey::AlbumTitle),
        album_artist: text(ItemKey::AlbumArtist),
        compilation: text(ItemKey::FlagCompilation).is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true")),
        disc: number(text(ItemKey::DiscNumber)),
        no: number(text(ItemKey::TrackNumber)),
        year: text(ItemKey::RecordingDate).or_else(|| text(ItemKey::Year)).and_then(|d| d.get(..4)?.parse().ok()),
        seconds,
        levels: levels(tag),
        title,
    })
}

fn file_title(path: &Path) -> String {
    path.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// Accepts "3" and "3/12". Zero means the tag is there but empty.
fn number(text: Option<String>) -> Option<u32> {
    text?.split('/').next()?.trim().parse().ok().filter(|n| *n > 0)
}

fn levels(tag: &Tag) -> Levels {
    let n = |key| tag.get_string(key).and_then(|s: &str| s.trim().trim_end_matches(|c: char| c.is_alphabetic() || c == ' ').parse::<f32>().ok());
    Levels {
        track_gain: n(ItemKey::ReplayGainTrackGain),
        track_peak: n(ItemKey::ReplayGainTrackPeak),
        album_gain: n(ItemKey::ReplayGainAlbumGain),
        album_peak: n(ItemKey::ReplayGainAlbumPeak),
    }
}

/// "A feat. B" credits A and B. Names with "&" or commas are never split.
pub fn split_guests(artist: &str) -> (String, String) {
    let lower = artist.to_ascii_lowercase();
    for mark in [" feat. ", " ft. ", " featuring ", " feat ", " (feat. ", " (ft. ", " [feat. "] {
        if let Some(at) = lower.find(mark) {
            let guests = artist[at + mark.len()..].trim_end_matches([')', ']']).trim();
            return (artist[..at].trim().to_owned(), guests.to_owned());
        }
    }
    (artist.trim().to_owned(), String::new())
}

fn title_guests(title: &str) -> String {
    let lower = title.to_ascii_lowercase();
    for mark in ["(feat. ", "(ft. ", "[feat. ", "[ft. ", "(featuring "] {
        if let Some(at) = lower.find(mark) {
            let rest = &title[at + mark.len()..];
            return rest.split([')', ']']).next().unwrap_or(rest).trim().to_owned();
        }
    }
    String::new()
}
