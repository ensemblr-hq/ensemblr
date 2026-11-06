//! A local file an answer names: shown only inside the places its Task
//! reaches, read as the file it leads to, links and `..` resolved.

use std::path::{Path, PathBuf};

use concierge_protocol::{BlockReason, Media, MediaProblem};

/// What a Task reaches, as it was recorded: nothing here is canonical yet.
#[derive(Debug, Clone, Default)]
pub(crate) struct Places {
    /// Its Folders, its Project's and its Scratch: anything inside shows.
    pub(crate) directories: Vec<PathBuf>,
    /// Its Outputs: each shows wherever it is.
    pub(crate) outputs: Vec<PathBuf>,
}

/// What `path` shows as, relative to `base` when it isn't absolute.
pub(crate) async fn resolve(places: &Places, base: &Path, path: &Path) -> Media {
    let joined = if path.is_absolute() {
        path.to_owned()
    } else {
        base.join(path)
    };
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let missing = || Media::Blocked {
        name: name.clone(),
        reason: BlockReason::Failed(MediaProblem::Missing),
    };
    let Ok(file) = tokio::fs::canonicalize(&joined).await else {
        return missing();
    };
    if !tokio::fs::metadata(&file)
        .await
        .is_ok_and(|metadata| metadata.is_file())
    {
        return missing();
    }
    // Only a picture or a video, by what the file really is called once
    // links are followed: the UI hands what it shows to the system's own
    // app, which must never be asked to run a script named `clip.mp4`.
    if !is_picture_or_video(&file) {
        return Media::Blocked {
            name,
            reason: BlockReason::Failed(MediaProblem::NotAnImage),
        };
    }
    if reaches(places, &file).await {
        Media::File { path: file }
    } else {
        Media::Blocked {
            name,
            reason: BlockReason::OutsideFolders,
        }
    }
}

/// Whether `file`, canonical, is inside one of the places' directories or
/// is one of its Outputs. An Output that is itself a link counts as no
/// Output, so a Task can't reach a file elsewhere by linking to it.
async fn reaches(places: &Places, file: &Path) -> bool {
    for directory in &places.directories {
        if let Ok(directory) = tokio::fs::canonicalize(directory).await
            && file.starts_with(&directory)
        {
            return true;
        }
    }
    for output in &places.outputs {
        let linked = tokio::fs::symlink_metadata(output)
            .await
            .map_or(true, |metadata| metadata.file_type().is_symlink());
        if !linked
            && tokio::fs::canonicalize(output)
                .await
                .is_ok_and(|output| output == file)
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
