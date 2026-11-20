//! A local file an answer names: shown only inside the places its chat
//! reaches, read as the file it leads to, links and `..` resolved.

use std::io::BufReader;
use std::path::{Path, PathBuf};

use crate::decoded;

/// What a chat reaches, as it was recorded: nothing here is canonical yet.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// Directories anything inside of which shows.
    pub directories: Vec<PathBuf>,
    /// Files that each show wherever they are.
    pub files: Vec<PathBuf>,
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
    /// It takes more than [`decoded::MAX_DECODED`] once decoded.
    TooLarge,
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
/// canonical, a picture or a video, inside `places`, and at most
/// [`decoded::MAX_DECODED`] once decoded.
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
    // Opened only once it is known to be inside: the UI keeps every frame
    // of an animation decoded, so a few megabytes of GIF can take gigabytes.
    let opened = file.clone();
    let fits = tokio::task::spawn_blocking(move || {
        std::fs::File::open(opened).map(|opened| decoded::fits(BufReader::new(opened)))
    })
    .await;
    match fits {
        Ok(Ok(true)) => Ok(file),
        Ok(Ok(false)) => Err(Refused::TooLarge),
        Ok(Err(_)) | Err(_) => Err(Refused::Missing),
    }
}

/// Whether `file`, canonical, is inside one of the places' directories or
/// is one of its files. A file that is itself a link counts as none, so a
/// chat can't reach a file elsewhere by linking to it.
async fn reaches(places: &Places, file: &Path) -> bool {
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{Places, Refused, resolve};
    use crate::decoded::tests::{gif, huge_canvas};

    #[tokio::test]
    async fn a_local_picture_too_large_decoded_is_refused_and_a_small_one_shows() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("bomb.gif"), huge_canvas()).unwrap();
        std::fs::write(folder.path().join("small.gif"), gif(16, 2)).unwrap();
        let places = Places {
            directories: vec![folder.path().to_owned()],
            files: Vec::new(),
        };
        let base = folder.path();
        assert_eq!(
            resolve(&places, base, Path::new("bomb.gif")).await,
            Err(Refused::TooLarge)
        );
        assert!(resolve(&places, base, Path::new("small.gif")).await.is_ok());
    }
}
