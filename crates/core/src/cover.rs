//! Finds an album's cover: inside the music file first, then an image beside it.

use lofty::file::TaggedFileExt;
use lofty::picture::PictureType;
use std::path::Path;

pub fn find(track: &Path) -> Option<Vec<u8>> {
    embedded(track).or_else(|| beside(track))
}

fn embedded(track: &Path) -> Option<Vec<u8>> {
    let file = lofty::read_from_path(track).ok()?;
    let pictures: Vec<_> = file.tags().iter().flat_map(|t| t.pictures()).collect();
    let front = pictures.iter().find(|p| p.pic_type() == PictureType::CoverFront).or(pictures.first())?;
    Some(front.data().to_vec())
}

fn beside(track: &Path) -> Option<Vec<u8>> {
    let mut images: Vec<_> = std::fs::read_dir(track.parent()?)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| ["jpg", "jpeg", "png", "webp"].iter().any(|x| e.eq_ignore_ascii_case(x))))
        .filter_map(|p| {
            let name = p.file_stem()?.to_string_lossy().to_lowercase();
            let rank = ["cover", "folder", "front", "album"].iter().position(|n| name.starts_with(n))?;
            Some((rank, p))
        })
        .collect();
    images.sort();
    std::fs::read(&images.first()?.1).ok()
}
