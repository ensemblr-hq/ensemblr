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
        SavedEnvironment {
            id: EnvironmentId::from_uuid(uuid::Uuid::from_u128(n)),
            name: format!("box {n}"),
            ssh: SshTarget {
                host: host.to_owned(),
                user: Some("me".to_owned()),
                port: None,
                identity: None,
            },
            command: None,
        }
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
