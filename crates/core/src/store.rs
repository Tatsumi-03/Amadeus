//! The library database. It lives on this machine and never holds anything the music files can't rebuild,
//! except plays and the owner's own choices.

use crate::{Levels, Tags, Track, TrackId};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SCHEMA: &str = "
create table folder (path text primary key) without rowid;
create table track (
    id integer primary key,
    path text not null,
    size integer not null,
    modified integer not null,
    fingerprint integer,
    missing integer not null default 0,
    title text not null, artist text not null, guests text not null,
    album text, album_artist text, compilation integer not null,
    disc integer, no integer, year integer, seconds real not null,
    track_gain real, track_peak real, album_gain real, album_peak real
);
create index track_path on track (path);
create index track_fingerprint on track (fingerprint);
create table play (
    id integer primary key,
    track integer not null references track (id),
    started_at integer not null,
    heard real not null,
    finished integer not null,
    was_pick integer not null,
    lineup text not null,
    lineup_is_album integer not null,
    shuffled integer not null
);
create index play_track on play (track);
create table state (key text primary key, value text not null) without rowid;
";

pub struct Store {
    pub(crate) conn: Connection,
}

/// One listen, kept however short it was, because facts not recorded now can't be added later.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    pub track: TrackId,
    /// Seconds since 1970.
    pub started_at: i64,
    pub heard: f64,
    /// It played to its end, rather than being skipped or stopped.
    pub finished: bool,
    pub was_pick: bool,
    pub lineup: String,
    pub lineup_is_album: bool,
    pub shuffled: bool,
}

pub(crate) struct Known {
    pub id: TrackId,
    pub path: PathBuf,
    pub size: i64,
    pub modified: i64,
    pub fingerprint: Option<i64>,
    pub missing: bool,
}

const TAG_COLUMNS: &str = "title, artist, guests, album, album_artist, compilation, disc, no, year, seconds, track_gain, track_peak, album_gain, album_peak";

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "wal")?;
        conn.pragma_update(None, "synchronous", "normal")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version == 0 {
            let tx = conn.transaction()?;
            tx.execute_batch(SCHEMA)?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }
        Ok(Self { conn })
    }

    pub fn folders(&self) -> Result<Vec<PathBuf>> {
        let mut q = self.conn.prepare("select path from folder order by path")?;
        let rows = q.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.map(|r| r.map(PathBuf::from)).collect::<rusqlite::Result<_>>()?)
    }
    pub fn add_folder(&self, folder: &Path) -> Result<()> {
        self.conn.execute("insert or ignore into folder values (?1)", [folder.to_string_lossy()])?;
        Ok(())
    }

    pub fn tracks(&self) -> Result<Vec<Track>> {
        let mut q = self.conn.prepare(&format!("select {TAG_COLUMNS}, id, path, missing from track"))?;
        let rows = q.query_map([], |r| {
            Ok(Track { tags: read_tags(r)?, id: r.get(14)?, path: r.get::<_, String>(15)?.into(), missing: r.get(16)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn record(&self, p: &Play) -> Result<()> {
        self.conn.execute(
            "insert into play (track, started_at, heard, finished, was_pick, lineup, lineup_is_album, shuffled) values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![p.track, p.started_at, p.heard, p.finished, p.was_pick, p.lineup, p.lineup_is_album, p.shuffled],
        )?;
        Ok(())
    }
    pub fn plays(&self) -> Result<Vec<Play>> {
        let mut q = self.conn.prepare("select track, started_at, heard, finished, was_pick, lineup, lineup_is_album, shuffled from play order by id")?;
        let rows = q.query_map([], |r| {
            Ok(Play {
                track: r.get(0)?,
                started_at: r.get(1)?,
                heard: r.get(2)?,
                finished: r.get(3)?,
                was_pick: r.get(4)?,
                lineup: r.get(5)?,
                lineup_is_album: r.get(6)?,
                shuffled: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn state<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let text: Option<String> = self.conn.query_row("select value from state where key = ?1", [key], |r| r.get(0)).optional()?;
        // State written by another version is dropped rather than stopping the app from opening.
        Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
    }
    pub fn set_state<T: serde::Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.conn.execute("insert or replace into state values (?1, ?2)", params![key, serde_json::to_string(value)?])?;
        Ok(())
    }

    pub(crate) fn known(&self) -> Result<Vec<Known>> {
        let mut q = self.conn.prepare("select id, path, size, modified, fingerprint, missing from track")?;
        let rows = q.query_map([], |r| {
            Ok(Known {
                id: r.get(0)?,
                path: r.get::<_, String>(1)?.into(),
                size: r.get(2)?,
                modified: r.get(3)?,
                fingerprint: r.get(4)?,
                missing: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Writes a file's facts to `id`, or to a new track when there is none.
pub(crate) fn save(conn: &Connection, id: Option<TrackId>, path: &Path, size: i64, modified: i64, fingerprint: Option<i64>, t: &Tags) -> Result<()> {
    conn.prepare_cached(&format!(
        "insert into track ({TAG_COLUMNS}, id, path, size, modified, fingerprint, missing)
         values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, 0)
         on conflict (id) do update set
            title = excluded.title, artist = excluded.artist, guests = excluded.guests, album = excluded.album,
            album_artist = excluded.album_artist, compilation = excluded.compilation, disc = excluded.disc, no = excluded.no,
            year = excluded.year, seconds = excluded.seconds, track_gain = excluded.track_gain, track_peak = excluded.track_peak,
            album_gain = excluded.album_gain, album_peak = excluded.album_peak, path = excluded.path, size = excluded.size,
            modified = excluded.modified, fingerprint = excluded.fingerprint, missing = 0"
    ))?
    .execute(params![
        t.title, t.artist, t.guests, t.album, t.album_artist, t.compilation, t.disc, t.no, t.year, t.seconds,
        t.levels.track_gain, t.levels.track_peak, t.levels.album_gain, t.levels.album_peak,
        id, path.to_string_lossy(), size, modified, fingerprint
    ])?;
    Ok(())
}

fn read_tags(r: &Row) -> rusqlite::Result<Tags> {
    Ok(Tags {
        title: r.get(0)?,
        artist: r.get(1)?,
        guests: r.get(2)?,
        album: r.get(3)?,
        album_artist: r.get(4)?,
        compilation: r.get(5)?,
        disc: r.get(6)?,
        no: r.get(7)?,
        year: r.get(8)?,
        seconds: r.get(9)?,
        levels: Levels { track_gain: r.get(10)?, track_peak: r.get(11)?, album_gain: r.get(12)?, album_peak: r.get(13)? },
    })
}
