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
//! the rule that holds it. A read-only Folder is one of those paths: its
//! rule denies writes under it, even inside a writable directory. Nor can a
//! directory the sandbox writes be removed or renamed, so it can't come
//! back as a link for the next sandbox to follow.
//!
//! At Full access a Task with read-only Folders runs under a profile too,
//! one that allows everything but writing them ([`full_profile`],
//! ADR 0093).
//!
//! Claude Code keeps its login in the keychain, and on Linux the sandbox
//! reads and writes it where it lies, in `~/.claude`. So here a Claude Code
//! Task's sandbox reaches the keychain's services and the login keychain's
//! file, and may read the name macOS gives the copy that replaces the file,
//! without which `security` can't save an item (ADR 0296). The rest of
//! `~/Library/Keychains` stays out of reach. What the keychain's own
//! access rules let the `security` command read, that sandbox can read
//! (ADR 0055). Codex and Pi keep their sign-in in files, so their sandboxes
//! don't open the keychain's file at all (ADR 0296).
//!
//! Muse keeps its login there too and reads it itself, so in a Muse Task's
//! sandbox the same rules hold for the installed `muse` alone, by the path of
//! the running program (ADR 0324). `security`, a copy of it and everything
//! else Muse starts are refused the file. Rules that shut out Apple's own
//! programs instead let a re-signed copy of `security` in.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ensemblr_base::Harness;
use tokio::process::Command;

use crate::network::NetworkPolicy;
use crate::proxy::{Endpoint, Proxy, ProxyError};
use crate::reach::{Reach, Show};
use crate::sandbox::{self, MCP_CONFIG, SETTINGS, SandboxError, Session};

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

/// The `sysctl` macOS's C library reads to name the copy a file is replaced
/// with: `<file>.sb-<id>-<random>`. When it can't, `security` fails to save
/// an item with `Operation not permitted`. Reading it gives that id alone,
/// the same for every program, and changes nothing.
const COPY_NAME: &str = "security.mac.sandbox.sentinel";

/// The end of the copy's name, `.sb-<id>-<random>`, as a regular expression:
/// none for the file itself.
const COPY_SUFFIX: &str = r"(\.sb-[0-9A-Za-z]+-[0-9A-Za-z]+)?";

/// Where `claude` inside the sandbox finds the init: its own path without
/// links, which the profile lets the sandbox read and run. Seatbelt has no
/// mounts, so the path is the same inside as out.
pub(crate) fn init_inside(init: &Path) -> PathBuf {
    std::fs::canonicalize(init).unwrap_or_else(|_| init.to_owned())
}

/// What an earlier sandbox may have left in a session directory. Its
/// temporary directory goes with the sandbox that made it.
pub(crate) const LEFTOVERS: [&str; 2] = [SETTINGS, MCP_CONFIG];

/// What the probe runs.
const PROBE_PROGRAM: &str = "/usr/bin/true";

/// What every process needs that isn't a file or the network: to start
/// programs, to see and signal only its own sandbox's processes, to log,
/// to look up users, to read the hardware's description, and to reach the
/// keychain's services, which hold Claude Code's login. The services and
/// `sysctl`s follow `sandbox-runtime`'s macOS profile, less the ones that
/// reach other apps: Launch Services and distributed notifications. The
/// power management service stays, as in `sandbox-runtime`'s profile.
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

/// macOS's link to `/private/var`. Before Muse takes the `TMPDIR` it is given,
/// it resolves the system's own temporary directory, which is named through
/// this link. When it can't look the link up it falls back to that directory,
/// which no sandbox opens, and its `write_file` and `edit_file` then refuse
/// every write.
const VAR: &str = "/var";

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
) -> Result<sandbox::Entry, SandboxError> {
    let port = match session.proxy {
        Endpoint::Loopback(address) => address.port(),
        // `start_proxy` listens on loopback; a socket would be unreachable.
        Endpoint::Socket(_) => 0,
    };
    // Seatbelt decides by paths without links, as macOS's `/var` is.
    let directory =
        std::fs::canonicalize(session.directory).unwrap_or_else(|_| session.directory.to_owned());
    let temporary = directory.join(TEMPORARY);
    let profile = profile(reach, &directory, port, &init_inside(init))?;
    Ok(sandbox::Entry {
        arguments: vec!["-p".into(), profile.into(), "--".into()],
        directories: vec![TEMPORARY],
        proxy: Some(format!("127.0.0.1:{port}")),
        environment: [
            ("TMPDIR", OsString::from(&temporary)),
            ("CLAUDE_CODE_TMPDIR", OsString::from(&temporary)),
        ]
        .into_iter()
        .chain(codex_roots(reach))
        .collect(),
    })
}

/// What starts a `claude` at Full access for a Task with read-only Folders
/// ([`full_profile`]): no proxy, and nothing for the environment.
pub(crate) fn full_entry(
    reach: &Reach,
    _working_directory: &Path,
) -> Result<sandbox::Entry, SandboxError> {
    Ok(sandbox::Entry {
        arguments: vec!["-p".into(), full_profile(reach)?.into(), "--".into()],
        directories: Vec::new(),
        proxy: None,
        environment: Vec::new(),
    })
}

/// The profile at Full access for a Task with read-only Folders
/// (ADR 0093): everything allowed, as without a sandbox, but writing under
/// each of [`Reach::read_only`], less what [`Reach`] keeps writable inside
/// one: the harness's state, the Scratch, the Project directory, the Memory
/// and the writable Folders. The rules go in path order, so the deepest
/// that holds a path comes last and decides it. No directory above a
/// read-only Folder can be removed or made again, or renaming a parent
/// would move the Folder out from under its rule, as with protected
/// entries below Full access, and nothing kept writable in one can be moved
/// out of it or removed ([`pin_writable`]).
///
/// What Full access loses in here is little: it keeps the machine's
/// network, processes and services, which is also why this is no boundary
/// against a Task that means to write the Folders: any program outside the
/// sandbox it can ask, through `launchd` or an app, can write them for it.
/// It stops the writes Claude and its tools would make by accident.
///
/// # Errors
///
/// [`SandboxError::Unnamed`] when a read-only Folder, or a directory above
/// one, can't be named in the profile.
pub(crate) fn full_profile(reach: &Reach) -> Result<String, SandboxError> {
    let mut profile = String::from("(version 1)\n(allow default)\n");
    let folders = reach.read_only();
    let inside = |path: &Path| folders.iter().any(|folder| path.starts_with(folder));
    for (path, show) in reach.shown().iter().filter(|(path, _)| inside(path)) {
        if show == Show::Write {
            allow(&mut profile, "file-write*", "subpath", path);
        } else {
            deny(&mut profile, "file-write*", "subpath", path)?;
        }
    }
    for directory in &ancestors(folders) {
        keep_in_place(&mut profile, directory)?;
    }
    if let Some((around, own)) = reach.set_apart() {
        hide_others(&mut profile, around, own)?;
    }
    pin_writable(&mut profile, reach)?;
    Ok(profile)
}

/// Takes the folder `around` out of reach but for the Task's `own` in it, at
/// Full access, and keeps both where they are: moved aside, `around` would
/// escape its rule.
///
/// # Errors
///
/// [`SandboxError::Unnamed`] when `around` can't be named in `profile`.
fn hide_others(profile: &mut String, around: &Path, own: &Path) -> Result<(), SandboxError> {
    deny(profile, "file-read* file-write*", "subpath", around)?;
    allow(profile, "file-read-metadata", "literal", around);
    allow(profile, "file-read* file-write*", "subpath", own);
    for directory in &ancestors(&[own.to_owned()]) {
        keep_in_place(profile, directory)?;
    }
    Ok(())
}

/// Keeps every directory the sandbox of `reach` writes where it is: removed
/// or renamed, it could be made again as a link, which the next sandbox
/// would follow to whatever it names. What it makes and removes itself, its
/// [`Reach::rooms`], is left out, and so are files, but for one an MCP
/// server's exception names, which the next sandbox would follow too.
///
/// # Errors
///
/// [`SandboxError::Unnamed`] when one can't be named in `profile`.
fn keep_writable(profile: &mut String, reach: &Reach) -> Result<(), SandboxError> {
    for (path, show) in reach.shown().iter() {
        let pinned = path.is_dir() || reach.exceptions().iter().any(|named| named == path);
        if show == Show::Write && pinned && !reach.rooms().iter().any(|room| room == path) {
            keep_in_place(profile, path)?;
        }
    }
    Ok(())
}

/// Keeps in place what stays writable right inside a read-only Folder, or
/// inside something in one that isn't writable: a writable Folder, the
/// Scratch, the harness's state. Its own rule would let it be moved out or
/// removed, which changes the read-only Folder (ADR 0093). What's under it
/// stays writable.
/// Appends the restrictions for `reach` to `profile`, returning a profile error
/// if a path cannot be encoded.
fn pin_writable(profile: &mut String, reach: &Reach) -> Result<(), SandboxError> {
    let folders = reach.read_only();
    let shown = reach.shown();
    for (path, show) in shown.iter() {
        let inside = folders.iter().any(|folder| path.starts_with(folder));
        let in_writable = path
            .parent()
            .is_some_and(|parent| shown.get(parent) == Show::Write);
        if show == Show::Write && inside && !in_writable {
            keep_in_place(profile, path)?;
        }
    }
    Ok(())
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
/// (ADR 0056), can be read and so run, wherever it is, and not written: no
/// sandbox can swap the program another Task's sandbox runs.
///
/// The protected paths are denied after the writable directories they're in,
/// so those stay whole. A path can be looked up through every directory
/// above what's shown, though those directories can't be listed. None of the
/// directories above what a rule decides can be moved aside or replaced, so
/// every path keeps the rule that holds it, and nor can what is writable
/// inside a read-only Folder.
///
/// # Errors
///
/// [`SandboxError::Unnamed`] when a path the profile denies can't be named
/// in it. One it would allow is left out.
pub(crate) fn profile(
    reach: &Reach,
    session: &Path,
    proxy_port: u16,
    init: &Path,
) -> Result<String, SandboxError> {
    let mut profile = String::from("(version 1)\n(deny default)\n");
    profile.push_str(BASE);
    network(&mut profile, reach, proxy_port);
    let mut decided: Vec<PathBuf> = Vec::new();
    let mut reached: Vec<PathBuf> = Vec::new();
    for (path, show) in reach.shown().iter() {
        file_rule(&mut profile, path, show)?;
        decided.push(path.to_owned());
        if !matches!(show, Show::Omit | Show::Empty) {
            reached.push(path.to_owned());
        }
    }
    let settings = session.join(SETTINGS);
    let servers = session.join(MCP_CONFIG);
    let temporary = session.join(TEMPORARY);
    allow(&mut profile, "file-read*", "literal", &settings);
    allow(&mut profile, "file-read*", "literal", &servers);
    allow(
        &mut profile,
        "file-read* file-write*",
        "subpath",
        &temporary,
    );
    allow(&mut profile, "file-read*", "literal", init);
    deny(&mut profile, "file-write*", "literal", init)?;
    reached.extend([settings, servers, temporary, init.to_owned()]);
    match reach.harness() {
        Harness::ClaudeCode => {
            profile.push_str(&keychain(reach.home()));
            reached.push(login_keychain(reach.home()));
        }
        Harness::Muse => reached.extend(muse_rules(&mut profile, reach)?),
        Harness::Codex | Harness::Pi => {}
    }
    decided.extend(reached.iter().cloned());
    for path in reach.protected() {
        deny(&mut profile, "file-write*", "subpath", path)?;
        decided.push(path.clone());
    }
    for directory in &ancestors(&reached) {
        allow(&mut profile, "file-read-metadata", "literal", directory);
    }
    for directory in reach.listed() {
        allow(&mut profile, "file-read*", "literal", directory);
    }
    for directory in &ancestors(&decided) {
        keep_in_place(&mut profile, directory)?;
    }
    pin_writable(&mut profile, reach)?;
    keep_writable(&mut profile, reach)?;
    Ok(profile)
}

/// Writes to `profile` what only a Muse Task's gets: the login keychain for
/// the installed `muse` alone, whose file no Task can write, and the lookup of
/// [`VAR`]. Without that program the keychain stays closed, and a warning says
/// so. Returns the paths it opened, for `profile` to make reachable.
///
/// # Errors
///
/// [`SandboxError::Unnamed`] when the program can't be named in the profile.
fn muse_rules(profile: &mut String, reach: &Reach) -> Result<Vec<PathBuf>, SandboxError> {
    let opened = if let Some(muse) = reach.keychain_program() {
        only_for(profile, muse, &keychain(reach.home()))?;
        deny(profile, "file-write*", "literal", muse)?;
        vec![login_keychain(reach.home()), muse.to_owned()]
    } else {
        tracing::warn!(
            "the installed muse couldn't be found, so its sandbox keeps the keychain closed and Muse won't find its login"
        );
        Vec::new()
    };
    allow(profile, "file-read-metadata", "literal", Path::new(VAR));
    Ok(opened)
}

/// The login keychain's file under `home`.
fn login_keychain(home: &Path) -> PathBuf {
    home.join(KEYCHAINS).join(LOGIN_KEYCHAIN)
}

/// Writes `rules` to `profile` so that they hold only for a process that runs
/// the file at `program`, a path without links. What it starts doesn't
/// inherit them, and a script never matches: its process runs an interpreter.
///
/// # Errors
///
/// [`SandboxError::Unnamed`] when `program` can't be named in the profile.
fn only_for(profile: &mut String, program: &Path, rules: &str) -> Result<(), SandboxError> {
    let path = program.to_str().ok_or_else(|| SandboxError::Unnamed {
        path: program.to_owned(),
    })?;
    let _ = writeln!(
        profile,
        "(with-filter (process-path {})\n{rules})",
        quote(path)
    );
    Ok(())
}

/// Returns the rules that let a program read and save items in the login
/// keychain under `home`: for its file, the copies written beside it, how
/// those are named ([`COPY_NAME`]), and the lock files there. A Claude Code
/// Task's whole sandbox gets them, since Claude Code runs `security`, and in
/// a Muse Task's only `muse` ([`only_for`]): the other two Harnesses keep no
/// sign-in there (ADR 0296, ADR 0324).
fn keychain(home: &Path) -> String {
    let mut rules = String::new();
    let keychains = home.join(KEYCHAINS);
    allow(&mut rules, "file-read*", "literal", &keychains);
    if let Some(text) = keychains.to_str().filter(|text| !text.contains('"')) {
        let directory = regex_escape(text);
        let name = regex_escape(LOGIN_KEYCHAIN);
        let _ = writeln!(
            rules,
            "(allow sysctl-read (sysctl-name \"{COPY_NAME}\"))\n\
             (allow file-read* (regex #\"^{directory}/\\.fl[0-9A-F]+$\"))\n\
             (allow file-read* file-write* (regex #\"^{directory}/{name}{COPY_SUFFIX}$\"))"
        );
    } else {
        tracing::warn!(
            directory = %keychains.display(),
            "this keychain's directory can't go in a Seatbelt profile; the Harness won't find its login"
        );
    }
    rules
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
/// and listen on `127.0.0.1` but not on a forwarded port. Where the
/// level's network is open, Go's and Swift's TLS, and Codex's, can ask the
/// system's trust service about certificates; an allowlist keeps it out,
/// since it fetches what a certificate points at.
fn network(profile: &mut String, reach: &Reach, proxy_port: u16) {
    let ports = std::iter::once(proxy_port).chain(reach.ports().iter().copied());
    for port in ports {
        let _ = writeln!(
            profile,
            "(allow network-outbound (remote ip \"localhost:{port}\"))"
        );
    }
    profile.push_str("(allow network-bind (local ip \"localhost:*\"))\n");
    // Every sandbox shares the machine's loopback: one that listened on a
    // forwarded port would answer as that app to every other Task.
    for port in reach.ports() {
        let _ = writeln!(
            profile,
            "(deny network-bind (local ip \"localhost:{port}\"))"
        );
    }
    profile.push_str("(allow network-inbound (local ip \"localhost:*\"))\n");
    if trust_service(reach) {
        profile.push_str("(allow mach-lookup (global-name \"com.apple.trustd.agent\"))\n");
    }
}

/// The rule for `path` and everything under it shown as `show`. Seatbelt
/// can't show a directory empty or under a layer, so an empty one is out of
/// reach and a cache read-only.
fn file_rule(profile: &mut String, path: &Path, show: Show) -> Result<(), SandboxError> {
    match show {
        Show::Write => {
            allow(profile, "file-read* file-write*", "subpath", path);
            Ok(())
        }
        Show::Read | Show::Cache => {
            allow(profile, "file-read*", "subpath", path);
            deny(profile, "file-write*", "subpath", path)
        }
        Show::Omit | Show::Empty => deny(profile, "file-read* file-write*", "subpath", path),
    }
}

/// Writes `(allow <operations> (<filter> "<path>"))`. A path that isn't
/// Unicode can't be written into a profile; APFS and HFS+ names always
/// are, and what isn't allowed stays out of reach, so it's left out.
fn allow(profile: &mut String, operations: &str, filter: &str, path: &Path) {
    if rule(profile, "allow", operations, filter, path).is_none() {
        tracing::warn!(path = %path.display(), "a path that isn't Unicode can't go in a Seatbelt profile");
    }
}

/// Keeps `path` from being removed or created again, so it can't be moved
/// aside or replaced.
///
/// # Errors
///
/// [`SandboxError::Unnamed`] when `path` can't be named in the profile.
fn keep_in_place(profile: &mut String, path: &Path) -> Result<(), SandboxError> {
    deny(
        profile,
        "file-write-unlink file-write-create",
        "literal",
        path,
    )
}

/// Writes `(deny <operations> (<filter> "<path>"))`. A path that isn't
/// Unicode can't be written into a profile, and leaving it out would let
/// the sandbox reach it, so it fails instead (ADR 0093).
fn deny(
    profile: &mut String,
    operations: &str,
    filter: &str,
    path: &Path,
) -> Result<(), SandboxError> {
    rule(profile, "deny", operations, filter, path).ok_or_else(|| SandboxError::Unnamed {
        path: path.to_owned(),
    })
}

/// Writes `(<action> <operations> (<filter> "<path>"))`, or `None` when
/// `path` isn't Unicode.
fn rule(
    profile: &mut String,
    action: &str,
    operations: &str,
    filter: &str,
    path: &Path,
) -> Option<()> {
    let text = path.to_str()?;
    let _ = writeln!(
        profile,
        "({action} {operations} ({filter} {}))",
        quote(text)
    );
    Some(())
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
        allow(&mut profile, "file-read*", "subpath", Path::new(path));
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
    sandbox::probed(&mut command).await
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
mod tests;
