//! The Environment's own facts (ADR 0193): its id, kept in
//! `<data>/environment-id`, its Machine's name, the home folder of the user
//! the daemon runs as, the Machine's interface addresses and its log's tail.

use std::io::Write as _;
use std::net::IpAddr;
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_core::EnvironmentId;
use ensemblr_protocol::{Failure, Response};
use uuid::Uuid;

use crate::shared::Shared;

/// The most lines `LogTail` returns.
const LOG_TAIL_MAX: u16 = 200;

/// Serialises the first start's mint, so two readers never mint two ids.
static MINT: Mutex<()> = Mutex::new(());

/// What `Status` says about the Environment itself.
pub(crate) struct EnvironmentFacts {
    /// Its id.
    pub(crate) environment: EnvironmentId,
    /// Its Machine's name.
    pub(crate) machine: String,
    /// The home folder of the user the daemon runs as.
    pub(crate) home: PathBuf,
    /// The addresses of the Machine's interfaces, loopback left out.
    pub(crate) addresses: Vec<IpAddr>,
}

/// The facts. The id is read from `<data>/environment-id`, minted and kept
/// there the first time; when the file can't be written the id lasts the
/// run only, and the log says so.
pub(crate) fn facts(shared: &Shared) -> EnvironmentFacts {
    let uname = rustix::system::uname();
    EnvironmentFacts {
        environment: id(&shared.config.places.environment_id_file()),
        machine: uname.nodename().to_string_lossy().trim().to_owned(),
        home: std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from),
        addresses: addresses(),
    }
}

/// The id kept in `file`; a new one, kept, if there is none that parses.
fn id(file: &Path) -> EnvironmentId {
    let _turn = MINT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(id) = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| text.trim().parse().ok())
    {
        return id;
    }
    let id = EnvironmentId::from_uuid(Uuid::now_v7());
    if let Err(error) = keep(file, &id.to_string()) {
        tracing::warn!(%error, "couldn't keep the Environment's id; it lasts this run only");
    }
    id
}

/// Writes `line` to `file`, mode 0600, whole or not at all.
fn keep(file: &Path, line: &str) -> std::io::Result<()> {
    let temporary = file.with_extension(format!("{}.tmp", std::process::id()));
    let written = (|| {
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temporary)?;
        writeln!(out, "{line}")?;
        out.sync_all()?;
        std::fs::rename(&temporary, file)
    })();
    if written.is_err() {
        let _gone = std::fs::remove_file(&temporary);
    }
    written
}

/// The addresses of the Machine's interfaces that are up, loopback left out,
/// in the order the OS lists them, each once.
fn addresses() -> Vec<IpAddr> {
    let Ok(interfaces) = nix::ifaddrs::getifaddrs() else {
        return Vec::new();
    };
    let mut found: Vec<IpAddr> = Vec::new();
    for interface in interfaces {
        let Some(address) = interface.address else {
            continue;
        };
        let ip = if let Some(v4) = address.as_sockaddr_in() {
            IpAddr::V4(v4.ip())
        } else if let Some(v6) = address.as_sockaddr_in6() {
            IpAddr::V6(v6.ip())
        } else {
            continue;
        };
        if !ip.is_loopback() && !found.contains(&ip) {
            found.push(ip);
        }
    }
    found
}

/// `LogTail` → `LogTail`: the last `lines` lines (at most 200) of the
/// daemon's log file, redacted as the diagnostics bundle redacts. With no
/// file the daemon logs to the journal, and `journal` says so, with no lines.
pub(crate) async fn log_tail(shared: &Arc<Shared>, lines: u16) -> Result<Response, Failure> {
    let wanted = usize::from(lines.min(LOG_TAIL_MAX));
    let path = shared.config.places.log_file();
    let read = tokio::task::spawn_blocking(move || crate::diagnostics::log_lines(&path, wanted))
        .await
        .map_err(|_| Failure::Internal)?;
    let Some(read) = read else {
        return Ok(Response::LogTail {
            lines: Vec::new(),
            journal: true,
        });
    };
    let redaction = crate::diagnostics::Redaction::of(shared);
    Ok(Response::LogTail {
        lines: read.iter().map(|line| redaction.apply(line)).collect(),
        journal: false,
    })
}

#[cfg(test)]
mod tests {
    use super::{addresses, id, keep};

    #[test]
    fn the_id_is_minted_once_and_kept() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("environment-id");

        let first = id(&file);

        assert_eq!(id(&file), first);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap().trim(),
            first.to_string()
        );
    }

    #[test]
    fn the_id_file_is_private() {
        use std::os::unix::fs::PermissionsExt as _;
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("environment-id");

        keep(&file, "x").unwrap();

        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_file_that_is_not_an_id_is_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("environment-id");
        std::fs::write(&file, "not an id").unwrap();

        let minted = id(&file);

        assert_eq!(
            std::fs::read_to_string(&file).unwrap().trim(),
            minted.to_string()
        );
    }

    #[test]
    fn no_address_is_loopback() {
        assert!(addresses().iter().all(|ip| !ip.is_loopback()));
    }
}
