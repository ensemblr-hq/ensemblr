//! bubblewrap: the sandbox on Linux.
//!
//! `bwrap` puts the whole `claude` process, and everything it starts, in
//! namespaces of its own: a mount namespace built from the level's
//! [`Reach`], an empty network namespace that reaches out only through the
//! daemon's proxy, and its own process, IPC and host-name namespaces. It
//! needs unprivileged user namespaces (ADR 0016).

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tokio::time::timeout;

use crate::reach::{Reach, Show};
use crate::sandbox::{INIT, PROXY_PORT, PROXY_SOCKET, SESSION};
use crate::tree::{Entry, Node};

/// The program's name.
pub(crate) const PROGRAM: &str = "bwrap";

/// Why no sandbox was tried at all.
pub(crate) const MISSING: &str = "bubblewrap (the `bwrap` command) isn't installed";

/// How long a probe gets.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Namespaces every sandbox gets. `--unshare-user` fails rather than falls
/// back, so a sandbox never runs with fewer than these.
const NAMESPACES: [&str; 7] = [
    "--unshare-user",
    "--unshare-ipc",
    "--unshare-pid",
    "--unshare-net",
    "--unshare-uts",
    "--unshare-cgroup-try",
    "--die-with-parent",
];

/// Variables that point at things outside the sandbox it can't reach: the
/// session bus, the display, the SSH and GPG agents and the runtime
/// directory they live in.
const UNSET: [&str; 6] = [
    "DBUS_SESSION_BUS_ADDRESS",
    "DISPLAY",
    "GPG_AGENT_INFO",
    "SSH_AUTH_SOCK",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
];

/// One step in building the sandbox's file system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mount {
    /// An empty directory of the sandbox's own.
    Empty(PathBuf),
    /// A path from outside, read-only or writable.
    Bind { path: PathBuf, writable: bool },
    /// A link, made again.
    Link { path: PathBuf, target: PathBuf },
}

/// What the sandbox mounts for `reach`, in order: a directory before what
/// goes in it.
pub(crate) fn mounts(reach: &Reach) -> Vec<Mount> {
    let mut mounts = Vec::new();
    reach.shown().walk(|node| match node {
        // `bwrap` starts from an empty root of its own.
        Node::Mixed { path } if path != Path::new("/") => mounts.push(Mount::Empty(path)),
        Node::Uniform {
            path,
            value,
            kind: Some(kind),
        } => mounts.extend(mount(path, value, kind)),
        Node::Mixed { .. } | Node::Uniform { kind: None, .. } => {}
    });
    mounts
}

fn mount(path: PathBuf, show: Show, kind: Entry) -> Option<Mount> {
    match (show, kind) {
        (Show::Omit, _) | (Show::Empty, Entry::Other) => None,
        (_, Entry::Link(target)) => Some(Mount::Link { path, target }),
        (Show::Empty, Entry::Directory) => Some(Mount::Empty(path)),
        (Show::Read | Show::Write, _) => Some(Mount::Bind {
            path,
            writable: show == Show::Write,
        }),
    }
}

/// `bwrap`'s arguments for a sandbox that reaches `reach`, gets the
/// daemon's session directory `session` and runs in `working_directory`.
/// `claude` and its arguments go after them.
pub(crate) fn arguments(
    reach: &Reach,
    init: &Path,
    session: &Path,
    working_directory: &Path,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = NAMESPACES.iter().map(OsString::from).collect();
    // Its own session, so nothing in it can push input into a terminal.
    arguments.push("--new-session".into());
    push(&mut arguments, &["--proc", "/proc", "--dev", "/dev"]);
    for mount in mounts(reach) {
        match mount {
            Mount::Empty(path) => push_path(&mut arguments, "--tmpfs", &[&path]),
            Mount::Bind { path, writable } => {
                let flag = if writable { "--bind" } else { "--ro-bind" };
                push_path(&mut arguments, flag, &[&path, &path]);
            }
            Mount::Link { path, target } => {
                push_path(&mut arguments, "--symlink", &[&target, &path]);
            }
        }
    }
    // Over the writable binds they sit in, so those stay whole.
    for path in reach.protected() {
        push_path(&mut arguments, "--ro-bind", &[path, path]);
    }
    push_path(&mut arguments, "--ro-bind", &[init, Path::new(INIT)]);
    // Read-only, so nothing inside can touch the settings. Connecting to a
    // socket doesn't write to its file system.
    push_path(&mut arguments, "--ro-bind", &[session, Path::new(SESSION)]);
    for name in UNSET {
        push(&mut arguments, &["--unsetenv", name]);
    }
    push_path(&mut arguments, "--chdir", &[working_directory]);
    arguments.push("--".into());
    arguments.push(INIT.into());
    arguments.push(Path::new(SESSION).join(PROXY_SOCKET).into());
    arguments.push(PROXY_PORT.to_string().into());
    arguments
}

fn push(arguments: &mut Vec<OsString>, words: &[&str]) {
    arguments.extend(words.iter().map(OsString::from));
}

fn push_path(arguments: &mut Vec<OsString>, flag: &str, paths: &[&Path]) {
    arguments.push(flag.into());
    arguments.extend(paths.iter().map(|path| path.as_os_str().to_owned()));
}

/// Starts a minimal sandbox with `program` and runs `init --check` in it.
/// The error is what went wrong, in `bwrap`'s words.
pub(crate) async fn try_sandbox(program: &Path, init: &Path) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(NAMESPACES)
        .args([
            "--ro-bind",
            "/",
            "/",
            "--proc",
            "/proc",
            "--dev",
            "/dev",
            "--",
        ])
        .arg(init)
        .arg("--check")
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

/// What the user can change so a sandbox works, judged from the kernel's
/// settings. `found` says whether any `bwrap` was there to try.
pub(crate) fn fix(found: bool) -> String {
    let setting = |name: &str| {
        fs::read_to_string(Path::new("/proc/sys").join(name))
            .ok()
            .map(|value| value.trim().to_owned())
    };
    if !found {
        "Install bubblewrap from your distribution, then restart the Concierge daemon.".to_owned()
    } else if setting("kernel/apparmor_restrict_unprivileged_userns").as_deref() == Some("1") {
        "This system restricts unprivileged user namespaces through AppArmor, as Ubuntu does. Give \
         bubblewrap an AppArmor profile that allows them, or turn the restriction off with `sudo \
         sysctl -w kernel.apparmor_restrict_unprivileged_userns=0` (add it to /etc/sysctl.d to \
         keep it), then restart the Concierge daemon."
            .to_owned()
    } else if setting("kernel/unprivileged_userns_clone").as_deref() == Some("0") {
        "Turn on unprivileged user namespaces with `sudo sysctl -w \
         kernel.unprivileged_userns_clone=1`, then restart the Concierge daemon."
            .to_owned()
    } else if setting("user/max_user_namespaces").as_deref() == Some("0") {
        "Allow user namespaces with `sudo sysctl -w user.max_user_namespaces=28633`, then restart \
         the Concierge daemon."
            .to_owned()
    } else {
        "Check that `bwrap --unshare-user --ro-bind / / true` works for your user, then restart \
         the Concierge daemon."
            .to_owned()
    }
}
