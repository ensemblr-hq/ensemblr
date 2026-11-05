//! A Task's cache of the pictures and link cards its answers link to: one
//! file per address, named by a hash of it, in a private directory.

use std::fmt::Write as _;
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

/// The extensions a cached picture may have, by its content type.
const EXTENSIONS: [(&str, &str); 10] = [
    ("image/png", "png"),
    ("image/jpeg", "jpg"),
    ("image/gif", "gif"),
    ("image/webp", "webp"),
    ("image/svg+xml", "svg"),
    ("image/bmp", "bmp"),
    ("image/x-icon", "ico"),
    ("image/vnd.microsoft.icon", "ico"),
    ("image/tiff", "tiff"),
    ("image/avif", "avif"),
];

/// The extension of an image type not in [`EXTENSIONS`].
const OTHER: &str = "image";

/// The name every file cached for `url` starts with.
pub(crate) fn key(url: &str) -> String {
    let digest = Sha256::digest(url.as_bytes());
    let mut key = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        let _ = write!(key, "{byte:02x}");
    }
    key
}

/// The extension a picture of `content_type` is cached with.
pub(crate) fn extension(content_type: &str) -> &'static str {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    EXTENSIONS
        .iter()
        .find(|(known, _)| *known == essence)
        .map_or(OTHER, |(_, extension)| extension)
}

/// The picture cached under `key` in `directory`, if there is one.
pub(crate) fn picture(directory: &Path, key: &str) -> Option<PathBuf> {
    EXTENSIONS
        .iter()
        .map(|(_, extension)| *extension)
        .chain([OTHER])
        .map(|extension| directory.join(format!("{key}.{extension}")))
        .find(|path| path.is_file())
}

/// Writes `bytes` under `key` with `extension` in `directory`, made private
/// if it isn't there, and returns the file. A reader never sees half a
/// file: it is written beside its place, then moved there.
pub(crate) fn store(
    directory: &Path,
    key: &str,
    extension: &str,
    bytes: &[u8],
) -> io::Result<PathBuf> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    let file = directory.join(format!("{key}.{extension}"));
    let partial = directory.join(format!("{key}.{extension}.partial"));
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, &file)?;
    Ok(file)
}

/// A link card as the cache keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Card {
    pub(crate) title: String,
    pub(crate) thumbnail: Option<PathBuf>,
}

/// The card cached under `key` in `directory`, if there is one whose
/// thumbnail is still there.
pub(crate) fn card(directory: &Path, key: &str) -> Option<Card> {
    let text = std::fs::read(directory.join(format!("{key}.card.json"))).ok()?;
    let card: Card = serde_json::from_slice(&text).ok()?;
    card.thumbnail
        .as_ref()
        .is_none_or(|thumbnail| thumbnail.is_file())
        .then_some(card)
}

/// Caches `card` under `key` in `directory`.
pub(crate) fn store_card(directory: &Path, key: &str, card: &Card) -> io::Result<()> {
    let bytes = serde_json::to_vec(card).map_err(io::Error::other)?;
    store(directory, key, "card.json", &bytes).map(|_| ())
}
