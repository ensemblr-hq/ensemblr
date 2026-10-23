//! `accounts.json`: every Account this Machine is signed in to, kept across
//! restarts (ADR 0097), and the `account.json` a daemon from before it kept
//! its one Account in (ADR 0070).
//!
//! It holds the Machine's tokens, so it is readable by the user alone, is
//! replaced in one rename, and its contents never reach the log.

use std::io::{self, ErrorKind, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};

use concierge_core::{AccountId, MachineId};
use concierge_sync::client::ServerAddress;
use concierge_sync::wire::MachineToken;
use serde::{Deserialize, Serialize};

/// The version of `accounts.json` this daemon writes.
const VERSION: u32 = 2;

/// What `accounts.json` holds. A field added later takes a default, so a
/// file written before it still reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct File {
    version: u32,
    #[serde(default)]
    accounts: Vec<Saved>,
}

/// One Account in `accounts.json`.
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
    /// The Account's stream in the store: the Machine id its server knows
    /// this Machine by (ADR 0097).
    pub(super) stream: String,
    /// The Account key, in standard base64 (ADR 0098). `None` while the
    /// Account is locked here: signed in without its Recovery key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) key: Option<SecretText>,
    /// The Account key wrapped with the Recovery key, as the server handed
    /// it out, for unlocking the Account here later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) wrapped_key: Option<String>,
    /// The Account's public key for Collaborators, as the server handed it
    /// out, in standard base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) public_key: Option<String>,
    /// Whether another Machine or the server's operator signed this Machine
    /// out of the Account, which stays here without a token until the user
    /// signs in again or removes it (ADR 0097).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) signed_out_elsewhere: bool,
    /// The Alias the user gave the Account on this Machine (ADR 0100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) alias: Option<String>,
}

/// Text that is a secret: written to `accounts.json`, never to a log.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct SecretText(pub(super) String);

impl std::fmt::Debug for SecretText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretText(..)")
    }
}

/// What `account.json` held, before a Machine could have several Accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Legacy {
    pub(super) server: String,
    pub(super) email: String,
    pub(super) account: String,
    pub(super) token: MachineToken,
}

/// Why `accounts.json` or `account.json` couldn't be read.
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

    /// The Account, checked.
    pub(super) fn account_id(&self) -> Option<AccountId> {
        self.account.parse().ok()
    }

    /// The stream, checked.
    pub(super) fn stream_id(&self) -> Option<MachineId> {
        self.stream.parse().ok()
    }

    fn valid(&self) -> bool {
        self.address().is_some() && self.account_id().is_some() && self.stream_id().is_some()
    }
}

impl Legacy {
    /// The Account, checked.
    pub(super) fn account_id(&self) -> Option<AccountId> {
        self.account.parse().ok()
    }

    /// This entry in `accounts.json`, with `stream` as its stream.
    pub(super) fn with_stream(self, stream: MachineId) -> Saved {
        Saved {
            server: self.server,
            email: self.email,
            account: self.account,
            token: self.token,
            stream: stream.to_string(),
            key: None,
            wrapped_key: None,
            public_key: None,
            signed_out_elsewhere: false,
            alias: None,
        }
    }
}

/// Reads `accounts.json`: empty when there is none. An entry this daemon
/// can't use is left out, with a warning.
pub(super) fn read(file: &Path) -> Result<Vec<Saved>, Unreadable> {
    read_all(file).map(|(valid, _broken)| valid)
}

/// Reads `accounts.json` as [`read`] does, and also returns the entries it
/// left out, so that writing the file again keeps them.
pub(super) fn read_all(file: &Path) -> Result<(Vec<Saved>, Vec<Saved>), Unreadable> {
    let Some(text) = read_file(file)? else {
        return Ok((Vec::new(), Vec::new()));
    };
    let read: File = serde_json::from_slice(&text).map_err(|error| malformed(&error))?;
    let (valid, broken): (Vec<Saved>, Vec<Saved>) =
        read.accounts.into_iter().partition(Saved::valid);
    for saved in &broken {
        tracing::warn!(server = %saved.server, "left out an Account whose server, id or stream isn't one");
    }
    Ok((valid, broken))
}

/// Moves `file`, which couldn't be read, to a name of its own beside it,
/// so nothing writes over it, and returns where it went.
pub(super) fn set_aside(file: &Path) -> io::Result<PathBuf> {
    let mut name = file.as_os_str().to_owned();
    name.push(format!(
        ".unreadable-{}",
        chrono::Utc::now().timestamp_millis()
    ));
    let aside = PathBuf::from(name);
    std::fs::rename(file, &aside)?;
    Ok(aside)
}

/// Reads `account.json`, which a daemon from before several Accounts
/// wrote: `None` when there is none.
pub(super) fn read_legacy(file: &Path) -> Result<Option<Legacy>, Unreadable> {
    let Some(text) = read_file(file)? else {
        return Ok(None);
    };
    let legacy: Legacy = serde_json::from_slice(&text).map_err(|error| malformed(&error))?;
    let valid = ServerAddress::parse(&legacy.server).is_ok() && legacy.account_id().is_some();
    if valid {
        Ok(Some(legacy))
    } else {
        Err(Unreadable::Malformed(
            "its server or Account isn't one".to_owned(),
        ))
    }
}

fn read_file(file: &Path) -> Result<Option<Vec<u8>>, Unreadable> {
    match std::fs::read(file) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn malformed(error: &serde_json::Error) -> Unreadable {
    Unreadable::Malformed(format!("line {}, column {}", error.line(), error.column()))
}

/// Writes `accounts` to `file`, readable by the user alone: to a file
/// beside it first, then renamed over it. Blocks; run it off the async
/// threads.
pub(super) fn write(file: &Path, accounts: &[Saved]) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(&File {
        version: VERSION,
        accounts: accounts.to_vec(),
    })
    .map_err(io::Error::other)?;
    let temporary = temporary(file);
    // A file left by a crash keeps its mode when opened, so start afresh.
    remove(&temporary)?;
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    out.write_all(&text)?;
    out.sync_all()?;
    drop(out);
    std::fs::rename(&temporary, file)?;
    // The rename lasts through a crash only once the directory is synced.
    match file.parent() {
        Some(directory) if !directory.as_os_str().is_empty() => {
            std::fs::File::open(directory)?.sync_all()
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

    use super::{Saved, SecretText, read, read_legacy, remove, write};

    fn saved(server: &str) -> Saved {
        Saved {
            server: server.to_owned(),
            email: "ada@example.com".to_owned(),
            account: "67e55044-10b1-426f-9247-bb680e5fe0c8".to_owned(),
            token: MachineToken::new("secret-token".to_owned()),
            stream: "0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07".to_owned(),
            key: Some(SecretText("c2VjcmV0LWtleQ==".to_owned())),
            wrapped_key: Some("d3JhcHBlZA==".to_owned()),
            public_key: None,
            signed_out_elsewhere: false,
            alias: Some("Home".to_owned()),
        }
    }

    #[test]
    fn the_account_key_never_shows_in_debug_output() {
        let text = format!("{:?}", saved("https://sync.example.com"));
        assert!(!text.contains("c2VjcmV0LWtleQ=="), "{text}");
    }

    #[test]
    fn an_entry_from_before_keys_reads_as_locked() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("accounts.json");
        let mut old = serde_json::to_value(saved("https://sync.example.com")).unwrap();
        for field in ["key", "wrapped_key"] {
            old.as_object_mut().unwrap().remove(field);
        }
        let text = serde_json::json!({"version": 2, "accounts": [old]});
        std::fs::write(&file, text.to_string()).unwrap();

        let read = read(&file).unwrap();
        assert_eq!(read[0].key, None);
        assert_eq!(read[0].wrapped_key, None);
    }

    #[test]
    fn the_accounts_are_written_for_the_user_alone_and_read_back() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("accounts.json");
        let accounts = [
            saved("https://sync.example.com"),
            saved("https://work.example.com"),
        ];
        write(&file, &accounts).unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(read(&file).unwrap(), accounts);
        assert!(!directory.path().join("accounts.json.tmp").exists());
    }

    #[test]
    fn a_file_left_open_to_others_is_replaced_by_a_private_one() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("accounts.json");
        let left = directory.path().join("accounts.json.tmp");
        std::fs::write(&left, "{}").unwrap();
        std::fs::set_permissions(&left, std::fs::Permissions::from_mode(0o644)).unwrap();
        write(&file, &[saved("https://sync.example.com")]).unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn no_file_means_no_accounts() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("accounts.json");
        assert_eq!(read(&file).unwrap(), []);
        assert_eq!(
            read_legacy(&directory.path().join("account.json")).unwrap(),
            None
        );
        remove(&file).unwrap();
    }

    #[test]
    fn a_field_added_later_and_an_unusable_entry_dont_lose_the_others() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("accounts.json");
        let mut good = serde_json::to_value(saved("https://sync.example.com")).unwrap();
        good["later"] = serde_json::json!("from a later version");
        let mut bad = good.clone();
        bad["stream"] = serde_json::json!("not a uuid");
        let text = serde_json::json!({"version": 3, "accounts": [good, bad]});
        std::fs::write(&file, text.to_string()).unwrap();

        assert_eq!(read(&file).unwrap(), [saved("https://sync.example.com")]);
    }

    #[test]
    fn a_broken_file_is_refused_without_showing_its_contents() {
        let directory = tempfile::tempdir().unwrap();
        for name in ["accounts.json", "account.json"] {
            let file = directory.path().join(name);
            std::fs::write(&file, r#"{"token":"secret-token","#).unwrap();
            let error = if name == "accounts.json" {
                read(&file).unwrap_err().to_string()
            } else {
                read_legacy(&file).unwrap_err().to_string()
            };
            assert!(!error.contains("secret-token"), "{error}");
        }
    }
}
