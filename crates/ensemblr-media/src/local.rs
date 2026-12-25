//! A local file an answer names: shown only inside the places its chat
//! reaches, read as the file it leads to, links and `..` resolved.

use std::path::{Path, PathBuf};

/// What a chat reaches: directories and files as they were recorded, not yet
/// canonical, and the one directory already resolved.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Directories anything inside of which shows.
    pub directories: Vec<PathBuf>,
    /// Files that each show wherever they are.
    pub files: Vec<PathBuf>,
    /// A directory already resolved, anything inside of which shows. It is
    /// compared as it stands and never looked up again, so a link put in its
    /// place since it was resolved reaches nothing.
    pub resolved: Option<PathBuf>,
}

/// Why a local file doesn't show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// There's no such file.
    Missing,
    /// It isn't called as a picture or a video is.
    NotAPicture,
    /// It is outside the places.
    Outside,
}

/// The name a placeholder gives `path`: its file name.
#[must_use]
pub fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The file `path` shows as, relative to `base` when it isn't absolute:
/// canonical, a picture or a video, and inside `places`.
///
/// # Errors
///
/// Why it doesn't show.
pub async fn resolve(places: &Places, base: &Path, path: &Path) -> Result<PathBuf, Refused> {
    let joined = if path.is_absolute() {
        path.to_owned()
    } else {
        base.join(path)
    };
    let file = tokio::fs::canonicalize(&joined)
        .await
        .map_err(|_| Refused::Missing)?;
    if !tokio::fs::metadata(&file)
        .await
        .is_ok_and(|metadata| metadata.is_file())
    {
        return Err(Refused::Missing);
    }
    // Only a picture or a video, by what the file really is called once
    // links are followed: the UI hands what it shows to the system's own
    // app, which must never be asked to run a script named `clip.mp4`.
    if !is_picture_or_video(&file) {
        return Err(Refused::NotAPicture);
    }
    if !reaches(places, &file).await {
        return Err(Refused::Outside);
    }
    Ok(file)
}

/// Whether `file`, canonical, is inside one of the places' directories or
/// is one of its files. A file that is itself a link counts as none, so a
/// chat can't reach a file elsewhere by linking to it.
async fn reaches(places: &Places, file: &Path) -> bool {
    if places
        .resolved
        .as_ref()
        .is_some_and(|directory| file.starts_with(directory))
    {
        return true;
    }
    for directory in &places.directories {
        if let Ok(directory) = tokio::fs::canonicalize(directory).await
            && file.starts_with(&directory)
        {
            return true;
        }
    }
    for kept in &places.files {
        let linked = tokio::fs::symlink_metadata(kept)
            .await
            .map_or(true, |metadata| metadata.file_type().is_symlink());
        if !linked
            && tokio::fs::canonicalize(kept)
                .await
                .is_ok_and(|kept| kept == file)
        {
            return true;
        }
    }
    false
}

/// The extensions a shown file may have: pictures and videos.
const SHOWN: [&str; 17] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "avif", "heic", "svg", "mp4",
    "mov", "m4v", "webm", "mkv",
];

/// Whether `file` is called as a picture or a video is.
fn is_picture_or_video(file: &Path) -> bool {
    file.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            SHOWN
                .iter()
                .any(|shown| shown.eq_ignore_ascii_case(extension))
        })
}
