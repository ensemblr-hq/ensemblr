//! `account.json`: the signed-in Account, kept across restarts.
//!
//! It holds the Machine's token, so it is readable by the user alone, is
//! replaced in one rename, and its contents never reach the log.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use concierge_core::AccountId;
use concierge_sync::client::ServerAddress;
use concierge_sync::wire::MachineToken;
use serde::{Deserialize, Serialize};
use tokio::fs::{self, OpenOptions};
use tokio::io::AsyncWriteExt;

/// What `account.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Saved {
    /// The Sync server's address, in its normal form.
    pub(super) server: String,
    /// The address the Account is known by.
    pub(super) email: String,
    /// The Account.
    pub(super) account: String,
    /// What this Machine signs its requests with.
    pub(super) token: MachineToken,
}

/// Why `account.json` couldn't be read.
#[derive(Debug, thiserror::Error)]
pub(super) enum Unreadable {
    #[error("couldn't read it: {0}")]
    Io(#[from] io::Error),
    // The parse error alone, never the text: the text holds the token.
    #[error("it isn't what Concierge writes there: {0}")]
    Malformed(String),
}

impl Saved {
    /// The server's address, checked.
    pub(super) fn address(&self) -> Option<ServerAddress> {
        ServerAddress::parse(&self.server).ok()
    }
}

/// Reads `file`: `None` when there is none, so this Machine is signed out.
pub(super) fn read(file: &Path) -> Result<Option<Saved>, Unreadable> {
    let text = match std::fs::read(file) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let saved: Saved = serde_json::from_slice(&text).map_err(|error| {
        Unreadable::Malformed(format!("line {}, column {}", error.line(), error.column()))
    })?;
    let valid = saved.address().is_some() && saved.account.parse::<AccountId>().is_ok();
    if valid {
        Ok(Some(saved))
    } else {
        Err(Unreadable::Malformed(
            "its server or Account isn't one".to_owned(),
        ))
    }
}

/// Writes `saved` to `file`, readable by the user alone: to a file beside
/// it first, then renamed over it.
pub(super) async fn write(file: &Path, saved: &Saved) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(saved).map_err(io::Error::other)?;
    let temporary = temporary(file);
    // A file left by a crash keeps its mode when opened, so start afresh.
    remove(&temporary)?;
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)
        .await?;
    out.write_all(&text).await?;
    out.sync_all().await?;
    drop(out);
    fs::rename(&temporary, file).await?;
    // The rename lasts through a crash only once the directory is synced.
    match file.parent() {
        Some(directory) if !directory.as_os_str().is_empty() => {
            fs::File::open(directory).await?.sync_all().await
        }
        _ => Ok(()),
    }
}

/// Removes `file`, if it is there.
pub(super) fn remove(file: &Path) -> io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The file `write` fills before the rename.
fn temporary(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".tmp");
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use concierge_sync::wire::MachineToken;

    use super::{Saved, read, remove, write};

    fn saved() -> Saved {
        Saved {
            server: "https://sync.example.com".to_owned(),
            email: "ada@example.com".to_owned(),
            account: "67e55044-10b1-426f-9247-bb680e5fe0c8".to_owned(),
            token: MachineToken::new("secret-token".to_owned()),
        }
    }

    #[tokio::test]
    async fn the_account_is_written_for_the_user_alone_and_read_back() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("account.json");
        write(&file, &saved()).await.unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(read(&file).unwrap(), Some(saved()));
        assert!(!directory.path().join("account.json.tmp").exists());
    }

    #[tokio::test]
    async fn a_file_left_open_to_others_is_replaced_by_a_private_one() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("account.json");
        let left = directory.path().join("account.json.tmp");
        std::fs::write(&left, "{}").unwrap();
        std::fs::set_permissions(&left, std::fs::Permissions::from_mode(0o644)).unwrap();
        write(&file, &saved()).await.unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn no_file_means_signed_out() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("account.json");
        assert_eq!(read(&file).unwrap(), None);
        remove(&file).unwrap();
    }

    #[test]
    fn a_broken_file_is_refused_without_showing_its_contents() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("account.json");
        std::fs::write(&file, r#"{"token":"secret-token","#).unwrap();
        let error = read(&file).unwrap_err().to_string();
        assert!(!error.contains("secret-token"), "{error}");
    }
}
