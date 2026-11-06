//! A Task's link cards, kept beside the pictures in its cache
//! (`ensemblr_media::cache`).

use std::io;
use std::path::{Path, PathBuf};

pub(crate) use ensemblr_media::cache::key;
use ensemblr_media::cache::store;
use serde::{Deserialize, Serialize};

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
