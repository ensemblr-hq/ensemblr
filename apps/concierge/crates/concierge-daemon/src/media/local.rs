//! A local file an answer names: shown only inside the places its Task
//! reaches, read as the file it leads to, links and `..` resolved
//! (`ensemblr_media::local`, shared with Ensemblr's daemon).

use std::path::Path;

use concierge_protocol::{BlockReason, Media, MediaProblem};
use ensemblr_media::local::{self, Refused};

/// What a Task reaches: its Folders, its Project's and its Scratch, inside
/// which anything shows, and its Outputs, which each show wherever they
/// are.
pub(crate) type Places = local::Places;

/// What `path` shows as, relative to `base` when it isn't absolute.
pub(crate) async fn resolve(places: &Places, base: &Path, path: &Path) -> Media {
    match local::resolve(places, base, path).await {
        Ok(path) => Media::File { path },
        Err(refused) => Media::Blocked {
            name: local::name(path),
            reason: match refused {
                Refused::Missing => BlockReason::Failed(MediaProblem::Missing),
                Refused::NotAPicture => BlockReason::Failed(MediaProblem::NotAnImage),
                Refused::Outside => BlockReason::OutsideFolders,
                Refused::TooLarge => BlockReason::Failed(MediaProblem::TooLarge),
            },
        },
    }
}
