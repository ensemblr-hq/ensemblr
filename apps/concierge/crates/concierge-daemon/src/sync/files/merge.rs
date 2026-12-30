//! What to do with one file of a Project's Instructions or Memory when this
//! Machine and the log may each have changed it (ADR 0075).
//!
//! Each Machine remembers the version it last agreed with the log on: the
//! base. Comparing the file here and the log's with it says who changed
//! what. This is pure: it reads nothing and writes nothing.

use std::path::{Path, PathBuf};

use concierge_event::{BlobHash, ProjectFileRoot};

use super::memory_index;

/// The longest a Machine's name is in the name of a Conflict copy.
const MAX_MACHINE_PART: usize = 40;

/// What stands in for a Machine whose name has nothing a file name can
/// hold.
const NAMELESS_MACHINE: &str = "machine";

/// A file as this Machine has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Here {
    /// The hash of its bytes.
    pub(super) hash: BlobHash,
    /// When it was last modified, in milliseconds since the Unix epoch.
    pub(super) modified_millis: u64,
}

/// What the log says a file holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Log {
    /// Nothing: it was never stored, or it was removed.
    Absent,
    /// A version, as new as its event's clock reading.
    Stored {
        /// The hash of its bytes.
        hash: BlobHash,
        /// When its event was written, in milliseconds since the Unix epoch.
        at_millis: u64,
    },
    /// A file over the server's limit, which stays on the Machine that has
    /// it.
    TooLarge,
}

/// The three versions of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Versions {
    /// The file here, or `None` when there isn't one.
    pub(super) here: Option<Here>,
    /// What the log says.
    pub(super) log: Log,
    /// The version this Machine last agreed with the log on, or `None` when
    /// it never has, or agreed that there was no file.
    pub(super) base: Option<BlobHash>,
}

/// What to do with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// Nothing: the file here is the log's, and the base becomes it.
    InSync,
    /// The log changed it and this Machine didn't: write the log's version
    /// here, or remove the file when the log has none.
    TakeLog,
    /// This Machine changed it and the log didn't: send the file, made from
    /// the base.
    Send,
    /// Both changed it: merge the three versions.
    Merge,
    /// The log's version can't be had, and the file here hasn't changed.
    Leave,
}

/// What to do with a file whose versions are `versions`.
pub(super) fn decide(versions: &Versions) -> Step {
    let here = versions.here.map(|here| here.hash);
    let log = match versions.log {
        Log::Stored { hash, .. } => Some(hash),
        Log::Absent => None,
        Log::TooLarge => {
            return if here == versions.base {
                Step::Leave
            } else {
                Step::Send
            };
        }
    };
    if here == log {
        return Step::InSync;
    }
    match (here != versions.base, log != versions.base) {
        (false, true) => Step::TakeLog,
        (true, false) => Step::Send,
        (true, true) => match (here, log) {
            // Removed on one side and changed on the other keeps the change.
            (None, Some(_)) => Step::TakeLog,
            (Some(_), None) => Step::Send,
            _ => Step::Merge,
        },
        (false, false) => Step::InSync,
    }
}

/// What merging two edits of a file made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Merged {
    /// The edits touched different lines: this holds both.
    Clean(Vec<u8>),
    /// The same lines differ, or a version isn't text.
    Conflict,
}

/// Merges `here` and `log`, which were both made from `base` (empty when
/// they weren't), line by line.
///
/// `newer_index` is `None` for any file but the index of a Memory. For that
/// one it says which of the two is newer, and lines that differ are no
/// conflict: [`memory_index::merge`] settles them (ADR 0320).
///
/// Returns the merged text, or a conflict.
pub(super) fn merge(
    base: Option<&[u8]>,
    here: &[u8],
    log: &[u8],
    newer_index: Option<Winner>,
) -> Merged {
    let (Ok(here), Ok(log)) = (std::str::from_utf8(here), std::str::from_utf8(log)) else {
        return Merged::Conflict;
    };
    let Ok(base) = std::str::from_utf8(base.unwrap_or_default()) else {
        return Merged::Conflict;
    };
    let merged = match newer_index {
        Some(Winner::Here) => Ok(memory_index::merge(base, log, here)),
        Some(Winner::Log) => Ok(memory_index::merge(base, here, log)),
        None => diffy::merge(base, here, log),
    };
    merged.map_or(Merged::Conflict, |text| Merged::Clean(text.into_bytes()))
}

/// Whose version of a conflicting file becomes the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Winner {
    /// The file here.
    Here,
    /// The log's version.
    Log,
}

/// The newer of two conflicting versions: the log's is as new as its
/// event's clock reading, the one here as the file's modification time. A
/// tie goes to the log, which the other Machines have.
pub(super) fn winner(here_modified_millis: u64, log_at_millis: u64) -> Winner {
    if here_modified_millis > log_at_millis {
        Winner::Here
    } else {
        Winner::Log
    }
}

/// `machine`'s name as a file name can hold it: runs of anything but
/// letters, digits and `_` become one `-`.
pub(super) fn machine_part(machine: &str) -> String {
    let mut part = String::new();
    for character in machine.chars() {
        if character.is_alphanumeric() || character == '_' {
            part.push(character);
        } else if !part.ends_with('-') && !part.is_empty() {
            part.push('-');
        }
    }
    let part: String = part
        .trim_end_matches('-')
        .chars()
        .take(MAX_MACHINE_PART)
        .collect();
    let part = part.trim_end_matches('-');
    if part.is_empty() {
        NAMELESS_MACHINE.to_owned()
    } else {
        part.to_owned()
    }
}

/// Where the copy of `file`, the version that lost a conflict on `machine`,
/// goes: beside it, `CLAUDE.md` becoming `CLAUDE.conflict-<machine>.md` and
/// `notes/a.md` `notes/a.conflict-<machine>.md`. `attempt` 0 is the plain
/// name; a later one is numbered, for a copy that is there already.
pub(super) fn conflict_copy(file: &Path, machine: &str, attempt: u32) -> PathBuf {
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let part = machine_part(machine);
    let marker = if attempt == 0 {
        format!(".conflict-{part}")
    } else {
        format!(".conflict-{part}-{}", attempt + 1)
    };
    let copy = match name.rfind('.') {
        Some(dot) if dot > 0 => {
            let (stem, extension) = name.split_at(dot);
            format!("{stem}{marker}{extension}")
        }
        _ => format!("{name}{marker}"),
    };
    file.with_file_name(copy)
}

/// Whether `file`, relative to `root`, is a Conflict copy.
pub(super) fn is_conflict_copy(root: ProjectFileRoot, file: &Path) -> bool {
    let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    match root {
        ProjectFileRoot::Directory => {
            name.starts_with("CLAUDE.conflict-")
                && Path::new(name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        }
        ProjectFileRoot::Memory => name.contains(".conflict-"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use concierge_event::{BlobHash, ProjectFileRoot};

    use super::{
        Here, Log, Merged, Step, Versions, Winner, conflict_copy, decide, is_conflict_copy,
        machine_part, merge, winner,
    };

    fn hash(text: &str) -> BlobHash {
        BlobHash::of(text.as_bytes())
    }

    fn here(text: &str) -> Here {
        Here {
            hash: hash(text),
            modified_millis: 1_000,
        }
    }

    fn logged(text: &str) -> Log {
        Log::Stored {
            hash: hash(text),
            at_millis: 2_000,
        }
    }

    fn step(here: impl Into<Option<Here>>, log: Log, base: Option<&str>) -> Step {
        decide(&Versions {
            here: here.into(),
            log,
            base: base.map(hash),
        })
    }

    #[test]
    fn the_same_version_on_both_sides_needs_nothing() {
        assert_eq!(step(here("a"), logged("a"), Some("a")), Step::InSync);
        assert_eq!(step(here("b"), logged("b"), Some("a")), Step::InSync);
        assert_eq!(step(None, Log::Absent, None), Step::InSync);
    }

    #[test]
    fn a_newer_version_in_the_log_is_taken_when_this_machine_didnt_change_the_file() {
        assert_eq!(step(here("a"), logged("b"), Some("a")), Step::TakeLog);
    }

    #[test]
    fn a_file_changed_here_goes_up_when_the_log_still_has_the_base() {
        assert_eq!(step(here("b"), logged("a"), Some("a")), Step::Send);
    }

    #[test]
    fn a_new_file_goes_up() {
        assert_eq!(step(here("a"), Log::Absent, None), Step::Send);
    }

    #[test]
    fn a_file_both_sides_changed_is_merged() {
        assert_eq!(step(here("b"), logged("c"), Some("a")), Step::Merge);
        assert_eq!(step(here("b"), logged("c"), None), Step::Merge);
    }

    #[test]
    fn a_file_removed_here_is_removed_in_the_log_when_it_hasnt_changed_there() {
        assert_eq!(step(None, logged("a"), Some("a")), Step::Send);
    }

    #[test]
    fn a_file_removed_in_the_log_is_removed_here_when_it_hasnt_changed_here() {
        assert_eq!(step(here("a"), Log::Absent, Some("a")), Step::TakeLog);
    }

    #[test]
    fn a_change_wins_over_a_removal_on_either_side() {
        // Removed here, changed in the log.
        assert_eq!(step(None, logged("b"), Some("a")), Step::TakeLog);
        // Changed here, removed in the log.
        assert_eq!(step(here("b"), Log::Absent, Some("a")), Step::Send);
    }

    #[test]
    fn a_file_too_large_to_sync_stays_where_it_is() {
        assert_eq!(step(here("a"), Log::TooLarge, Some("a")), Step::Leave);
        assert_eq!(step(here("b"), Log::TooLarge, Some("a")), Step::Send);
    }

    #[test]
    fn edits_to_different_lines_merge_into_one_file() {
        let base = "one\ntwo\nthree\nfour\n";
        let here = "ONE\ntwo\nthree\nfour\n";
        let log = "one\ntwo\nthree\nFOUR\n";

        assert_eq!(
            merge(Some(base.as_bytes()), here.as_bytes(), log.as_bytes(), None),
            Merged::Clean(b"ONE\ntwo\nthree\nFOUR\n".to_vec())
        );
    }

    #[test]
    fn edits_to_the_same_line_are_a_conflict() {
        let base = "one\ntwo\nthree\n";
        let here = "one\nHERE\nthree\n";
        let log = "one\nLOG\nthree\n";

        assert_eq!(
            merge(Some(base.as_bytes()), here.as_bytes(), log.as_bytes(), None),
            Merged::Conflict
        );
    }

    #[test]
    fn two_files_with_no_base_in_common_are_a_conflict() {
        assert_eq!(merge(None, b"mine\n", b"theirs\n", None), Merged::Conflict);
    }

    #[test]
    fn a_version_that_isnt_text_is_a_conflict() {
        for newer_index in [None, Some(Winner::Here), Some(Winner::Log)] {
            assert_eq!(
                merge(Some(b"a\n"), &[0xff, 0xfe], b"b\n", newer_index),
                Merged::Conflict
            );
        }
    }

    #[test]
    fn an_index_merges_to_the_same_text_on_both_machines() {
        let (older, newer) = (b"- [a](a.md)\n", b"- [b](b.md)\n");
        let merged = Merged::Clean(b"- [a](a.md)\n- [b](b.md)\n".to_vec());

        assert_eq!(merge(None, older, newer, Some(Winner::Log)), merged);
        assert_eq!(merge(None, newer, older, Some(Winner::Here)), merged);
    }

    #[test]
    fn the_newer_version_wins_and_a_tie_goes_to_the_log() {
        assert_eq!(winner(3_000, 2_000), Winner::Here);
        assert_eq!(winner(1_000, 2_000), Winner::Log);
        assert_eq!(winner(2_000, 2_000), Winner::Log);
    }

    #[test]
    fn the_losing_version_is_kept_beside_the_file_named_for_its_machine() {
        assert_eq!(
            conflict_copy(Path::new("CLAUDE.md"), "laptop", 0),
            Path::new("CLAUDE.conflict-laptop.md")
        );
        assert_eq!(
            conflict_copy(Path::new("notes/a.md"), "Philipp's MacBook", 0),
            Path::new("notes/a.conflict-Philipp-s-MacBook.md")
        );
        assert_eq!(
            conflict_copy(Path::new("MEMORY"), "laptop", 0),
            Path::new("MEMORY.conflict-laptop")
        );
    }

    #[test]
    fn a_second_copy_for_the_same_machine_is_numbered_not_overwritten() {
        assert_eq!(
            conflict_copy(Path::new("CLAUDE.md"), "laptop", 1),
            Path::new("CLAUDE.conflict-laptop-2.md")
        );
    }

    #[test]
    fn a_machines_name_is_made_safe_for_a_file_name() {
        assert_eq!(machine_part("laptop"), "laptop");
        assert_eq!(machine_part("  ../Studio / 2  "), "Studio-2");
        assert_eq!(machine_part("???"), "machine");
        assert_eq!(machine_part(&"x".repeat(100)).len(), 40);
    }

    #[test]
    fn conflict_copies_are_told_from_the_files_they_are_copies_of() {
        let directory = ProjectFileRoot::Directory;
        let memory = ProjectFileRoot::Memory;

        assert!(is_conflict_copy(
            directory,
            Path::new("CLAUDE.conflict-laptop.md")
        ));
        assert!(!is_conflict_copy(directory, Path::new("CLAUDE.md")));
        assert!(is_conflict_copy(
            memory,
            Path::new("notes/a.conflict-laptop.md")
        ));
        assert!(!is_conflict_copy(memory, Path::new("notes/a.md")));
    }
}
