//! The pictures tool calls read (ADR 0132). Claude Code's `Read` of a
//! picture returns the picture itself, as an `image` block; the daemon
//! keeps it in the Task's picture cache, under its call, so the timeline
//! shows what Claude saw even once the file is gone. A read with nothing
//! kept shows the file it read, under the rules of an answer's local
//! picture: inside the Task's Folders, its Project's, its Scratch or its
//! Outputs, and at most 10 MB.

use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use concierge_protocol::{BlockReason, Media, MediaProblem};
use serde_json::Value;

use super::local::{self, Places};
use ensemblr_media::cache;
use ensemblr_media::fetch::MAX_PICTURE;

/// Where in a Task's picture cache the images its calls returned are kept.
const READS: &str = "reads";

/// Keeps the image a call's result `content` returned, if any, as `call`'s
/// in the picture cache `cache`. One past [`MAX_PICTURE`] isn't kept.
pub(crate) async fn keep(cache: &Path, call: &str, content: &Value) {
    let Some((media_type, data)) = ensemblr_harness::result_image(content) else {
        return;
    };
    // Base64 takes 4 bytes for every 3.
    let largest = usize::try_from(MAX_PICTURE / 3 * 4 + 4).unwrap_or(usize::MAX);
    if data.len() > largest {
        tracing::debug!(call, "a read's picture is too large to keep");
        return;
    }
    let Ok(bytes) = STANDARD.decode(data) else {
        tracing::debug!(call, "a read's picture isn't base64");
        return;
    };
    let directory = cache.join(READS);
    let (key, extension) = (cache::key(call), cache::extension(media_type));
    let stored =
        tokio::task::spawn_blocking(move || cache::store(&directory, &key, extension, &bytes))
            .await;
    match stored {
        Ok(Ok(_)) => {}
        Ok(Err(error)) => tracing::warn!(%error, call, "couldn't keep a read's picture"),
        Err(error) => tracing::warn!(%error, call, "couldn't keep a read's picture"),
    }
}

/// What the read `call` of `path` shows as: the picture its result
/// returned when [`keep`] kept it, or else the file at `path`, relative to
/// `base`, inside `places` and at most [`MAX_PICTURE`].
pub(crate) async fn resolve(
    cache: &Path,
    (places, base): (&Places, &Path),
    call: &str,
    path: &Path,
) -> Media {
    if let Some(kept) = cache::picture(&cache.join(READS), call) {
        return Media::File { path: kept };
    }
    match local::resolve(places, base, path).await {
        Media::File { path: file } => {
            let size = tokio::fs::metadata(&file)
                .await
                .map_or(0, |metadata| metadata.len());
            if size > MAX_PICTURE {
                let name = file.file_name().map_or_else(
                    || file.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                Media::Blocked {
                    name,
                    reason: BlockReason::Failed(MediaProblem::TooLarge),
                }
            } else {
                Media::File { path: file }
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use concierge_protocol::{BlockReason, Media, MediaProblem};
    use serde_json::json;

    use super::{MAX_PICTURE, keep, resolve};
    use crate::media::local::Places;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n not really";

    /// A cache, a Scratch with a picture in its work directory, and a
    /// directory outside the Task, canonical.
    fn places() -> (tempfile::TempDir, PathBuf, Places, PathBuf) {
        let top = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(top.path()).unwrap();
        let (cache, scratch, outside) = (
            root.join("cache"),
            root.join("scratch"),
            root.join("outside"),
        );
        for directory in [&scratch.join(".work/refs"), &outside] {
            std::fs::create_dir_all(directory).unwrap();
        }
        std::fs::write(scratch.join(".work/refs/rewind.jpg"), PNG).unwrap();
        std::fs::write(outside.join("id.png"), PNG).unwrap();
        let places = Places {
            directories: vec![scratch.clone()],
            files: Vec::new(),
            resolved: None,
        };
        (top, cache, places, root)
    }

    fn image_block(bytes: &[u8]) -> serde_json::Value {
        json!([{"type": "image", "source": {
            "type": "base64", "media_type": "image/png", "data": STANDARD.encode(bytes),
        }}])
    }

    #[tokio::test]
    async fn the_image_a_read_returned_shows_before_its_file_even_once_it_is_gone() {
        let (_top, cache, places, root) = places();
        let file = root.join("scratch/.work/refs/rewind.jpg");
        keep(&cache, "toolu_1", &image_block(b"what claude saw")).await;
        std::fs::remove_file(&file).unwrap();

        let Media::File { path } = resolve(&cache, (&places, &root), "toolu_1", &file).await else {
            panic!("not shown");
        };

        assert_eq!(path.extension().unwrap(), "png");
        assert_eq!(std::fs::read(path).unwrap(), b"what claude saw");
    }

    #[tokio::test]
    async fn a_read_with_nothing_kept_shows_its_file_in_the_scratch() {
        let (_top, cache, places, root) = places();
        let file = root.join("scratch/.work/refs/rewind.jpg");
        keep(&cache, "toolu_2", &json!("[an image, image/jpeg]")).await;

        assert_eq!(
            resolve(&cache, (&places, &root), "toolu_2", &file).await,
            Media::File { path: file }
        );
    }

    #[tokio::test]
    async fn a_read_outside_the_task_or_gone_shows_why_not() {
        let (_top, cache, places, root) = places();
        let blocked = |name: &str, reason| Media::Blocked {
            name: name.to_owned(),
            reason,
        };

        assert_eq!(
            resolve(&cache, (&places, &root), "c", &root.join("outside/id.png")).await,
            blocked("id.png", BlockReason::OutsideFolders)
        );
        assert_eq!(
            resolve(
                &cache,
                (&places, &root),
                "c",
                Path::new("/nowhere/gone.png")
            )
            .await,
            blocked("gone.png", BlockReason::Failed(MediaProblem::Missing))
        );
    }

    #[tokio::test]
    async fn a_read_past_10_mb_shows_that_it_is_too_large() {
        let (_top, cache, places, root) = places();
        let big = root.join("scratch/big.png");
        std::fs::File::create(&big)
            .unwrap()
            .set_len(MAX_PICTURE + 1)
            .unwrap();

        assert_eq!(
            resolve(&cache, (&places, &root), "c", &big).await,
            Media::Blocked {
                name: "big.png".to_owned(),
                reason: BlockReason::Failed(MediaProblem::TooLarge),
            }
        );
    }
}
