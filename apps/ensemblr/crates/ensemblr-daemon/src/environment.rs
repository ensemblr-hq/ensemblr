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

/// The id minted for a file that couldn't keep it, so it lasts the run; the
/// lock also serialises the mint, so two readers never mint two ids.
static UNKEPT: Mutex<Option<(PathBuf, EnvironmentId)>> = Mutex::new(None);

/// What `Status` says about the Environment itself.
pub(crate) struct EnvironmentFacts {
    /// Its id.
    pub(crate) environment: EnvironmentId,
    /// Its Machine's name.
    pub(crate) machine: String,
    /// The home folder of the user the daemon runs as.
    pub(crate) home: PathBuf,
    /// The Machine's interface addresses, excluding loopback and bridge ports.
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

/// The id kept in `file`; if there is none that parses, a new one, kept
/// there. One that can't be kept is answered again until a later call keeps
/// it.
fn id(file: &Path) -> EnvironmentId {
    let mut unkept = UNKEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(id) = std::fs::read_to_string(file)
        .ok()
        .and_then(|text| text.trim().parse().ok())
    {
        return id;
    }
    let id = unkept
        .take()
        .filter(|(at, _)| at == file)
        .map_or_else(|| EnvironmentId::from_uuid(Uuid::now_v7()), |(_, id)| id);
    if let Err(error) = keep(file, &id.to_string()) {
        tracing::warn!(%error, "couldn't keep the Environment's id; it lasts this run only");
        *unkept = Some((file.to_owned(), id));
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

/// Returns the Machine's advertised IP addresses in OS order.
fn addresses() -> Vec<IpAddr> {
    advertised_addresses(Path::new("/sys/class/net"), interfaces().into_iter())
}

/// Returns every IP address of the Machine's interfaces, loopback included,
/// with the interface's name, in OS order. Empty when the OS can't say.
pub(crate) fn interfaces() -> Vec<(String, IpAddr)> {
    let Ok(interfaces) = nix::ifaddrs::getifaddrs() else {
        return Vec::new();
    };
    interfaces
        .filter_map(|interface| {
            let address = interface.address?;
            let ip = address
                .as_sockaddr_in()
                .map(|v4| IpAddr::V4(v4.ip()))
                .or_else(|| address.as_sockaddr_in6().map(|v6| IpAddr::V6(v6.ip())))?;
            Some((interface.interface_name, ip))
        })
        .collect()
}

/// Whether `interface` under `root` is a bridge port.
fn bridge_port(root: &Path, interface: &str) -> bool {
    root.join(interface).join("brport").is_dir()
}

/// Returns unique IPs from `interfaces` in order, excluding loopback and bridge ports under `root`.
fn advertised_addresses(
    root: &Path,
    interfaces: impl Iterator<Item = (String, IpAddr)>,
) -> Vec<IpAddr> {
    let mut found = Vec::new();
    for (name, ip) in interfaces {
        if !ip.is_loopback() && !found.contains(&ip) && !bridge_port(root, &name) {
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
    fn bridge_port_requires_a_brport_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("veth0/brport")).unwrap();
        std::fs::create_dir_all(root.join("docker0/bridge")).unwrap();
        std::fs::create_dir(root.join("eth0")).unwrap();
        assert!(super::bridge_port(root, "veth0"));
        for interface in ["docker0", "eth0", "missing"] {
            assert!(!super::bridge_port(root, interface));
        }
        assert!(!super::bridge_port(&root.join("missing"), "veth0"));
    }

    #[test]
    fn bridge_port_addresses_are_omitted_and_other_link_local_addresses_stay() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("veth0/brport")).unwrap();
        let interfaces = [
            ("veth0", "169.254.1.1"),
            ("veth0", "fe80::1"),
            ("veth0", "192.0.2.7"),
            ("eth0", "169.254.1.2"),
            ("docker0", "172.17.0.1"),
        ]
        .into_iter()
        .map(|(name, ip)| (name.to_owned(), ip.parse().unwrap()));
        assert_eq!(
            super::advertised_addresses(dir.path(), interfaces),
            ["169.254.1.2", "172.17.0.1"].map(|ip| ip.parse::<std::net::IpAddr>().unwrap())
        );
    }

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
    fn an_id_that_cannot_be_kept_lasts_the_run_and_is_kept_later() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("missing").join("environment-id");

        let first = id(&file);
        assert_eq!(id(&file), first);

        std::fs::create_dir(directory.path().join("missing")).unwrap();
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
