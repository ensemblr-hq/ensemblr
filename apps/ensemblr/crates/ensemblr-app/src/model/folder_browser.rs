//! What the folder browser shows of another Environment's disk (phase 19,
//! ADR 0193): the listing the daemon answered, shortened, ordered and
//! filtered. Plain data; the entity that asks the daemon is
//! `state::folders`.

use std::path::{Component, Path, PathBuf};

use ensemblr_client::{FolderEntry, FolderEntryKind, FolderListing};

/// Where one listing stands.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum Listing {
    /// Asked; no answer yet.
    #[default]
    Loading,
    /// The answer.
    Ready(FolderListing),
    /// Why there is none, in words.
    Failed(String),
}

/// The steps from the root to `path`, each with the folder it names: what
/// the breadcrumb shows, a click on one going there. Under `home` the trail
/// starts at `~`.
pub(crate) fn crumbs(path: &Path, home: &Path) -> Vec<(String, PathBuf)> {
    let mut trail = Vec::new();
    let mut at = PathBuf::new();
    let under_home = path.starts_with(home) && home.components().count() > 1;
    for part in path.components() {
        at.push(part);
        let label = match part {
            Component::RootDir => "/".to_owned(),
            other => other.as_os_str().to_string_lossy().into_owned(),
        };
        trail.push((label, at.clone()));
    }
    if under_home {
        let keep = home.components().count();
        let mut short = vec![("~".to_owned(), home.to_path_buf())];
        short.extend(trail.into_iter().skip(keep));
        return short;
    }
    trail
}

/// What the browser lists of `entries`: folders (and links, which may lead
/// to one) first, then files, each group by name without regard to case;
/// hidden ones only when asked for.
pub(crate) fn shown(entries: &[FolderEntry], hidden: bool) -> Vec<&FolderEntry> {
    let mut rows: Vec<&FolderEntry> = entries
        .iter()
        .filter(|entry| hidden || !entry.hidden)
        .collect();
    rows.sort_by_cached_key(|entry| {
        (
            entry.kind == FolderEntryKind::File,
            entry.name.to_lowercase(),
        )
    });
    rows
}

/// Whether the browser goes into `entry` when it is opened.
pub(crate) fn opens(entry: &FolderEntry) -> bool {
    entry.kind != FolderEntryKind::File
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, kind: FolderEntryKind) -> FolderEntry {
        FolderEntry {
            name: name.to_owned(),
            kind,
            hidden: name.starts_with('.'),
        }
    }

    #[test]
    fn the_trail_starts_at_the_home_when_the_path_is_under_it() {
        let home = Path::new("/home/sam");
        let trail = crumbs(Path::new("/home/sam/code/app"), home);
        let names: Vec<&str> = trail.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["~", "code", "app"]);
        assert_eq!(trail[0].1, PathBuf::from("/home/sam"));
        assert_eq!(trail[2].1, PathBuf::from("/home/sam/code/app"));
    }

    #[test]
    fn the_trail_of_a_path_outside_the_home_starts_at_the_root() {
        let trail = crumbs(Path::new("/srv/app"), Path::new("/home/sam"));
        let names: Vec<&str> = trail.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["/", "srv", "app"]);
        assert_eq!(trail[1].1, PathBuf::from("/srv"));
    }

    #[test]
    fn folders_come_first_and_hidden_ones_wait_to_be_asked_for() {
        let entries = [
            entry("zeta", FolderEntryKind::Folder),
            entry("Alpha.txt", FolderEntryKind::File),
            entry(".git", FolderEntryKind::Folder),
            entry("beta", FolderEntryKind::Link),
        ];
        let names = |hidden| -> Vec<&str> {
            shown(&entries, hidden)
                .into_iter()
                .map(|entry| entry.name.as_str())
                .collect()
        };
        assert_eq!(names(false), ["beta", "zeta", "Alpha.txt"]);
        assert_eq!(names(true), [".git", "beta", "zeta", "Alpha.txt"]);
    }

    #[test]
    fn a_file_is_not_opened_into() {
        assert!(opens(&entry("a", FolderEntryKind::Folder)));
        assert!(opens(&entry("a", FolderEntryKind::Link)));
        assert!(!opens(&entry("a", FolderEntryKind::File)));
    }
}
