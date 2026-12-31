//! bubblewrap: the sandbox on Linux.
//!
//! `bwrap` puts the whole `claude` process, and everything it starts, in
//! namespaces of its own: a mount namespace built from the level's
//! [`Reach`], an empty network namespace that reaches out only through the
//! daemon's proxy, and its own process, IPC and host-name namespaces. It
//! needs unprivileged user namespaces (ADR 0016).
//!
//! At Full access a Task with read-only Folders runs in `bwrap` too, with
//! the whole file system bound as it is and only those Folders read-only,
//! less what the Task has to write inside them ([`full_arguments`],
//! ADR 0093).

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::iter;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ensemblr_base::Harness;
use tokio::process::Command;

use crate::proxy::{Proxy, ProxyError};
use crate::reach::{Reach, Show};
use crate::sandbox::{self, MCP_CONFIG, PROXY_PORT, PROXY_SOCKET, SETTINGS, SandboxError, Session};
use crate::tree::{Entry, Node, Rules};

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
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as Seatbelt's, whose profile can fail"
)]
pub(crate) fn entry(
    reach: &Reach,
    overlays: bool,
    init: &Path,
    session: &Session<'_>,
    working_directory: &Path,
) -> Result<sandbox::Entry, SandboxError> {
    Ok(sandbox::Entry {
        arguments: arguments(reach, overlays, init, session.directory, working_directory),
        directories: Vec::new(),
        proxy: Some(format!("127.0.0.1:{PROXY_PORT}")),
        environment: Vec::new(),
    })
}

/// What starts a `claude` at Full access for a Task with read-only Folders
/// ([`full_arguments`]): no proxy, and nothing for the environment.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as Seatbelt's, whose profile can fail"
)]
pub(crate) fn full_entry(
    reach: &Reach,
    working_directory: &Path,
) -> Result<sandbox::Entry, SandboxError> {
    Ok(sandbox::Entry {
        arguments: full_arguments(reach, working_directory),
        directories: Vec::new(),
        proxy: None,
        environment: Vec::new(),
    })
}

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
    /// A directory the sandbox made, inside a read-only Folder, made
    /// read-only once what goes in it is in. Only it: what's mounted in it
    /// keeps its own.
    Seal(PathBuf),
}

/// What the sandbox mounts for `reach`, in order: a directory before what
/// goes in it. Without `overlays`, a cache is an empty directory instead.
///
/// The walk shows each path [`Reach::layered`] names, such as a read-only
/// Folder or a program's packages in one, as what's around it, with nothing
/// under it. Each is then built on its own and mounted over ([`layers`]), and
/// the protected entries go read-only over the rest, over the writable binds
/// they sit in, so those stay whole. [`Reach::sealed`] goes
/// read-only last, so a new file where the work goes either lasts or fails
/// (ADR 0018, ADR 0093, ADR 0301).
pub(crate) fn mounts(reach: &Reach, overlays: bool) -> Vec<Mount> {
    let mut mounts = Vec::new();
    folded(reach.shown(), Path::new("/"), &reach.layered())
        .walk(|node| mounts.extend(step(node, overlays).map(|(mount, _)| mount)));
    let (layered, seals) = layered(reach, &mounts, overlays);
    mounts.extend(layered);
    mounts.extend(reach.protected().iter().map(|path| Mount::Bind {
        path: path.clone(),
        writable: false,
    }));
    mounts.extend(muse_home(reach, &mounts));
    mounts.extend(seals);
    mounts.extend(reach.sealed().iter().cloned().map(Mount::Seal));
    mounts
}

/// An empty home directory for a Muse Task when `mounts` shows nothing of the
/// user's, such as when all in it is hidden and Muse's configuration is
/// elsewhere.
///
/// The home wouldn't exist in the sandbox then, and Muse 1.5.5 doesn't offer
/// its model `write_file` and `edit_file` when `HOME` names no directory. It
/// is the sandbox's own, as a home of which only a part is shown is.
fn muse_home(reach: &Reach, mounts: &[Mount]) -> Option<Mount> {
    let home = reach.home();
    let there = mounts.iter().any(|mount| match mount {
        Mount::Bind { path, .. } | Mount::Overlay(path) => {
            path.starts_with(home) || home.starts_with(path)
        }
        Mount::Empty(path) | Mount::Link { path, .. } | Mount::Seal(path) => path.starts_with(home),
    });
    (reach.harness() == Harness::Muse && !there).then(|| Mount::Empty(home.to_owned()))
}

/// What the sandbox mounts over the whole file system at Full access: each
/// read-only Folder's layer, with what it needs kept writable inside it,
/// an empty one over the other Muse Tasks' data folders, then the seals.
fn full_mounts(reach: &Reach) -> Vec<Mount> {
    let (mut mounts, seals) = layered(reach, &[], false);
    if let Some((around, own)) = reach.set_apart() {
        mounts.push(Mount::Empty(around.to_owned()));
        mounts.push(Mount::Bind {
            path: own.to_owned(),
            writable: true,
        });
    }
    mounts.extend(seals);
    mounts
}

/// The read-only Folders' layers, in path order, and the pins that keep
/// each Folder and each protected entry at its path, after `around`, what
/// the sandbox mounted first. A pin above a Folder comes before the
/// Folder's layer, which would cover it, and one inside a layer after it.
/// Then the seals, which go after everything else is mounted in the
/// directories they seal.
///
/// A pin is bound as writable as `reach` shows its path, so one inside a
/// read-only Folder's layer, such as a writable Folder or its parents under
/// an Ensemblr root the Task can't write, stays read-only (ADR 0093). The
/// sort by path is stable, so a pin goes before a layer at the same path.
fn layered(reach: &Reach, around: &[Mount], overlays: bool) -> (Vec<Mount>, Vec<Mount>) {
    let layers = layers(reach, overlays);
    let made: Vec<Mount> = around
        .iter()
        .chain(layers.iter().flat_map(|layer| &layer.mounts))
        .cloned()
        .collect();
    let bound: Vec<PathBuf> = reach
        .layered()
        .into_iter()
        .chain(reach.protected().iter().cloned())
        .collect();
    let seals = layers
        .iter()
        .flat_map(|layer| layer.made.iter().cloned().map(Mount::Seal))
        .collect();
    let pins = pins(&made, &bound).into_iter().map(|path| Layer {
        mounts: vec![Mount::Bind {
            writable: reach.shown().get(&path) == Show::Write,
            path: path.clone(),
        }],
        folder: path,
        made: Vec::new(),
    });
    let mut steps: Vec<Layer> = pins.chain(layers).collect();
    steps.sort_by(|one, other| one.folder.cmp(&other.folder));
    let mounts = steps.into_iter().flat_map(|step| step.mounts).collect();
    (mounts, seals)
}

/// What the sandbox mounts for one path of [`Reach::layered`], after what's
/// around it, or for one pin.
struct Layer {
    /// The path.
    folder: PathBuf,
    /// What goes in it, in order.
    mounts: Vec<Mount>,
    /// The directories the sandbox makes in it to hold what's under them
    /// that it seals.
    made: Vec<PathBuf>,
}

/// Each path of [`Reach::layered`] built on its own, in path order, from its
/// part of the walk, where each one inside it is as around it. One decided
/// alike throughout is bound whole. One with something under it shown
/// otherwise, such as a writable Folder or the harness's state, is built
/// entry by entry; each directory made for that which isn't writable
/// itself is sealed read-only once everything is in it, so a write there
/// fails rather than vanish with the sandbox.
///
/// One that's left out whole gets an empty sealed directory: the walk around
/// it bound it open with the rest, and with nothing mounted over it here it
/// would stay so.
fn layers(reach: &Reach, overlays: bool) -> Vec<Layer> {
    let layered = reach.layered();
    layered
        .iter()
        .map(|folder| {
            let mut layer = Layer {
                folder: folder.clone(),
                mounts: Vec::new(),
                made: Vec::new(),
            };
            let rules = folded(reach.shown(), folder, &layered);
            rules.walk_from(folder, |node| {
                if let Some((mount, mixed)) = step(node, overlays) {
                    if let (true, Mount::Empty(path)) = (mixed, &mount)
                        && matches!(rules.get(path), Show::Read | Show::Omit)
                    {
                        layer.made.push(path.clone());
                    }
                    layer.mounts.push(mount);
                }
            });
            if layer.mounts.is_empty() && rules.get(folder) == Show::Omit {
                layer.mounts.push(Mount::Empty(folder.clone()));
                layer.made.push(folder.clone());
            }
            layer
        })
        .collect()
}

/// `shown` with each of `folders` under `root`, but `root` itself, shown as
/// the writable directory it was and nothing under it, so a walk leaves it
/// whole to be built on its own.
///
/// One whose directory is read-only, such as a writable Folder inside an
/// Ensemblr root the Task can't write, is shown read-only like it instead:
/// the walk then binds the directory around it read-only whole, and never
/// binds the Folder writable under its own read-only layer (ADR 0093).
fn folded(shown: &Rules<Show>, root: &Path, folders: &[PathBuf]) -> Rules<Show> {
    let mut rules = shown.clone();
    for folder in folders
        .iter()
        .filter(|folder| *folder != root && folder.starts_with(root))
    {
        let around = folder.parent().map(|parent| rules.get(parent));
        rules.clear_under(folder);
        let show = if around == Some(Show::Read) {
            Show::Read
        } else {
            Show::Write
        };
        rules.set(folder.clone(), show);
    }
    rules
}

/// What the sandbox mounts for one step of the walk, and whether it's a
/// directory made to hold what's under it.
fn step(node: Node<Show>, overlays: bool) -> Option<(Mount, bool)> {
    match node {
        // `bwrap` starts from an empty root of its own.
        Node::Mixed { path } if path != Path::new("/") => Some((Mount::Empty(path), true)),
        Node::Uniform {
            path,
            value,
            kind: Some(kind),
        } => mount(path, value, kind, overlays).map(|mount| (mount, false)),
        Node::Mixed { .. } | Node::Uniform { kind: None, .. } => None,
    }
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

/// The directories to bind over themselves before the read-only
/// Folders and the protected entries go read-only over them: every
/// directory from the nearest one the sandbox made down to each entry's
/// parent. A mount point can't be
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
    for mount in &mounts(reach, overlays) {
        push_mount(&mut arguments, mount);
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
/// nothing. Only each of [`Reach::read_only`] is mounted read-only over
/// it, less what stays writable inside it ([`full_mounts`]); `bwrap` makes
/// the mounts under a read-only bind read-only too. Every directory above
/// one is bound over itself first, so none can be moved and leave a
/// writable directory at the Folder's path. The session directory is where
/// it is.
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
    for mount in &full_mounts(reach) {
        push_mount(&mut arguments, mount);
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

fn push_mount(arguments: &mut Vec<OsString>, mount: &Mount) {
    match mount {
        Mount::Empty(path) => push_path(arguments, "--tmpfs", &[path]),
        Mount::Bind { path, writable } => {
            let flag = if *writable { "--bind" } else { "--ro-bind" };
            push_path(arguments, flag, &[path, path]);
        }
        Mount::Overlay(path) => {
            push_path(arguments, "--overlay-src", &[path]);
            push_path(arguments, "--tmp-overlay", &[path]);
        }
        Mount::Link { path, target } => push_path(arguments, "--symlink", &[target, path]),
        Mount::Seal(path) => push_path(arguments, "--remount-ro", &[path]),
    }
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

/// Runs `init --check` in a minimal sandbox `program` starts, with the
/// `extra` arguments before it, without the AppImage runtime's variables.
/// The error is what went wrong, in `bwrap`'s words.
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
    ensemblr_base::appimage::scrub(command.as_std_mut());
    sandbox::probed(&mut command).await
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
mod tests;
