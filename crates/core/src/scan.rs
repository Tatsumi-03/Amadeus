//! Keeps the database in step with the library folders. It only ever reads the music files.

use crate::store::{Store, save};
use crate::{Tags, TrackId, tags};
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::UNIX_EPOCH;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub added: usize,
    pub updated: usize,
    pub moved: usize,
    pub missing: usize,
}

struct Found {
    path: PathBuf,
    size: i64,
    modified: i64,
}

/// `fingerprint` identifies a file by its audio, so a track survives being moved, renamed or retagged.
/// `progress` is told how many files have been read, out of how many that need it.
pub fn scan(store: &mut Store, fingerprint: &(dyn Fn(&Path) -> Option<i64> + Sync), progress: &mut dyn FnMut(usize, usize)) -> Result<Summary> {
    let mut summary = Summary::default();
    let mut files: HashMap<PathBuf, Found> = HashMap::new();
    for folder in store.folders()? {
        for f in walk(&folder) {
            files.insert(f.path.clone(), f);
        }
    }

    // Split what is already known into files that are still there and files that have gone.
    let mut gone: HashMap<i64, Vec<TrackId>> = HashMap::new();
    let mut gone_ids: Vec<TrackId> = Vec::new();
    let mut back: Vec<TrackId> = Vec::new();
    let mut changed: HashMap<PathBuf, (TrackId, Option<i64>)> = HashMap::new();
    let mut known = store.known()?;
    known.sort_by_key(|k| k.missing);
    for k in known {
        match files.get(&k.path) {
            Some(f) if f.size == k.size && f.modified == k.modified => {
                files.remove(&k.path);
                if k.missing {
                    back.push(k.id);
                }
            }
            Some(_) if !k.missing => {
                changed.insert(k.path, (k.id, k.fingerprint));
            }
            _ => {
                if let Some(p) = k.fingerprint {
                    gone.entry(p).or_default().push(k.id);
                }
                if !k.missing {
                    gone_ids.push(k.id);
                }
            }
        }
    }

    let todo: Vec<Found> = files.into_values().collect();
    let total = todo.len();
    progress(0, total);
    let next = AtomicUsize::new(0);
    let (send, results) = channel::<(usize, Tags, Option<i64>)>();
    std::thread::scope(|s| -> Result<()> {
        for _ in 0..4 {
            let (send, next, todo) = (send.clone(), &next, &todo);
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(f) = todo.get(i) else { return };
                    if send.send((i, tags::read(&f.path), fingerprint(&f.path))).is_err() {
                        return;
                    }
                }
            });
        }
        drop(send);
        // Saved in batches, so albums can show up early and the database is never locked for long.
        let mut done = 0;
        loop {
            let batch: Vec<_> = results.iter().take(100).collect();
            if batch.is_empty() {
                return Ok(());
            }
            let tx = store.conn.transaction()?;
            for (i, tags, print) in &batch {
                let f = &todo[*i];
                let before = changed.get(&f.path);
                let id = match before {
                    // Same place and same audio, so only the tags changed.
                    Some((id, old)) if old == print || print.is_none() => {
                        summary.updated += 1;
                        Some(*id)
                    }
                    _ => {
                        // Different audio in the same place is a new track, and the old one has gone.
                        if let Some((id, _)) = before {
                            gone_ids.push(*id);
                        }
                        let moved = print.and_then(|p| gone.get_mut(&p)).and_then(Vec::pop);
                        match moved {
                            Some(id) => {
                                gone_ids.retain(|g| *g != id);
                                summary.moved += 1;
                            }
                            None => summary.added += 1,
                        }
                        moved
                    }
                };
                save(&tx, id, &f.path, f.size, f.modified, *print, tags)?;
            }
            tx.commit()?;
            done += batch.len();
            progress(done, total);
        }
    })?;
    let tx = store.conn.transaction()?;
    for id in &back {
        tx.execute("update track set missing = 0 where id = ?1", [id])?;
    }
    for id in &gone_ids {
        tx.execute("update track set missing = 1 where id = ?1", [id])?;
    }
    tx.commit()?;
    summary.missing = gone_ids.len();
    Ok(summary)
}

fn walk(folder: &Path) -> Vec<Found> {
    walkdir::WalkDir::new(folder)
        .follow_links(true)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
        .filter(|e| e.path().extension().is_some_and(|x| tags::EXTENSIONS.iter().any(|k| x.eq_ignore_ascii_case(k))))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let modified = m.modified().ok()?.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
            Some(Found { path: e.into_path(), size: m.len() as i64, modified })
        })
        .collect()
}
