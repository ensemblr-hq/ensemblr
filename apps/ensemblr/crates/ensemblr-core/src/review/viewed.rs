//! Viewed marks: per Workspace, not per source, and keyed by the content
//! the user saw, so a file that changes again loses its mark (guide 08
//! §Changes).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ContentHash;
use crate::RepoPath;

/// The files the user marked viewed, with the content they saw.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Viewed(pub BTreeMap<RepoPath, ContentHash>);

impl Viewed {
    /// Whether `path`, whose content is `current` now, is still viewed.
    #[must_use]
    pub fn is_viewed(&self, path: &RepoPath, current: Option<ContentHash>) -> bool {
        current.is_some_and(|current| self.0.get(path) == Some(&current))
    }
}

#[cfg(test)]
mod tests {
    use super::Viewed;
    use crate::RepoPath;
    use crate::review::ContentHash;

    #[test]
    fn a_mark_holds_only_while_the_content_is_what_was_seen() {
        let path = RepoPath::parse("a.rs").unwrap();
        let seen = ContentHash::from_bytes([1; 20]);
        let viewed = Viewed([(path.clone(), seen)].into());

        assert!(viewed.is_viewed(&path, Some(seen)));
        assert!(!viewed.is_viewed(&path, Some(ContentHash::from_bytes([2; 20]))));
        assert!(!viewed.is_viewed(&path, None));
    }
}
