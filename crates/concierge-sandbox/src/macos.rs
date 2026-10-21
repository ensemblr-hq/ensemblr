//! Seatbelt: the sandbox on macOS (ADR 0055).
//!
//! `sandbox-exec` starts `claude` under a profile built from the level's
//! [`Reach`], and everything it starts inherits it. The profile denies
//! everything, then allows what the level reaches. Seatbelt decides a path
//! by the last rule that matches it, so the rules go out in path order, a
//! directory's before those under it, the way the deepest rule decides in
//! [`Reach`]. It can't show a directory empty or under a layer of its own,
//! so what Linux shows empty is out of reach and caches are read-only; the
//! sandbox gets its own temporary directory instead of `/tmp`.
//!
//! The sandbox shares the machine's network. It may connect to two kinds of
//! port on `127.0.0.1` only: its proxy's, which the daemon picks for each
//! sandbox, and those an MCP server's exception forwards (ADR 0054). It may
//! listen on `127.0.0.1` and take connections there, but can't reach its own
//! server: that would take every port, and every port is every local
//! service. No Unix socket is reachable at all.
//!
//! What a Linux mount point keeps in place, a rule keeps here: no directory
//! above a path a rule decides can be renamed or removed, so the path keeps
//! the rule that holds it.
//!
//! Claude Code keeps its login in the keychain, and on Linux the sandbox
//! reads and writes it where it lies, in `~/.claude`. So here the sandbox
//! reaches the keychain's services and the login keychain's file, which it
//! must also write when Claude Code refreshes its login; the rest of
//! `~/Library/Keychains` stays out of reach. What the keychain's own access
//! rules let the `security` command read, the sandbox can read (ADR 0055).

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use concierge_core::Harness;
use tokio::process::Command;
use tokio::time::timeout;

use crate::network::NetworkPolicy;
use crate::proxy::{Endpoint, Proxy, ProxyError};
use crate::reach::{Reach, Show};
use crate::sandbox::{self, MCP_CONFIG, SETTINGS, Session};

/// The program's name. Concierge runs the system's own, in `/usr/bin`.
pub(crate) const PROGRAM: &str = "sandbox-exec";

/// Why no sandbox was tried at all.
pub(crate) const MISSING: &str = "macOS's sandbox-exec isn't in /usr/bin";

/// The sandbox's temporary directory, in its session directory.
const TEMPORARY: &str = "tmp";

/// The user's keychains, under the home directory.
const KEYCHAINS: &str = "Library/Keychains";

/// The login keychain's file in [`KEYCHAINS`]. The `security` command
/// replaces it with a copy it wrote beside it, named after it.
const LOGIN_KEYCHAIN: &str = "login.keychain-db";

/// Where `claude` inside the sandbox finds the init: its own path without
/// links, which the profile lets the sandbox read and run. Seatbelt has no
/// mounts, so the path is the same inside as out.
pub(crate) fn init_inside(init: &Path) -> PathBuf {
    std::fs::canonicalize(init).unwrap_or_else(|_| init.to_owned())
}

/// What an earlier sandbox may have left in a session directory. Its
/// temporary directory goes with the sandbox that made it.
pub(crate) const LEFTOVERS: [&str; 2] = [SETTINGS, MCP_CONFIG];

/// How long a probe gets.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// What the probe runs.
const PROBE_PROGRAM: &str = "/usr/bin/true";

/// What every process needs that isn't a file or the network: to start
/// programs, to see and signal only its own sandbox's processes, to log,
/// to look up users, to read the hardware's description, and to reach the
/// keychain's services, which hold Claude Code's login. The services and
/// `sysctl`s follow `sandbox-runtime`'s macOS profile, less the ones that
/// reach other apps: Launch Services, distributed notifications and the
/// power management client that can put the machine to sleep.
const BASE: &str = r#"(allow process-exec)
(allow process-fork)
(allow process-info* (target same-sandbox))
(allow signal (target same-sandbox))
(allow mach-priv-task-port (target same-sandbox))
(allow user-preference-read)
(allow mach-lookup
  (global-name "com.apple.audio.systemsoundserver")
  (global-name "com.apple.FontObjectsServer")
  (global-name "com.apple.fonts")
  (global-name "com.apple.logd")
  (global-name "com.apple.PowerManagement.control")
  (global-name "com.apple.system.logger")
  (global-name "com.apple.system.notification_center")
  (global-name "com.apple.system.opendirectoryd.libinfo")
  (global-name "com.apple.system.opendirectoryd.membership")
  (global-name "com.apple.bsd.dirhelper")
  (global-name "com.apple.securityd.xpc")
  (global-name "com.apple.SecurityServer"))
(allow ipc-posix-shm)
(allow ipc-posix-sem)
(allow iokit-open
  (iokit-registry-entry-class "IOSurfaceRootUserClient")
  (iokit-user-client-class "IOSurfaceSendRight"))
(allow iokit-get-properties)
(allow system-socket (require-all (socket-domain AF_SYSTEM) (socket-protocol 2)))
(allow sysctl-read
  (sysctl-name "hw.activecpu")
  (sysctl-name "hw.busfrequency_compat")
  (sysctl-name "hw.byteorder")
  (sysctl-name "hw.cacheconfig")
  (sysctl-name "hw.cachelinesize_compat")
  (sysctl-name "hw.cpufamily")
  (sysctl-name "hw.cpufrequency")
  (sysctl-name "hw.cpufrequency_compat")
  (sysctl-name "hw.cputype")
  (sysctl-name "hw.l1dcachesize_compat")
  (sysctl-name "hw.l1icachesize_compat")
  (sysctl-name "hw.l2cachesize_compat")
  (sysctl-name "hw.l3cachesize_compat")
  (sysctl-name "hw.logicalcpu")
  (sysctl-name "hw.logicalcpu_max")
  (sysctl-name "hw.machine")
  (sysctl-name "hw.memsize")
  (sysctl-name "hw.model")
  (sysctl-name "hw.ncpu")
  (sysctl-name "hw.nperflevels")
  (sysctl-name "hw.packages")
  (sysctl-name "hw.pagesize_compat")
  (sysctl-name "hw.pagesize")
  (sysctl-name "hw.physicalcpu")
  (sysctl-name "hw.physicalcpu_max")
  (sysctl-name "hw.tbfrequency_compat")
  (sysctl-name "hw.vectorunit")
  (sysctl-name "kern.argmax")
  (sysctl-name "kern.bootargs")
  (sysctl-name "kern.hostname")
  (sysctl-name "kern.maxfiles")
  (sysctl-name "kern.maxfilesperproc")
  (sysctl-name "kern.maxproc")
  (sysctl-name "kern.ngroups")
  (sysctl-name "kern.osproductversion")
  (sysctl-name "kern.osrelease")
  (sysctl-name "kern.ostype")
  (sysctl-name "kern.osvariant_status")
  (sysctl-name "kern.osversion")
  (sysctl-name "kern.secure_kernel")
  (sysctl-name "kern.tcsm_available")
  (sysctl-name "kern.tcsm_enable")
  (sysctl-name "kern.usrstack64")
  (sysctl-name "kern.version")
  (sysctl-name "kern.willshutdown")
  (sysctl-name "machdep.cpu.brand_string")
  (sysctl-name "machdep.ptrauth_enabled")
  (sysctl-name "security.mac.lockdown_mode_state")
  (sysctl-name "sysctl.proc_cputype")
  (sysctl-name "vm.loadavg")
  (sysctl-name-prefix "hw.optional.arm")
  (sysctl-name-prefix "hw.optional.arm.")
  (sysctl-name-prefix "hw.optional.armv8_")
  (sysctl-name-prefix "hw.perflevel")
  (sysctl-name-prefix "kern.proc.pgrp.")
  (sysctl-name-prefix "kern.proc.pid.")
  (sysctl-name-prefix "machdep.cpu.")
  (sysctl-name-prefix "net.routetable."))
(allow sysctl-write (sysctl-name "kern.tcsm_enable"))
(allow file-read* file-write* file-ioctl
  (literal "/dev/null")
  (literal "/dev/zero")
  (literal "/dev/tty")
  (literal "/dev/dtracehelper"))
(allow file-read* file-ioctl
  (literal "/dev/random")
  (literal "/dev/urandom"))
(allow file-read* file-write* (subpath "/dev/fd"))
(allow file-read* (literal "/dev") (literal "/dev/stdin") (literal "/dev/stdout") (literal "/dev/stderr"))
(allow file-read* (literal "/"))
"#;

/// Where Seatbelt may be: the system's own `sandbox-exec` alone.
pub(crate) fn candidates(_paths: &[&OsStr]) -> Vec<PathBuf> {
    vec![Path::new("/usr/bin").join(PROGRAM)]
}

/// Starts the proxy on a port of `127.0.0.1`, the one the profile lets the
/// sandbox connect to.
pub(crate) async fn start_proxy(
    reach: &Reach,
    _session: &Path,
    refusal: String,
) -> Result<Proxy, ProxyError> {
    Proxy::start_on_loopback(
        reach.network().clone(),
        reach.ports(),
        reach.connector_hosts(),
        refusal,
    )
    .await
}

/// The Claude Code settings, where they are: the sandbox reads them in
/// place.
pub(crate) fn settings(session: &Path) -> PathBuf {
    inside(session, SETTINGS)
}

/// The file `name` in the session directory, where the sandbox reads it in
/// place.
pub(crate) fn inside(session: &Path, name: &str) -> PathBuf {
    session.join(name)
}

/// What starts a `claude` under Seatbelt: the profile for `reach`, the
/// proxy's port, and a temporary directory of the sandbox's own in place of
/// `/tmp`, for every tool and for Claude Code, which would otherwise use
/// `/tmp/claude-<uid>` (`CLAUDE_CODE_TMPDIR`). Behind an allowlist, a Codex
/// Task's also gets the certificates it trusts as a file ([`codex_roots`]).
pub(crate) fn entry(
    reach: &Reach,
    _overlays: bool,
    init: &Path,
    session: &Session<'_>,
    _working_directory: &Path,
) -> sandbox::Entry {
    let port = match session.proxy {
        Endpoint::Loopback(address) => address.port(),
        // `start_proxy` listens on loopback; a socket would be unreachable.
        Endpoint::Socket(_) => 0,
    };
    // Seatbelt decides by paths without links, as macOS's `/var` is.
    let directory =
        std::fs::canonicalize(session.directory).unwrap_or_else(|_| session.directory.to_owned());
    let temporary = directory.join(TEMPORARY);
    let profile = profile(reach, &directory, port, &init_inside(init));
    sandbox::Entry {
        arguments: vec!["-p".into(), profile.into(), "--".into()],
        directories: vec![TEMPORARY],
        proxy: format!("127.0.0.1:{port}"),
        environment: [
            ("TMPDIR", OsString::from(&temporary)),
            ("CLAUDE_CODE_TMPDIR", OsString::from(&temporary)),
        ]
        .into_iter()
        .chain(codex_roots(reach))
        .collect(),
    }
}

/// The system's certificates as a file, which every sandbox reads under
/// `/etc`.
const CERTIFICATES: &str = "/etc/ssl/cert.pem";

/// Where the trust service is out of reach, points a Codex Task's Codex at
/// [`CERTIFICATES`]. Its HTTP client otherwise asks that service about every
/// certificate and, denied, fails every request; given a file it checks
/// them itself. Any other Task's sandbox is left as it was.
fn codex_roots(reach: &Reach) -> Option<(&'static str, OsString)> {
    (reach.harness() == Harness::Codex && !trust_service(reach))
        .then(|| ("CODEX_CA_CERTIFICATE", OsString::from(CERTIFICATES)))
}

/// Whether the sandbox may ask the system's trust service about
/// certificates: only where the network is open, since it fetches what a
/// certificate points at past the proxy.
fn trust_service(reach: &Reach) -> bool {
    matches!(reach.network(), NetworkPolicy::Open)
}

/// The Seatbelt profile for a sandbox that reaches `reach`, whose session
/// directory is `session` and whose proxy listens on `proxy_port`. `init`,
/// which a Connector's program on this computer is reached through
/// (ADR 0056), can be read and so run, wherever it is, and not written.
pub(crate) fn profile(reach: &Reach, session: &Path, proxy_port: u16, init: &Path) -> String {
    let mut profile = String::from("(version 1)\n(deny default)\n");
    profile.push_str(BASE);
    network(&mut profile, reach, proxy_port);
    // What a rule decides, and of those what the sandbox reaches.
    let mut decided: Vec<PathBuf> = Vec::new();
    let mut reached: Vec<PathBuf> = Vec::new();
    for (path, show) in reach.shown().iter() {
        file_rule(&mut profile, path, show);
        decided.push(path.to_owned());
        if !matches!(show, Show::Omit | Show::Empty) {
            reached.push(path.to_owned());
        }
    }
    let settings = session.join(SETTINGS);
    let servers = session.join(MCP_CONFIG);
    let temporary = session.join(TEMPORARY);
    rule(&mut profile, "allow", "file-read*", "literal", &settings);
    rule(&mut profile, "allow", "file-read*", "literal", &servers);
    rule(
        &mut profile,
        "allow",
        "file-read* file-write*",
        "subpath",
        &temporary,
    );
    // Read-only wherever it is, so no sandbox can swap the program another
    // Task's sandbox runs.
    rule(&mut profile, "allow", "file-read*", "literal", init);
    rule(&mut profile, "deny", "file-write*", "literal", init);
    let login = keychain(&mut profile, reach.home());
    reached.extend([settings, servers, temporary, login, init.to_owned()]);
    decided.extend(reached.iter().cloned());
    // Over the writable directories they're in, so those stay whole.
    for path in reach.protected() {
        rule(&mut profile, "deny", "file-write*", "subpath", path);
        decided.push(path.clone());
    }
    // A path can be looked up through every directory above what's shown,
    // though those directories can't be listed.
    for directory in &ancestors(&reached) {
        rule(
            &mut profile,
            "allow",
            "file-read-metadata",
            "literal",
            directory,
        );
    }
    // None of the directories above what a rule decides can be moved aside
    // or replaced, so every path keeps the rule that holds it.
    for directory in &ancestors(&decided) {
        rule(
            &mut profile,
            "deny",
            "file-write-unlink file-write-create",
            "literal",
            directory,
        );
    }
    profile
}

/// The rules that let the `security` command read and update the login
/// keychain under `home`: its file, the copies `security` writes beside it
/// and the lock files there. Returns the file's path.
fn keychain(profile: &mut String, home: &Path) -> PathBuf {
    let keychains = home.join(KEYCHAINS);
    let login = keychains.join(LOGIN_KEYCHAIN);
    rule(profile, "allow", "file-read*", "literal", &keychains);
    if let Some(text) = keychains.to_str().filter(|text| !text.contains('"')) {
        let directory = regex_escape(text);
        let name = regex_escape(LOGIN_KEYCHAIN);
        let _ = writeln!(
            profile,
            "(allow file-read* (regex #\"^{directory}/\\.fl[0-9A-F]+$\"))\n\
             (allow file-read* file-write* (regex #\"^{directory}/{name}\"))"
        );
    } else {
        tracing::warn!(
            directory = %keychains.display(),
            "this keychain's directory can't go in a Seatbelt profile; Claude Code won't find its login"
        );
    }
    login
}

/// `text` with every character a regular expression gives a meaning to
/// escaped.
fn regex_escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if "\\.^$|?*+()[]{}".contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// The rules that let the sandbox reach its proxy and its forwarded ports,
/// and listen on `127.0.0.1`. Where the level's network is open, Go's and
/// Swift's TLS, and Codex's, can ask the system's trust service about
/// certificates; an allowlist keeps it out, since it fetches what a
/// certificate points at.
fn network(profile: &mut String, reach: &Reach, proxy_port: u16) {
    let ports = std::iter::once(proxy_port).chain(reach.ports().iter().copied());
    for port in ports {
        let _ = writeln!(
            profile,
            "(allow network-outbound (remote ip \"localhost:{port}\"))"
        );
    }
    profile.push_str("(allow network-bind (local ip \"localhost:*\"))\n");
    profile.push_str("(allow network-inbound (local ip \"localhost:*\"))\n");
    if trust_service(reach) {
        profile.push_str("(allow mach-lookup (global-name \"com.apple.trustd.agent\"))\n");
    }
}

/// The rule for `path` and everything under it shown as `show`. Seatbelt
/// can't show a directory empty or under a layer, so an empty one is out of
/// reach and a cache read-only.
fn file_rule(profile: &mut String, path: &Path, show: Show) {
    match show {
        Show::Write => rule(profile, "allow", "file-read* file-write*", "subpath", path),
        Show::Read | Show::Cache => {
            rule(profile, "allow", "file-read*", "subpath", path);
            rule(profile, "deny", "file-write*", "subpath", path);
        }
        Show::Omit | Show::Empty => {
            rule(profile, "deny", "file-read* file-write*", "subpath", path);
        }
    }
}

/// Writes `(<action> <operations> (<filter> "<path>"))`. A path that isn't
/// Unicode can't be written into a profile; APFS and HFS+ names always
/// are, and what isn't named stays out of reach.
fn rule(profile: &mut String, action: &str, operations: &str, filter: &str, path: &Path) {
    if let Some(text) = path.to_str() {
        let _ = writeln!(
            profile,
            "({action} {operations} ({filter} {}))",
            quote(text)
        );
    } else {
        tracing::warn!(path = %path.display(), "a path that isn't Unicode can't go in a Seatbelt profile");
    }
}

/// `text` as a profile's string: in double quotes, with backslashes, quotes
/// and control characters escaped.
fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '\r' => quoted.push_str("\\r"),
            other if other.is_control() => {
                let _ = write!(quoted, "\\x{:02x}", u32::from(other));
            }
            other => quoted.push(other),
        }
    }
    quoted.push('"');
    quoted
}

/// Every directory above one of `paths`, `/` included, each once, in path
/// order.
fn ancestors(paths: &[PathBuf]) -> BTreeSet<PathBuf> {
    paths
        .iter()
        .flat_map(|path| path.ancestors().skip(1))
        .map(Path::to_owned)
        .collect()
}

/// Runs `/usr/bin/true` under a profile that denies everything but the
/// system, as every sandbox's does. Seatbelt can't apply a profile to a
/// process that already runs in one, so this fails when the daemon does.
pub(crate) async fn try_sandbox(program: &Path, _init: &Path) -> Result<(), String> {
    let mut profile = String::from("(version 1)\n(deny default)\n");
    profile.push_str(BASE);
    for path in ["/System", "/usr", "/private/var/db/timezone"] {
        rule(
            &mut profile,
            "allow",
            "file-read*",
            "subpath",
            Path::new(path),
        );
    }
    let mut command = Command::new(program);
    command
        .arg("-p")
        .arg(profile)
        .arg("--")
        .arg(PROBE_PROGRAM)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    match timeout(PROBE_TIMEOUT, command.output()).await {
        Ok(Ok(output)) if output.status.success() => Ok(()),
        Ok(Ok(output)) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(stderr.trim().lines().last().map_or_else(
                || format!("it exited with {}", output.status),
                str::to_owned,
            ))
        }
        Ok(Err(error)) => Err(error.to_string()),
        Err(_) => Err(format!(
            "it didn't finish within {} seconds",
            PROBE_TIMEOUT.as_secs()
        )),
    }
}

/// Always fails: Seatbelt can't put a layer of its own over a directory.
#[expect(
    clippy::unused_async,
    reason = "the same signature as bubblewrap's, which starts a process"
)]
pub(crate) async fn try_overlay(_program: &Path, _init: &Path) -> Result<(), String> {
    Err("Seatbelt shows caches read-only".to_owned())
}

/// What the user can change so a sandbox works. `found` says whether
/// `sandbox-exec` was there to try.
pub(crate) fn fix(found: bool, failure: Option<&str>) -> String {
    if !found {
        "macOS ships /usr/bin/sandbox-exec; check that it's there and executable, then restart \
         the Concierge daemon."
            .to_owned()
    } else if failure.is_some_and(|failure| failure.contains("Operation not permitted")) {
        "The Concierge daemon runs in a sandbox of its own, and macOS can't start one inside \
         another. Start the daemon from its launchd agent, then restart it."
            .to_owned()
    } else {
        "Check that `sandbox-exec -p '(version 1)(allow default)' /usr/bin/true` works for your \
         user, then restart the Concierge daemon."
            .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use concierge_core::{AccessLevel, Harness};

    use super::{CERTIFICATES, ancestors, codex_roots, profile, quote, regex_escape};
    use crate::config::{Config, ServerException};
    use crate::places::Places;
    use crate::reach::Reach;

    fn places(home: &Path) -> Places {
        Places {
            home: home.to_owned(),
            harness: Harness::ClaudeCode,
            codex_home: None,
            codex_state: None,
            pi_home: None,
            pi_session: None,
            pi_extension: None,
            memory: None,
            skills: None,
            scratch: home.join("data/scratch/me"),
            project: None,
            folders: vec![home.join("Taxes")],
            private: vec![home.join("data")],
            programs: Vec::new(),
            working_directory: home.join("data/scratch/me"),
            session: None,
            earlier: Vec::new(),
        }
    }

    fn world() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(root.path()).unwrap().join("home");
        for directory in [".ssh", "Taxes/.git/hooks", "data/scratch/me", ".claude"] {
            fs::create_dir_all(home.join(directory)).unwrap();
        }
        (root, home)
    }

    /// The line holding `needle`, by its position in the profile.
    fn line_of(profile: &str, needle: &str) -> usize {
        profile
            .lines()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("no line with {needle} in\n{profile}"))
    }

    #[test]
    fn a_profile_denies_everything_first_then_allows_in_path_order() {
        let (_root, home) = world();
        let reach =
            Reach::new(AccessLevel::HomeAccess, &places(&home), &Config::default()).unwrap();

        let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init"));

        assert!(profile.starts_with("(version 1)\n(deny default)\n"));
        let home_text = home.display().to_string();
        let writes_home = line_of(
            &profile,
            &format!("(allow file-read* file-write* (subpath \"{home_text}\"))"),
        );
        let hides_keys = line_of(
            &profile,
            &format!("(deny file-read* file-write* (subpath \"{home_text}/.ssh\"))"),
        );
        assert!(writes_home < hides_keys, "{profile}");
    }

    #[test]
    fn the_sandbox_connects_only_to_its_proxy_and_the_forwarded_ports() {
        let (_root, home) = world();
        let config = Config {
            allow: Vec::new(),
            servers: vec![ServerException {
                name: "mail".to_owned(),
                read: Vec::new(),
                write: Vec::new(),
                hosts: Vec::new(),
                ports: vec![2587],
            }],
        };
        let reach = Reach::new(AccessLevel::Sandboxed, &places(&home), &config).unwrap();

        let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init"));
        let outbound: Vec<&str> = profile
            .lines()
            .filter(|line| line.contains("network-outbound"))
            .collect();

        assert_eq!(
            outbound,
            [
                "(allow network-outbound (remote ip \"localhost:4000\"))",
                "(allow network-outbound (remote ip \"localhost:2587\"))",
            ]
        );
        assert!(!profile.contains("unix-socket"));
        assert!(!profile.contains("AF_UNIX"));
        assert!(!profile.contains("trustd"), "an allowlist keeps trustd out");
    }

    #[test]
    fn only_an_open_network_reaches_the_trust_service() {
        let (_root, home) = world();
        let reach =
            Reach::new(AccessLevel::HomeAccess, &places(&home), &Config::default()).unwrap();

        let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init"));

        assert!(profile.contains("com.apple.trustd.agent"));
    }

    #[test]
    fn behind_an_allowlist_codex_trusts_the_systems_certificate_file_it_can_read() {
        let (_root, home) = world();
        let places = Places {
            harness: Harness::Codex,
            ..places(&home)
        };
        let sandboxed = Reach::new(AccessLevel::Sandboxed, &places, &Config::default()).unwrap();
        let open = Reach::new(AccessLevel::HomeAccess, &places, &Config::default()).unwrap();

        let (name, file) = codex_roots(&sandboxed).expect("a certificate file");

        assert_eq!(name, "CODEX_CA_CERTIFICATE");
        assert_eq!(file, CERTIFICATES);
        // Seatbelt decides by the path without links: `/private/etc`.
        assert!(sandboxed.shows(&fs::canonicalize(CERTIFICATES).unwrap()));
        assert_eq!(codex_roots(&open), None, "trustd is reachable there");
    }

    #[test]
    fn a_claude_code_task_behind_an_allowlist_gets_no_codex_certificate_file() {
        let (_root, home) = world();
        for level in [AccessLevel::Sandboxed, AccessLevel::FolderAccess] {
            let reach = Reach::new(level, &places(&home), &Config::default()).unwrap();

            assert_eq!(codex_roots(&reach), None, "{level}");
        }
    }

    #[test]
    fn protected_entries_and_every_directory_above_them_stay_in_place() {
        let (_root, home) = world();
        fs::write(home.join("Taxes/.git/config"), "").unwrap();
        let reach = Reach::new(
            AccessLevel::FolderAccess,
            &places(&home),
            &Config::default(),
        )
        .unwrap();

        let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init"));

        let git = home.join("Taxes/.git");
        let config = git.join("config").display().to_string();
        let denied = line_of(
            &profile,
            &format!("(deny file-write* (subpath \"{config}\"))"),
        );
        let taxes = home.join("Taxes").display().to_string();
        let writable = line_of(
            &profile,
            &format!("(allow file-read* file-write* (subpath \"{taxes}\"))"),
        );
        assert!(writable < denied, "{profile}");
        for directory in [&git, &home.join("Taxes"), &home] {
            assert!(
                profile.contains(&format!(
                    "(deny file-write-unlink file-write-create (literal \"{}\"))",
                    directory.display()
                )),
                "{}",
                directory.display()
            );
        }
    }

    #[test]
    fn the_session_gives_its_settings_to_read_and_its_temporary_directory_to_write() {
        let (_root, home) = world();
        let reach = Reach::new(AccessLevel::Sandboxed, &places(&home), &Config::default()).unwrap();
        let session = home.join("data/sandbox/1");

        let profile = profile(&reach, &session, 4000, Path::new("/init"));

        let private = line_of(
            &profile,
            &format!(
                "(deny file-read* file-write* (subpath \"{}\"))",
                home.join("data").display()
            ),
        );
        let settings = line_of(
            &profile,
            &format!(
                "(allow file-read* (literal \"{}\"))",
                session.join("settings.json").display()
            ),
        );
        let servers = line_of(
            &profile,
            &format!(
                "(allow file-read* (literal \"{}\"))",
                session.join("mcp.json").display()
            ),
        );
        let temporary = line_of(
            &profile,
            &format!(
                "(allow file-read* file-write* (subpath \"{}\"))",
                session.join("tmp").display()
            ),
        );
        assert!(
            private < settings && private < servers && private < temporary,
            "{profile}"
        );
    }

    #[test]
    fn every_directory_above_is_named_once_root_included() {
        let found = ancestors(&[PathBuf::from("/a/b/c"), PathBuf::from("/a/d")]);

        assert_eq!(
            found.into_iter().collect::<Vec<_>>(),
            ["/", "/a", "/a/b"].map(PathBuf::from)
        );
    }

    #[test]
    fn quotes_and_backslashes_in_a_path_are_escaped() {
        assert_eq!(quote(r#"/a "b"\c"#), r#""/a \"b\"\\c""#);
        assert_eq!(quote("/new\nline"), r#""/new\nline""#);
    }

    #[test]
    fn a_regular_expression_matches_a_path_only_as_written() {
        assert_eq!(
            regex_escape("/Users/a.b/My (Stuff)+"),
            r"/Users/a\.b/My \(Stuff\)\+"
        );
    }

    #[test]
    fn the_login_keychain_is_reached_and_the_rest_of_the_keychains_are_not() {
        let (_root, home) = world();
        fs::create_dir_all(home.join("Library/Keychains")).unwrap();
        let reach = Reach::new(AccessLevel::Sandboxed, &places(&home), &Config::default()).unwrap();

        let profile = profile(&reach, Path::new("/session"), 4000, Path::new("/init"));

        let keychains = home.join("Library/Keychains");
        let hidden = line_of(
            &profile,
            &format!(
                "(deny file-read* file-write* (subpath \"{}\"))",
                keychains.display()
            ),
        );
        let login = line_of(&profile, r#"/login\.keychain-db"))"#);
        assert!(hidden < login, "{profile}");
        assert!(
            profile
                .lines()
                .nth(login)
                .unwrap()
                .starts_with("(allow file-read* file-write* (regex #\"^"),
            "{profile}"
        );
    }
}
