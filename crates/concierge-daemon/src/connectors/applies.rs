//! Which catalog entries apply where (ADR 0056).
//!
//! A server from one directory's configuration, a Project's `.mcp.json` or
//! the user's settings for that directory, is loaded only by a `claude`
//! that runs there. So the catalog keeps it with its directory, and a Task,
//! a Project or a report sees it only where it applies. There it wins over
//! a server of the same name every `claude` loads, as Claude Code's own
//! scopes do.

use std::collections::BTreeMap;
use std::path::Path;

use concierge_core::ConnectorName;
use concierge_store::CatalogEntry;

/// The entries of `catalog` a `claude` in `directory` would load, one per
/// name, in name order: the directory's own where it has one, and the one
/// every `claude` loads otherwise.
pub(crate) fn in_directory<'a>(
    catalog: &'a [CatalogEntry],
    directory: &Path,
) -> Vec<&'a CatalogEntry> {
    let mut chosen: BTreeMap<&ConnectorName, &CatalogEntry> = BTreeMap::new();
    for entry in catalog {
        match entry.directory.as_deref() {
            None => {
                chosen.entry(&entry.name).or_insert(entry);
            }
            Some(own) if same_directory(own, directory) => {
                chosen.insert(&entry.name, entry);
            }
            Some(_) => {}
        }
    }
    chosen.into_values().collect()
}

/// The entries of `catalog` every `claude` loads, wherever it runs, in name
/// order: what applies with no directory in mind.
pub(crate) fn everywhere(catalog: &[CatalogEntry]) -> Vec<&CatalogEntry> {
    catalog
        .iter()
        .filter(|entry| entry.directory.is_none())
        .collect()
}

/// Every name in `catalog` once, in name order, with its most recently
/// seen definition: what the defaults are about, whichever directory a
/// Task runs in.
pub(crate) fn latest(catalog: &[CatalogEntry]) -> Vec<&CatalogEntry> {
    let mut chosen: BTreeMap<&ConnectorName, &CatalogEntry> = BTreeMap::new();
    for entry in catalog {
        chosen
            .entry(&entry.name)
            .and_modify(|kept| {
                if entry.seen > kept.seen {
                    *kept = entry;
                }
            })
            .or_insert(entry);
    }
    chosen.into_values().collect()
}

/// The entry for `name` a `claude` in `directory` would load, if any.
pub(crate) fn find<'a>(
    catalog: &'a [CatalogEntry],
    name: &ConnectorName,
    directory: &Path,
) -> Option<&'a CatalogEntry> {
    let mut found = None;
    for entry in catalog.iter().filter(|entry| entry.name == *name) {
        match entry.directory.as_deref() {
            None => found = found.or(Some(entry)),
            Some(own) if same_directory(own, directory) => return Some(entry),
            Some(_) => {}
        }
    }
    found
}

/// Whether `left` and `right` name the same directory, as written.
pub(crate) fn same_directory(left: &Path, right: &Path) -> bool {
    left.components().eq(right.components())
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::ConnectorName;
    use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};

    use super::{everywhere, find, in_directory, latest};

    fn entry(name: &str, directory: Option<&str>, seen: u64) -> CatalogEntry {
        CatalogEntry {
            name: ConnectorName::new(name).unwrap(),
            transport: CatalogTransport::Unknown,
            status: CatalogStatus::Connected,
            error: None,
            error_code: None,
            tools: Vec::new(),
            scope: None,
            source: None,
            directory: directory.map(PathBuf::from),
            reported_in: None,
            seen,
        }
    }

    fn catalog() -> Vec<CatalogEntry> {
        vec![
            entry("files", None, 1),
            entry("files", Some("/work/mail"), 3),
            entry("files", Some("/work/taxes"), 2),
            entry("linear", None, 1),
            entry("ledger", Some("/work/taxes"), 5),
        ]
    }

    fn seen(entries: &[&CatalogEntry]) -> Vec<(String, u64)> {
        entries
            .iter()
            .map(|entry| (entry.name.as_str().to_owned(), entry.seen))
            .collect()
    }

    #[test]
    fn a_directorys_own_server_applies_there_alone_and_wins_over_the_users() {
        let catalog = catalog();
        let pairs = |list: &[(&str, u64)]| -> Vec<(String, u64)> {
            list.iter()
                .map(|(name, seen)| ((*name).to_owned(), *seen))
                .collect()
        };

        assert_eq!(
            seen(&in_directory(&catalog, Path::new("/work/taxes"))),
            pairs(&[("files", 2), ("ledger", 5), ("linear", 1)])
        );
        assert_eq!(
            seen(&in_directory(&catalog, Path::new("/work/taxes/"))),
            pairs(&[("files", 2), ("ledger", 5), ("linear", 1)])
        );
        assert_eq!(
            seen(&in_directory(&catalog, Path::new("/home/ada"))),
            pairs(&[("files", 1), ("linear", 1)])
        );
        assert_eq!(
            seen(&everywhere(&catalog)),
            pairs(&[("files", 1), ("linear", 1)])
        );
        assert_eq!(
            seen(&latest(&catalog)),
            pairs(&[("files", 3), ("ledger", 5), ("linear", 1)])
        );
    }

    #[test]
    fn finding_a_name_takes_the_directorys_own_first() {
        let catalog = catalog();
        let files = ConnectorName::new("files").unwrap();
        let ledger = ConnectorName::new("ledger").unwrap();

        assert_eq!(
            find(&catalog, &files, Path::new("/work/mail")).map(|entry| entry.seen),
            Some(3)
        );
        assert_eq!(
            find(&catalog, &files, Path::new("/elsewhere")).map(|entry| entry.seen),
            Some(1)
        );
        assert!(find(&catalog, &ledger, Path::new("/work/mail")).is_none());
    }
}
