//! bubblewrap: the sandbox on Linux.
//!
//! `bwrap` puts the whole `claude` process, and everything it starts, in
//! namespaces of its own: a mount namespace built from the level's
//! [`Reach`], an empty network namespace that reaches out only through the
//! daemon's proxy, and its own process, IPC and host-name namespaces. It
//! needs unprivileged user namespaces (ADR 0016).
//!
//! At Full access a Task with read-only Folders runs in `bwrap` too, with
//! the whole file system bound as it is and only those Folders read-only
//! ([`full_arguments`], ADR 0093).

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::iter;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;
use tokio::time::timeout;

use crate::proxy::{Proxy, ProxyError};
use crate::reach::{Reach, Show};
use crate::sandbox::{self, MCP_CONFIG, PROXY_PORT, PROXY_SOCKET, SETTINGS, Session};
use crate::tree::{Entry, Node};

/// The program's name.
pub(crate) const PROGRAM: &str = "bwrap";

/// Why no sandbox was tried at all.
pub(crate) const MISSING: &str = "bubblewrap (the `bwrap` command) isn't installed";

/// Where a sandbox finds what the daemon prepared for it: the proxy's
/// socket and the Claude Code settings.
const SESSION: &str = "/run/concierge/session";

/// Where a sandbox finds the init program.
const INIT: &str = "/run/concierge/init";

/// Where `claude` inside the sandbox finds the init: always [`INIT`], which
/// the sandbox binds it to.
pub(crate) fn init_inside(_init: &Path) -> PathBuf {
    PathBuf::from(INIT)
}

/// What an earlier sandbox may have left in a session directory.
pub(crate) const LEFTOVERS: [&str; 3] = [PROXY_SOCKET, SETTINGS, MCP_CONFIG];

/// Where bubblewrap may be: each directory of the `PATH`s given, in order,
/// then `/usr/bin`, whose copy a distribution's security policy may allow
/// when others are refused.
pub(crate) fn candidates(paths: &[&OsStr]) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let found = paths
        .iter()
        .flat_map(std::env::split_paths)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(PROGRAM))
        .chain([Path::new("/usr/bin").join(PROGRAM)]);
    for candidate in found {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

/// Starts the proxy on a socket in the session directory, which the init
/// bridges the sandbox's port to.
pub(crate) async fn start_proxy(
    reach: &Reach,
    session: &Path,
    refusal: String,
) -> Result<Proxy, ProxyError> {
    Proxy::start(
        session.join(PROXY_SOCKET),
        reach.network().clone(),
        reach.ports(),
        reach.connector_hosts(),
        refusal,
    )
    .await
}

/// The file `name` in the session directory as the sandbox shows it: the
/// whole directory is bound read-only at [`SESSION`].
pub(crate) fn inside(_session: &Path, name: &str) -> PathBuf {
    Path::new(SESSION).join(name)
}

/// What starts a `claude` in bubblewrap: its arguments, and the proxy on
/// the sandbox's own `127.0.0.1:3128`.
pub(crate) fn entry(
    reach: &Reach,
    overlays: bool,
    init: &Path,
    session: &Session<'_>,
    working_directory: &Path,
) -> sandbox::Entry {
    sandbox::Entry {
        arguments: arguments(reach, overlays, init, session.directory, working_directory),
        directories: Vec::new(),
        proxy: Some(format!("127.0.0.1:{PROXY_PORT}")),
        environment: Vec::new(),
    }
}

/// What starts a `claude` at Full access for a Task with read-only Folders
/// ([`full_arguments`]): no proxy, and nothing for the environment.
pub(crate) fn full_entry(reach: &Reach, working_directory: &Path) -> sandbox::Entry {
    sandbox::Entry {
        arguments: full_arguments(reach, working_directory),
        directories: Vec::new(),
        proxy: None,
        environment: Vec::new(),
    }
}

/// How long a probe gets.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Namespaces every sandbox gets. `--unshare-user` fails rather than falls
/// back, so a sandbox never runs with fewer than these. `--as-pid-1` makes
/// the init the sandbox's pid 1, in place of `bwrap`'s own: that one isn't
/// filtered or protected, and a program that could trace it could open Unix
/// sockets through it (ADR 0017).
const NAMESPACES: [&str; 8] = [
    "--unshare-user",
    "--unshare-ipc",
    "--unshare-pid",
    "--as-pid-1",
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
    /// A directory from outside under a layer of the sandbox's own that
    /// takes its writes.
    Overlay(PathBuf),
    /// A link, made again.
    Link { path: PathBuf, target: PathBuf },
}

/// What the sandbox mounts for `reach`, in order: a directory before what
/// goes in it. Without `overlays`, a cache is an empty directory instead.
///
/// The read-only Folders [`Reach::read_only`] names are walked as the
/// writable directories they were and bound read-only over them later, so
/// the home directory or Folder around one isn't split into a tmpfs that
/// would lose the new files made in it (ADR 0018, ADR 0093).
pub(crate) fn mounts(reach: &Reach, overlays: bool) -> Vec<Mount> {
    let mut shown = reach.shown().clone();
    for folder in reach.read_only() {
        shown.set(folder.clone(), Show::Write);
    }
    let mut mounts = Vec::new();
    shown.walk(|node| match node {
        // `bwrap` starts from an empty root of its own.
        Node::Mixed { path } if path != Path::new("/") => mounts.push(Mount::Empty(path)),
        Node::Uniform {
            path,
            value,
            kind: Some(kind),
        } => mounts.extend(mount(path, value, kind, overlays)),
        Node::Mixed { .. } | Node::Uniform { kind: None, .. } => {}
    });
    mounts
}

fn mount(path: PathBuf, show: Show, kind: Entry, overlays: bool) -> Option<Mount> {
    let show = match show {
        Show::Cache if !overlays => Show::Empty,
        other => other,
    };
    match (show, kind) {
        (Show::Omit, _) | (Show::Empty, Entry::Other) => None,
        (_, Entry::Link(target)) => Some(Mount::Link { path, target }),
        (Show::Empty, Entry::Directory) => Some(Mount::Empty(path)),
        (Show::Cache, Entry::Directory) => Some(Mount::Overlay(path)),
        (Show::Read | Show::Write | Show::Cache, _) => Some(Mount::Bind {
            path,
            writable: show == Show::Write,
        }),
    }
}

/// The directories to bind over themselves, writable, before the read-only
/// Folders and the protected entries go read-only over them: every
/// directory from the nearest one
/// the sandbox made down to each entry's parent. A mount point can't be
/// renamed, so a sandbox can't move a protected entry's directory, or one
/// above it, aside and make another with its own entry in it. In path
/// order, a directory before what's in it.
fn pins(mounts: &[Mount], protected: &[PathBuf]) -> BTreeSet<PathBuf> {
    let made: BTreeSet<&Path> = mounts
        .iter()
        .filter_map(|mount| match mount {
            Mount::Empty(path) => Some(path.as_path()),
            _ => None,
        })
        .collect();
    let mut pins = BTreeSet::new();
    for entry in protected {
        let above = entry
            .ancestors()
            .skip(1)
            .take_while(|directory| directory.parent().is_some() && !made.contains(directory));
        pins.extend(above.map(Path::to_owned));
    }
    pins
}

/// `bwrap`'s arguments for a sandbox that reaches `reach`, gets the
/// daemon's session directory `session` and runs in `working_directory`.
/// `claude` and its arguments go after them. `overlays` says whether
/// `bwrap` can show a cache under a layer of the sandbox's own.
pub(crate) fn arguments(
    reach: &Reach,
    overlays: bool,
    init: &Path,
    session: &Path,
    working_directory: &Path,
) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = NAMESPACES.iter().map(OsString::from).collect();
    // Its own session, so nothing in it can push input into a terminal.
    arguments.push("--new-session".into());
    push(&mut arguments, &["--proc", "/proc", "--dev", "/dev"]);
    let mounts = mounts(reach, overlays);
    for mount in &mounts {
        match mount {
            Mount::Empty(path) => push_path(&mut arguments, "--tmpfs", &[path]),
            Mount::Bind { path, writable } => {
                let flag = if *writable { "--bind" } else { "--ro-bind" };
                push_path(&mut arguments, flag, &[path, path]);
            }
            Mount::Overlay(path) => {
                push_path(&mut arguments, "--overlay-src", &[path]);
                push_path(&mut arguments, "--tmp-overlay", &[path]);
            }
            Mount::Link { path, target } => {
                push_path(&mut arguments, "--symlink", &[target, path]);
            }
        }
    }
    // Read-only Folders, then protected entries, all read-only.
    let bound: Vec<PathBuf> = reach
        .read_only()
        .iter()
        .chain(reach.protected())
        .cloned()
        .collect();
    // A bind moves with its directory, so a read-only Folder needs no pins
    // to stay read-only; they keep it at its path, as Seatbelt does, so no
    // sandbox can move it aside and leave a writable one in its place.
    for path in pins(&mounts, &bound) {
        push_path(&mut arguments, "--bind", &[&path, &path]);
    }
    // Over the writable binds they sit in, so those stay whole.
    for path in &bound {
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
    arguments.push(init_ports(reach.ports()).into());
    arguments
}

/// `bwrap`'s arguments at Full access for a Task with read-only Folders,
/// which runs in `working_directory` (ADR 0093). `claude` and its arguments
/// go after them, with no init: Full access acts as the user, so the
/// sandbox shows the whole file system as it is, writable, devices
/// included, shares the machine's network, processes and IPC, and filters
/// nothing. Only each of [`Reach::read_only`] is bound read-only over it;
/// `bwrap` makes the mounts under a read-only bind read-only too. Every
/// directory above one is bound over itself first, so none can be moved
/// and leave a writable directory at the Folder's path. The session
/// directory is where it is.
///
/// What Full access loses in here: it runs in a user namespace of its
/// own, so setuid programs such as `sudo` don't work, and files of other
/// users show as owned by `nobody`. What it keeps is what makes this no
/// boundary against a Task that means to write the Folders: the session
/// bus, the daemon's socket and every other program outside the sandbox
/// the user's processes reach, any of which can write them for it. It
/// stops the writes Claude and its tools would make by accident.
pub(crate) fn full_arguments(reach: &Reach, working_directory: &Path) -> Vec<OsString> {
    let mut arguments = Vec::new();
    push(&mut arguments, &["--unshare-user", "--dev-bind", "/", "/"]);
    // As below Full access: no directory above a Folder can be moved.
    for path in pins(&[], reach.read_only()) {
        push_path(&mut arguments, "--bind", &[&path, &path]);
    }
    for path in reach.read_only() {
        push_path(&mut arguments, "--ro-bind", &[path, path]);
    }
    arguments.push("--die-with-parent".into());
    push_path(&mut arguments, "--chdir", &[working_directory]);
    arguments.push("--".into());
    arguments
}

/// The init's ports argument: the proxy's port, then each port it forwards,
/// separated by commas.
fn init_ports(forwarded: &[u16]) -> String {
    iter::once(PROXY_PORT)
        .chain(forwarded.iter().copied())
        .map(|port| port.to_string())
        .collect::<Vec<_>>()
        .join(",")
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
    try_with(program, init, &[]).await
}

/// Like [`try_sandbox`], with `init`'s directory under a layer of the
/// sandbox's own, as a cache is shown. Older `bwrap`s and kernels can't.
pub(crate) async fn try_overlay(program: &Path, init: &Path) -> Result<(), String> {
    let directory = init.parent().unwrap_or(init);
    let overlay = [
        OsString::from("--overlay-src"),
        directory.into(),
        "--tmp-overlay".into(),
        directory.into(),
    ];
    try_with(program, init, &overlay).await
}

async fn try_with(program: &Path, init: &Path, extra: &[OsString]) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(NAMESPACES)
        .args(["--ro-bind", "/", "/", "--proc", "/proc", "--dev", "/dev"])
        .args(extra)
        .arg("--")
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
pub(crate) fn fix(found: bool, failure: Option<&str>) -> String {
    let setting = |name: &str| {
        fs::read_to_string(Path::new("/proc/sys").join(name))
            .ok()
            .map(|value| value.trim().to_owned())
    };
    if !found {
        "Install bubblewrap from your distribution, then restart the Concierge daemon.".to_owned()
    } else if failure.is_some_and(|failure| failure.contains("concierge-sandbox-init:")) {
        // bubblewrap started; the init's own check, the seccomp filter that
        // keeps Unix sockets out of reach, is what failed (ADR 0017).
        "Concierge filters every sandboxed program with seccomp, and this kernel refused the \
         filter. Use a kernel built with seccomp filters (CONFIG_SECCOMP_FILTER), then restart \
         the Concierge daemon."
            .to_owned()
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

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::{Path, PathBuf};

    use concierge_core::{AccessLevel, Harness};

    use super::{Mount, arguments, full_arguments, init_ports, mount, mounts, pins};
    use crate::config::Config;
    use crate::places::Places;
    use crate::reach::{Reach, Show};
    use crate::tree::Entry;

    /// A home directory with a writable Folder, `work`, and a read-only
    /// Folder inside it, `work/ref`.
    fn world() -> (tempfile::TempDir, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let home = fs::canonicalize(root.path()).unwrap().join("home");
        for directory in ["work/ref", "scratch"] {
            fs::create_dir_all(home.join(directory)).unwrap();
        }
        (root, home)
    }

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
            scratch: home.join("scratch"),
            project: None,
            folders: vec![home.join("work"), home.join("work/ref")],
            read_only: vec![home.join("work/ref")],
            private: Vec::new(),
            programs: Vec::new(),
            working_directory: home.join("work"),
            session: None,
            earlier: Vec::new(),
        }
    }

    fn words(words: &[&str]) -> Vec<OsString> {
        words.iter().map(OsString::from).collect()
    }

    /// Where `needle`, a run of arguments, starts in `arguments`.
    fn position(arguments: &[OsString], needle: &[OsString]) -> usize {
        arguments
            .windows(needle.len())
            .position(|window| window == needle)
            .unwrap_or_else(|| panic!("no {needle:?} in {arguments:?}"))
    }

    #[test]
    fn full_access_binds_everything_as_it_is_and_only_read_only_folders_read_only() {
        let (_root, home) = world();
        let reach =
            Reach::new(AccessLevel::FullAccess, &places(&home), &Config::default()).unwrap();
        let text = |relative: &str| home.join(relative).display().to_string();
        let ancestors: Vec<String> = home
            .join("work")
            .ancestors()
            .filter(|path| *path != Path::new("/"))
            .map(|path| path.display().to_string())
            .collect();

        let found = full_arguments(&reach, &home.join("work"));

        let mut expected = words(&["--unshare-user", "--dev-bind", "/", "/"]);
        for directory in ancestors.iter().rev() {
            expected.extend(words(&["--bind", directory, directory]));
        }
        expected.extend(words(&["--ro-bind", &text("work/ref"), &text("work/ref")]));
        expected.extend(words(&[
            "--die-with-parent",
            "--chdir",
            &text("work"),
            "--",
        ]));
        assert_eq!(found, expected);
    }

    #[test]
    fn a_read_only_folder_is_bound_over_the_writable_folder_around_it_which_stays_whole() {
        let (_root, home) = world();
        let reach = Reach::new(
            AccessLevel::FolderAccess,
            &places(&home),
            &Config::default(),
        )
        .unwrap();
        let work = home.join("work");
        let folder = home.join("work/ref");

        let mounts = mounts(&reach, false);
        let found = arguments(&reach, false, Path::new("/init"), Path::new("/s"), &work);

        assert!(mounts.contains(&Mount::Bind {
            path: work.clone(),
            writable: true
        }));
        assert!(!mounts.contains(&Mount::Empty(work.clone())), "{mounts:?}");
        let text = |path: &Path| path.display().to_string();
        let writable = position(&found, &words(&["--bind", &text(&work), &text(&work)]));
        let read_only = position(
            &found,
            &words(&["--ro-bind", &text(&folder), &text(&folder)]),
        );
        assert!(writable < read_only, "{found:?}");
    }

    #[test]
    fn the_init_gets_the_proxys_port_then_the_forwarded_ones() {
        assert_eq!(init_ports(&[]), "3128");
        assert_eq!(init_ports(&[2587, 8080]), "3128,2587,8080");
    }

    #[test]
    fn every_directory_below_the_nearest_made_one_is_pinned_in_path_order() {
        let mounts = [
            Mount::Empty("/home/ada".into()),
            Mount::Bind {
                path: "/home/ada/code".into(),
                writable: true,
            },
        ];
        let protected = [
            PathBuf::from("/home/ada/code/app/.git/hooks"),
            PathBuf::from("/home/ada/code/app/.git/config"),
            PathBuf::from("/home/ada/.mcp.json"),
        ];

        let pinned: Vec<PathBuf> = pins(&mounts, &protected).into_iter().collect();

        assert_eq!(
            pinned,
            [
                "/home/ada/code",
                "/home/ada/code/app",
                "/home/ada/code/app/.git"
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn a_cache_is_an_overlay_or_else_empty() {
        let cache = || PathBuf::from("/home/ada/.cache");
        assert_eq!(
            mount(cache(), Show::Cache, Entry::Directory, true),
            Some(Mount::Overlay(cache()))
        );
        assert_eq!(
            mount(cache(), Show::Cache, Entry::Directory, false),
            Some(Mount::Empty(cache()))
        );
        assert_eq!(mount(cache(), Show::Cache, Entry::Other, false), None);
    }
}
