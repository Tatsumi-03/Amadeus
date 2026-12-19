//! The whole library in memory, rebuilt from the database after each scan.

use crate::albums::{Album, group};
use crate::store::Store;
use crate::{Track, TrackId};
use anyhow::Result;
use std::collections::HashMap;

#[derive(Default)]
pub struct Library {
    pub tracks: HashMap<TrackId, Track>,
    pub albums: Vec<Album>,
    pub loose: Vec<TrackId>,
    album_of: HashMap<TrackId, usize>,
}

impl Library {
    pub fn load(store: &Store) -> Result<Self> {
        let tracks = store.tracks()?;
        let grouped = group(&tracks);
        let album_of = grouped.albums.iter().enumerate().flat_map(|(i, a)| a.tracks.iter().map(move |t| (t.1, i))).collect();
        Ok(Self { tracks: tracks.into_iter().map(|t| (t.id, t)).collect(), albums: grouped.albums, loose: grouped.loose, album_of })
    }
    pub fn album_of(&self, track: TrackId) -> Option<usize> {
        self.album_of.get(&track).copied()
    }
    pub fn seconds(&self, album: &Album) -> f64 {
        album.tracks.iter().filter_map(|(_, t)| self.tracks.get(t)).map(|t| t.tags.seconds).sum()
    }
}
