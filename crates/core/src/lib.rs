//! Amadeus's library and queue. Nothing here knows about sound or the interface.
//! The words used are defined in GLOSSARY.md.

pub mod albums;
pub mod cover;
pub mod library;
pub mod queue;
pub mod scan;
pub mod store;
pub mod tags;

pub type TrackId = i64;

/// What a music file says about itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub guests: String,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub compilation: bool,
    pub disc: Option<u32>,
    pub no: Option<u32>,
    pub year: Option<u32>,
    pub seconds: f64,
    pub levels: Levels,
}

/// Loudness levels stored in the file, in dB, with peaks as multipliers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Levels {
    pub track_gain: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain: Option<f32>,
    pub album_peak: Option<f32>,
}

impl Levels {
    /// The multiplier that levels this track, never so high that its peak would clip.
    pub fn multiplier(&self, whole_album: bool) -> f32 {
        let track = (self.track_gain, self.track_peak);
        let album = (self.album_gain, self.album_peak);
        let (first, second) = if whole_album { (album, track) } else { (track, album) };
        let (Some(gain), peak) = (if first.0.is_some() { first } else { second }) else { return 1.0 };
        let wanted = 10f32.powf(gain / 20.0);
        match peak {
            Some(p) if p > 0.0 => wanted.min(1.0 / p),
            _ => wanted,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Track {
    pub id: TrackId,
    pub path: std::path::PathBuf,
    pub missing: bool,
    pub tags: Tags,
}
