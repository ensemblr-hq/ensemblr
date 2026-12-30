//! Which version of a Project's file two others both come from (ADR 0320).
//!
//! An event says which version its own was made from, and only that one. A
//! Machine that merged its own version with the log's names the log's, so
//! where its own went follows from the order the versions are in.

use std::collections::{BTreeSet, HashMap};

use concierge_event::{BlobHash, FileContent};
use concierge_store::ProjectFileEntry;

/// What the file held in `version`, or `None` when it wasn't there or was
/// too large to send.
pub(super) fn held(version: &ProjectFileEntry) -> Option<BlobHash> {
    match version.content {
        FileContent::Stored(blob) => Some(blob.hash),
        FileContent::TooLarge { .. } | FileContent::Removed => None,
    }
}

/// What the file held in the last version that both `sent` and the log's
/// newest version come from. `past` is every version of the file the log
/// has, the newest first. `None` when they have none in common, or it held
/// nothing.
///
/// `sent` is found by what it held, not by who sent it: another Machine may
/// have sent the same, and this one may have signed in again since, under
/// another id (ADR 0097).
pub(super) fn last_in_common(past: &[ProjectFileEntry], sent: BlobHash) -> Option<BlobHash> {
    let parents = parents(past);
    let same_as_sent = past
        .iter()
        .enumerate()
        .filter(|(_, version)| held(version) == Some(sent))
        .map(|(at, _)| at);
    let behind_sent = behind(&parents, same_as_sent);
    behind(&parents, [0])
        .intersection(&behind_sent)
        .next()
        .and_then(|at| past.get(*at))
        .and_then(held)
}

/// For each version in `past`, the newest first, where the older ones it
/// comes from are.
///
/// It comes from the one it was made from, the last before it that held what
/// its base says, or that removed the file when it has none, and from the same Machine's version before it, which a
/// merge there took in. The second doesn't count once another Machine made a
/// version from that one: that Machine carries it on, and this one may have
/// gone over to a version without it since. Counting it then would make its
/// lines read as removed.
fn parents(past: &[ProjectFileEntry]) -> Vec<Vec<usize>> {
    let mut last_that_held = HashMap::new();
    let mut last_of = HashMap::new();
    let mut carried_on = BTreeSet::new();
    let mut parents = Vec::with_capacity(past.len());
    for (at, version) in past.iter().enumerate().rev() {
        let made_from = last_that_held.get(&version.base).copied();
        if let Some((from, machine)) = made_from
            && machine != version.machine
        {
            carried_on.insert(from);
        }
        let own = last_of
            .insert(version.machine, at)
            .filter(|own| !carried_on.contains(own));
        if !matches!(version.content, FileContent::TooLarge { .. }) {
            last_that_held.insert(held(version), (at, version.machine));
        }
        parents.push(
            made_from
                .map(|(from, _)| from)
                .into_iter()
                .chain(own)
                .collect(),
        );
    }
    parents.reverse();
    parents
}

/// The versions at `starts` and all they come from, by `parents`.
fn behind(parents: &[Vec<usize>], starts: impl IntoIterator<Item = usize>) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    let mut left: Vec<usize> = starts.into_iter().collect();
    while let Some(at) = left.pop() {
        if found.insert(at) {
            left.extend(parents.get(at).into_iter().flatten());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use concierge_core::MachineId;
    use concierge_event::{BlobHash, BlobRef, FileContent, Hlc, ProjectFile, ProjectFileRoot};
    use concierge_store::ProjectFileEntry;
    use uuid::Uuid;

    use super::last_in_common;

    const LAPTOP: u128 = 1;
    const STUDIO: u128 = 2;
    const DESK: u128 = 3;

    /// The hash of `text`.
    fn hash(text: &str) -> BlobHash {
        BlobHash::of(text.as_bytes())
    }

    /// A file that holds `text`.
    fn text(text: &str) -> FileContent {
        FileContent::Stored(BlobRef {
            hash: hash(text),
            size: text.len() as u64,
            seal: None,
        })
    }

    /// What the last version that `sent` and the newest of `history` have in
    /// common held. `history` is each version's Machine, content and what it
    /// was made from, the oldest first.
    fn common(history: &[(u128, FileContent, Option<&str>)], sent: &str) -> Option<BlobHash> {
        let past: Vec<ProjectFileEntry> = history
            .iter()
            .map(|(machine, content, base)| ProjectFileEntry {
                file: ProjectFile {
                    root: ProjectFileRoot::Memory,
                    path: "MEMORY.md".into(),
                },
                content: *content,
                base: base.map(hash),
                machine: MachineId::from_uuid(Uuid::from_u128(*machine)),
                at: Hlc::new(1, 0),
            })
            .rev()
            .collect();
        last_in_common(&past, hash(sent))
    }

    #[test]
    fn versions_sent_one_after_the_other_part_where_the_first_was_made() {
        let history = [
            (LAPTOP, text("X"), None),
            (LAPTOP, text("Y"), Some("X")),
            (STUDIO, text("Z1"), Some("X")),
            (STUDIO, text("Z2"), Some("Z1")),
        ];

        assert_eq!(common(&history, "Y"), Some(hash("X")));
    }

    #[test]
    fn a_version_the_log_went_on_from_is_the_one_in_common() {
        let history = [
            (LAPTOP, text("Y"), None),
            (STUDIO, text("Z1"), Some("Y")),
            (STUDIO, text("Z2"), Some("Z1")),
        ];

        assert_eq!(common(&history, "Y"), Some(hash("Y")));
    }

    #[test]
    fn a_text_that_came_back_isnt_the_earlier_version_that_held_it() {
        let history = [
            (LAPTOP, text("X"), None),
            (LAPTOP, text("Y"), Some("X")),
            (STUDIO, text("X"), Some("Y")),
            (STUDIO, text("Z"), Some("X")),
        ];

        assert_eq!(common(&history, "Y"), Some(hash("Y")));
    }

    #[test]
    fn versions_made_from_nothing_have_none_in_common() {
        let history = [(LAPTOP, text("Y"), None), (STUDIO, text("Z"), None)];

        assert_eq!(common(&history, "Y"), None);
    }

    #[test]
    fn a_file_made_again_after_its_removal_comes_from_what_was_removed() {
        let history = [
            (LAPTOP, text("Y"), None),
            (STUDIO, FileContent::Removed, Some("Y")),
            (STUDIO, text("Z"), None),
        ];

        assert_eq!(common(&history, "Y"), Some(hash("Y")));
    }

    #[test]
    fn a_merge_comes_from_the_version_its_machine_had_sent_too() {
        let history = [
            (LAPTOP, text("X"), None),
            (LAPTOP, text("Y"), Some("X")),
            (STUDIO, text("Z"), Some("X")),
            (LAPTOP, text("YZ"), Some("Z")),
            (DESK, text("W"), Some("Y")),
        ];

        assert_eq!(common(&history, "YZ"), Some(hash("Y")));
    }

    /// The Studio carries the Laptop's Y on as YS. The Laptop takes that, then
    /// the Desk's Z in its place, and goes on from Z: its LZ holds nothing of Y.
    #[test]
    fn a_machine_that_went_over_to_a_version_without_its_own_doesnt_come_from_its_own() {
        let history = [
            (LAPTOP, text("X"), None),
            (LAPTOP, text("Y"), Some("X")),
            (STUDIO, text("YS"), Some("Y")),
            (DESK, text("Z"), Some("X")),
            (LAPTOP, text("LZ"), Some("Z")),
        ];

        assert_eq!(common(&history, "YS"), Some(hash("X")));
    }

    #[test]
    fn the_same_text_two_machines_sent_is_one_version() {
        let history = [
            (LAPTOP, text("Y"), None),
            (STUDIO, text("Y"), None),
            (STUDIO, text("Z1"), Some("Y")),
            (STUDIO, text("Z2"), Some("Z1")),
        ];

        assert_eq!(common(&history, "Y"), Some(hash("Y")));
    }

    /// The Desk never had the file and makes its own: that isn't a new start
    /// of the one the Studio's grew too large to send.
    #[test]
    fn a_file_made_apart_from_one_too_large_to_send_doesnt_come_from_it() {
        let history = [
            (LAPTOP, text("Y"), None),
            (STUDIO, FileContent::TooLarge { size: 1 }, Some("Y")),
            (DESK, text("Z"), None),
        ];

        assert_eq!(common(&history, "Y"), None);
    }
}
