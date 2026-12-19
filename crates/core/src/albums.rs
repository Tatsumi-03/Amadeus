//! Groups tracks into albums. The rules are in planning/tickets/05-library-vocabulary.md.

use crate::{Track, TrackId};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub const VARIOUS: &str = "Various Artists";

#[derive(Clone, Debug, PartialEq)]
pub struct Album {
    pub title: String,
    pub artist: String,
    pub year: Option<u32>,
    /// In playing order, with the disc each track is on.
    pub tracks: Vec<(u32, TrackId)>,
}

impl Album {
    pub fn discs(&self) -> usize {
        self.tracks.iter().map(|t| t.0).collect::<HashSet<_>>().len()
    }
}

#[derive(Clone, Debug, Default)]
pub struct Grouped {
    pub albums: Vec<Album>,
    pub loose: Vec<TrackId>,
}

struct Placed<'a> {
    track: &'a Track,
    /// The track's folder, or the album folder when the file sits in a "CD1" folder.
    home: PathBuf,
    disc: u32,
}

pub fn group(tracks: &[Track]) -> Grouped {
    let mut out = Grouped::default();
    let mut by_artist: BTreeMap<(String, String), Vec<Placed>> = BTreeMap::new();
    let mut by_folder: BTreeMap<(PathBuf, String), Vec<Placed>> = BTreeMap::new();

    for track in tracks.iter().filter(|t| !t.missing) {
        let Some(title) = &track.tags.album else {
            out.loose.push(track.id);
            continue;
        };
        let (home, folder_disc) = home(&track.path);
        let placed = Placed { track, disc: track.tags.disc.or(folder_disc).unwrap_or(1), home };
        match &track.tags.album_artist {
            Some(artist) => by_artist.entry((fold(artist), fold(title))).or_default().push(placed),
            None => by_folder.entry((placed.home.clone(), fold(title))).or_default().push(placed),
        }
    }

    for ((folder, title), mut members) in by_folder {
        // A few files that lack the album artist tag still belong with the rest of their folder.
        let mut tagged = by_artist.iter_mut().filter(|(k, v)| k.1 == title && v.iter().any(|p| p.home == folder));
        match (tagged.next(), tagged.next()) {
            (Some((_, album)), None) => album.append(&mut members),
            _ => finish(members, &mut out.albums),
        }
    }
    for (_, members) in by_artist {
        finish(members, &mut out.albums);
    }

    out.albums.sort_by_cached_key(|a| (sort_name(&a.artist), a.year, fold(&a.title)));
    let names: HashMap<TrackId, String> = tracks.iter().map(|t| (t.id, fold(&t.tags.title))).collect();
    out.loose.sort_by(|a, b| names[a].cmp(&names[b]));
    out
}

fn finish(members: Vec<Placed>, albums: &mut Vec<Album>) {
    let mut seen = HashSet::new();
    let clash = members.iter().any(|p| p.track.tags.no.is_some_and(|no| !seen.insert((p.disc, no))));
    if clash {
        let mut folders: BTreeMap<PathBuf, Vec<Placed>> = BTreeMap::new();
        for p in members {
            folders.entry(p.home.clone()).or_default().push(p);
        }
        albums.extend(folders.into_values().map(build));
    } else {
        albums.push(build(members));
    }
}

fn build(mut members: Vec<Placed>) -> Album {
    members.sort_by(|a, b| {
        let key = |p: &Placed| (p.disc, p.track.tags.no.unwrap_or(u32::MAX));
        key(a).cmp(&key(b)).then_with(|| a.track.path.cmp(&b.track.path))
    });
    let first = &members[0].track.tags;
    let artist = members.iter().find_map(|p| p.track.tags.album_artist.clone()).unwrap_or_else(|| {
        let same = members.iter().all(|p| fold(&p.track.tags.artist) == fold(&first.artist));
        if same && !members.iter().any(|p| p.track.tags.compilation) { first.artist.clone() } else { VARIOUS.into() }
    });
    Album {
        title: first.album.clone().unwrap_or_default(),
        artist: if artist.is_empty() { "Unknown artist".into() } else { artist },
        year: members.iter().filter_map(|p| p.track.tags.year).min(),
        tracks: members.iter().map(|p| (p.disc, p.track.id)).collect(),
    }
}

fn fold(s: &str) -> String {
    s.trim().to_lowercase()
}

pub fn sort_name(artist: &str) -> String {
    let s = fold(artist);
    s.strip_prefix("the ").map(str::to_owned).unwrap_or(s)
}

/// "Album/CD 2/01.flac" lives in "Album" and is on disc 2.
fn home(path: &Path) -> (PathBuf, Option<u32>) {
    let folder = path.parent().unwrap_or(Path::new(""));
    let name = folder.file_name().map(|n| fold(&n.to_string_lossy())).unwrap_or_default();
    let disc = ["cd", "disc", "disk"].iter().find_map(|word| {
        let digits: String = name.strip_prefix(word)?.trim_start_matches([' ', '-', '_', '.']).chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok().filter(|n| *n > 0)
    });
    match (disc, folder.parent()) {
        (Some(_), Some(parent)) => (parent.to_path_buf(), disc),
        _ => (folder.to_path_buf(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tags;

    struct T(&'static str, &'static str, Option<&'static str>, Option<&'static str>, Option<u32>, Option<u32>);

    fn library(files: &[T]) -> (Vec<Track>, Grouped) {
        let tracks: Vec<Track> = files
            .iter()
            .enumerate()
            .map(|(i, T(path, artist, album, album_artist, disc, no))| Track {
                id: i as i64,
                path: path.into(),
                missing: false,
                tags: Tags {
                    title: format!("t{i}"),
                    artist: artist.to_string(),
                    album: album.map(Into::into),
                    album_artist: album_artist.map(Into::into),
                    disc: *disc,
                    no: *no,
                    ..Default::default()
                },
            })
            .collect();
        let g = group(&tracks);
        (tracks, g)
    }
    fn shape(g: &Grouped) -> Vec<(String, String, usize)> {
        g.albums.iter().map(|a| (a.artist.clone(), a.title.clone(), a.tracks.len())).collect()
    }

    #[test]
    fn same_artist_and_title_is_one_album_wherever_it_is_stored() {
        let (_, g) = library(&[T("a/1.mp3", "X", Some("One"), Some("X"), None, Some(1)), T("b/2.mp3", "X", Some("one "), Some("x"), None, Some(2))]);
        assert_eq!(shape(&g), [("X".into(), "One".into(), 2)]);
    }

    #[test]
    fn clashing_numbers_split_by_folder() {
        let (_, g) = library(&[T("flac/1.flac", "X", Some("One"), Some("X"), None, Some(1)), T("mp3/1.mp3", "X", Some("One"), Some("X"), None, Some(1))]);
        assert_eq!(g.albums.len(), 2);
    }

    #[test]
    fn disc_folders_make_one_album_in_order() {
        let (_, g) = library(&[T("A/CD2/1.mp3", "X", Some("One"), Some("X"), None, Some(1)), T("A/CD1/1.mp3", "X", Some("One"), Some("X"), None, Some(1))]);
        assert_eq!(g.albums.len(), 1);
        assert_eq!(g.albums[0].tracks, [(1, 1), (2, 0)]);
        assert_eq!(g.albums[0].discs(), 2);
    }

    #[test]
    fn several_artists_without_an_album_artist_is_a_compilation() {
        let (_, g) = library(&[T("a/1.mp3", "X", Some("Mix"), None, None, Some(1)), T("a/2.mp3", "Y", Some("Mix"), None, None, Some(2))]);
        assert_eq!(shape(&g), [(VARIOUS.into(), "Mix".into(), 2)]);
    }

    #[test]
    fn two_different_greatest_hits_stay_apart() {
        let (_, g) = library(&[T("a/1.mp3", "X", Some("Greatest Hits"), None, None, Some(1)), T("b/2.mp3", "Y", Some("Greatest Hits"), None, None, Some(2))]);
        assert_eq!(shape(&g), [("X".into(), "Greatest Hits".into(), 1), ("Y".into(), "Greatest Hits".into(), 1)]);
    }

    #[test]
    fn one_file_without_an_album_artist_joins_its_folder() {
        let (_, g) = library(&[T("a/1.mp3", "X", Some("One"), Some("X"), None, Some(1)), T("a/2.mp3", "X", Some("One"), None, None, Some(2))]);
        assert_eq!(shape(&g), [("X".into(), "One".into(), 2)]);
    }

    #[test]
    fn no_album_tag_means_loose_and_the_is_ignored_when_sorting() {
        let (_, g) = library(&[T("a/1.mp3", "X", None, None, None, None), T("b/1.mp3", "The Bees", Some("B"), None, None, None), T("c/1.mp3", "Cats", Some("C"), None, None, None)]);
        assert_eq!(g.loose, [0]);
        assert_eq!(shape(&g).iter().map(|a| a.0.as_str()).collect::<Vec<_>>(), ["The Bees", "Cats"]);
    }

    #[test]
    fn guests_are_split_but_ampersands_are_not() {
        use crate::tags::split_guests;
        assert_eq!(split_guests("A feat. B & C"), ("A".into(), "B & C".into()));
        assert_eq!(split_guests("Simon & Garfunkel"), ("Simon & Garfunkel".into(), String::new()));
    }
}
