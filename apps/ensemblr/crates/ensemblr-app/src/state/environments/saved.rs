//! `environments.json`: the app's own list of the Environments it reaches
//! over SSH (ADR 0190), beside `layout.json`. A password never goes in it.

use std::io;
use std::path::{Path, PathBuf};

use ensemblr_core::paths::Places;

use crate::model::environment::SavedEnvironment;

/// Where the list lives.
pub(crate) fn file(places: &Places) -> PathBuf {
    places.app_layout().with_file_name("environments.json")
}

/// The saved list; a missing or unreadable file is an empty list, with the
/// reason logged: the app starts either way.
pub(crate) fn load(file: &Path) -> Vec<SavedEnvironment> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            tracing::warn!(%error, file = %file.display(), "couldn't read the Environments list");
            return Vec::new();
        }
    };
    serde_json::from_str(&text).unwrap_or_else(|error| {
        tracing::warn!(%error, file = %file.display(), "the Environments list isn't valid");
        Vec::new()
    })
}

/// Returns startup's saved `list` in order, keeping every SSH entry.
/// For each Fleet key, the first SSH entry survives, or the first entry
/// if none has SSH. The survivor takes the newest member revision from
/// the dropped Fleet-only entries if it is newer than its own.
pub(crate) fn repair(list: &[SavedEnvironment]) -> Vec<SavedEnvironment> {
    list.iter()
        .enumerate()
        .filter_map(|(at, entry)| {
            let Some(member) = &entry.fleet else {
                return Some(entry.clone());
            };
            let matching = list.iter().enumerate().filter(|(_, other)| {
                other
                    .fleet
                    .as_ref()
                    .is_some_and(|have| have.key == member.key)
            });
            let (survivor, _) = matching
                .clone()
                .min_by_key(|(_, other)| other.ssh.is_none())?;
            if at != survivor {
                return entry.ssh.as_ref().map(|_| entry.clone());
            }
            let newest = matching
                .filter(|(_, other)| other.ssh.is_none())
                .filter_map(|(_, other)| other.fleet.as_ref())
                .max_by_key(|have| have.revision)
                .filter(|have| have.revision > member.revision)
                .unwrap_or(member);
            Some(SavedEnvironment {
                fleet: Some(newest.clone()),
                ..entry.clone()
            })
        })
        .collect()
}

/// Writes `list` over `file`: beside it first, then renamed over it.
///
/// # Errors
///
/// When the folder can't be made or the file can't be written.
pub(crate) fn save(file: &Path, list: &[SavedEnvironment]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut partial = file.as_os_str().to_owned();
    partial.push(".partial");
    let text = serde_json::to_string_pretty(list).map_err(io::Error::other)?;
    std::fs::write(&partial, text)?;
    std::fs::rename(&partial, file)
}

#[cfg(test)]
mod tests {
    use ensemblr_client::SshTarget;
    use ensemblr_core::EnvironmentId;

    use super::*;

    fn entry(n: u128, host: &str) -> SavedEnvironment {
        SavedEnvironment::over_ssh(
            EnvironmentId::from_uuid(uuid::Uuid::from_u128(n)),
            format!("box {n}"),
            SshTarget {
                host: host.to_owned(),
                user: Some("me".to_owned()),
                port: None,
                identity: None,
            },
            None,
        )
    }

    #[test]
    fn a_saved_list_reads_back_as_written() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let file = dir.path().join("app").join("environments.json");
        let list = vec![entry(2, "a.example.com"), entry(3, "b")];
        save(&file, &list).expect("saves");
        assert_eq!(load(&file), list);
    }

    #[test]
    fn a_missing_or_broken_file_is_an_empty_list() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let file = dir.path().join("environments.json");
        assert_eq!(load(&file), []);
        std::fs::write(&file, "{").expect("writes");
        assert_eq!(load(&file), []);
    }

    #[test]
    fn the_file_never_holds_a_password() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let file = dir.path().join("environments.json");
        save(&file, &[entry(2, "h")]).expect("saves");
        let text = std::fs::read_to_string(&file).expect("reads");
        assert!(!text.to_lowercase().contains("password"));
    }
}
