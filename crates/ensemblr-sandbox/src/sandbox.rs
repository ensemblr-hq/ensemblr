//! The OS sandbox a `claude` runs in below Full access, and the proxy it
//! reaches the network through. At Full access a Task with read-only
//! Folders runs in one too, which keeps only those Folders from it and has
//! no proxy (ADR 0093).

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_base::{AccessLevel, Harness};
use serde_json::{Value, json};
use tokio::fs::DirBuilder;
use tokio::process::Command;
use tokio::time::timeout;

use crate::lists::{MUSE_EMPTY_REGISTRY, MUSE_REGISTRY, MUSE_SKILL_HOMES};
use crate::network::HostPattern;
use crate::platform;
use crate::proxy::{Endpoint, Proxy, ProxyError};
use crate::reach::{CLAUDE_TELEMETRY_HOSTS, Reach};
use crate::rules;

/// The port the sandbox's programs reach the proxy on, inside the
/// sandbox's own network namespace, on Linux. On macOS the proxy listens
/// on a port of the machine's own the system picks.
pub const PROXY_PORT: u16 = 3128;

/// The proxy's socket in a session directory, on Linux.
#[cfg_attr(
    not(target_os = "linux"),
    expect(
        dead_code,
        reason = "only bubblewrap reaches the proxy through a socket"
    )
)]
pub(crate) const PROXY_SOCKET: &str = "proxy.sock";

/// The Claude Code settings in a session directory.
pub(crate) const SETTINGS: &str = "settings.json";

/// The MCP servers Concierge gives `claude` in a session directory, for
/// `--mcp-config`. A file rather than the JSON itself, since the JSON holds
/// tokens and every user of the machine can read a process's arguments.
pub(crate) const MCP_CONFIG: &str = "mcp.json";

/// The variables that point every tool, and Node's own `fetch`, at the
/// proxy, given as `http://` and its `host:port`.
const PROXY_VARIABLES: [&str; 6] = [
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
];

/// Variables every sandboxed process gets besides the proxy's: no
/// self-updates of a Claude Code that can't write its own install, and
/// loopback off the proxy. On Linux a server the sandbox starts listens on
/// its own `127.0.0.1`, and the init forwards the ports [`Reach::ports`]
/// names from there to this machine's (ADR 0054); on macOS those ports are
/// the machine's own, the only ones on `127.0.0.1` the sandbox may connect
/// to besides the proxy's (ADR 0055).
const ENVIRONMENT: [(&str, &str); 4] = [
    ("NO_PROXY", "localhost,127.0.0.1,::1"),
    ("no_proxy", "localhost,127.0.0.1,::1"),
    ("NODE_USE_ENV_PROXY", "1"),
    ("DISABLE_AUTOUPDATER", "1"),
];

/// Tells Muse not to look for the user's Claude Code and Codex rules. The
/// sandbox hides both folders below Full access, and Muse refuses to start a
/// session when it may not look there. Muse doesn't document the variable.
const MUSE_OWN_RULES_ONLY: (&str, &str) = ("MUSE_EXPERIMENTAL_FOREIGN_PERSONAL_CONTEXT_KILL", "on");

/// What a sandbox is prepared in: the daemon's private directory for it,
/// and where its proxy listens.
pub(crate) struct Session<'a> {
    /// The directory, which only the daemon writes.
    pub(crate) directory: &'a Path,
    /// Where the proxy listens, as the daemon reaches it.
    #[cfg_attr(
        not(target_os = "macos"),
        expect(dead_code, reason = "bubblewrap's proxy port is always the same")
    )]
    pub(crate) proxy: &'a Endpoint,
}

/// What a platform needs to start a `claude` in its sandbox.
pub(crate) struct Entry {
    /// The sandbox program's arguments, before `claude`'s path.
    pub(crate) arguments: Vec<OsString>,
    /// Directories to make in the session directory, private, for the
    /// sandbox to write; they go with it.
    pub(crate) directories: Vec<&'static str>,
    /// The proxy's `host:port`, as programs in the sandbox reach it; `None`
    /// at Full access, which has no proxy.
    pub(crate) proxy: Option<String>,
    /// Variables to set besides the proxy's and [`ENVIRONMENT`].
    pub(crate) environment: Vec<(&'static str, OsString)>,
}

/// An OS sandbox that works on this machine: bubblewrap on Linux, Seatbelt
/// on macOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sandbox {
    program: PathBuf,
    init: PathBuf,
    /// Whether it can show a cache under a layer of its own that takes the
    /// sandbox's writes. Without it, caches are shown empty.
    overlays: bool,
}

/// Why no sandbox can run on this machine. Its message says what to change.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "Tasks below Full access, and Tasks with a read-only Folder, run in a sandbox, and it can't \
     start on this machine: {reason}. {fix}"
)]
pub struct Unavailable {
    /// What went wrong.
    pub reason: String,
    /// What the user can do about it.
    pub fix: String,
}

/// Why a sandbox couldn't be prepared.
#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    /// Required writable Task state is inside a mandatory read-only root.
    #[error("required Task state at {} is inside a protected read-only root; move it outside the root before starting the Task", path.display())]
    RequiredReadOnly {
        /// The required writable path.
        path: PathBuf,
    },
    /// The session directory couldn't be made or filled.
    #[error("couldn't prepare the sandbox in {}: {source}", path.display())]
    Session {
        /// The path.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The proxy didn't start.
    #[error(transparent)]
    Proxy(#[from] ProxyError),
    /// A path the sandbox has to keep from the Task can't be named in its
    /// profile, so the sandbox doesn't start rather than let the Task reach
    /// it (ADR 0093).
    #[error(
        "the sandbox can't keep {} from the Task: its profile takes only paths that are Unicode",
        path.display()
    )]
    Unnamed {
        /// The path.
        path: PathBuf,
    },
}

/// Refuse conflicting state before preparing any files or starting a proxy.
fn writable_state(reach: &Reach) -> Result<(), SandboxError> {
    match &reach.required_read_only {
        Some(path) => Err(SandboxError::RequiredReadOnly { path: path.clone() }),
        None => Ok(()),
    }
}

impl Sandbox {
    /// A sandbox run by `program`, with `init` as the first program inside
    /// it, that shows caches empty. Nothing checks that it works;
    /// [`Sandbox::probe`] does, and finds out whether it can do better.
    #[must_use]
    pub const fn new(program: PathBuf, init: PathBuf) -> Self {
        Self {
            program,
            init,
            overlays: false,
        }
    }

    /// The first of `candidates` that can start a sandbox here, with `init`
    /// as the first program inside it. A second try finds out whether it
    /// can show caches under a layer of its own; see [`Sandbox::overlays`].
    ///
    /// # Errors
    ///
    /// [`Unavailable`], saying what to change, when none can.
    pub async fn probe(candidates: Vec<PathBuf>, init: PathBuf) -> Result<Self, Unavailable> {
        let mut failure = None;
        let mut found = false;
        for program in candidates {
            if !is_executable(&program).await {
                continue;
            }
            found = true;
            match platform::try_sandbox(&program, &init).await {
                Ok(()) => {
                    let overlays = match platform::try_overlay(&program, &init).await {
                        Ok(()) => true,
                        Err(reason) => {
                            tracing::info!(program = %program.display(), %reason, "this sandbox can't layer caches");
                            false
                        }
                    };
                    return Ok(Self {
                        program,
                        init,
                        overlays,
                    });
                }
                Err(reason) => {
                    tracing::info!(program = %program.display(), %reason, "this sandbox doesn't work here");
                    failure.get_or_insert_with(|| format!("{}: {reason}", program.display()));
                }
            }
        }
        Err(Unavailable {
            fix: platform::fix(found, failure.as_deref()),
            reason: failure.unwrap_or_else(|| platform::MISSING.to_owned()),
        })
    }

    /// The program that runs the sandbox.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The path `claude` inside this sandbox at `level` starts
    /// `concierge-sandbox-init` by: below Full access, where bubblewrap
    /// binds it on Linux and its own path on macOS, where the profile lets
    /// the sandbox read it. At Full access the sandbox shows the file system
    /// where it is, so the init is at its own path on both.
    #[must_use]
    pub fn init_inside(&self, level: AccessLevel) -> PathBuf {
        if level == AccessLevel::FullAccess {
            self.init.clone()
        } else {
            platform::init_inside(&self.init)
        }
    }

    /// Whether the sandbox shows the user's caches under a layer of its own,
    /// which takes its writes and is gone when it stops. Where it can't,
    /// bubblewrap shows them empty, so tools fetch again and nothing lasts,
    /// and Seatbelt shows them read-only.
    #[must_use]
    pub const fn overlays(&self) -> bool {
        self.overlays
    }

    /// Prepares a sandbox for one `claude` that reaches `reach` and runs in
    /// `working_directory`: makes `session`, a private directory only this
    /// sandbox uses, writes Claude Code's settings into it and starts the
    /// proxy, on a socket in it on Linux and on a port of `127.0.0.1` on
    /// macOS.
    ///
    /// # Errors
    ///
    /// A [`SandboxError`] when the directory or the proxy can't be set up.
    pub async fn prepare(
        &self,
        reach: &Reach,
        session: PathBuf,
        working_directory: &Path,
    ) -> Result<Prepared, SandboxError> {
        self.prepare_with(reach, session, working_directory, &json!({}), None)
            .await
    }

    /// [`Sandbox::prepare`], with `extra_settings` merged into the Claude
    /// Code settings it writes: arrays under `permissions` concatenated
    /// after the generated ones, every other top-level key set from
    /// `extra_settings`. Nothing in it takes a generated rule away. With
    /// `mcp_config`, writes it beside the settings, readable by the user
    /// alone, for `--mcp-config` ([`Prepared::mcp_config`]); it goes with
    /// the session directory.
    ///
    /// A Full access `reach`, which only keeps read-only Folders from the
    /// Task (ADR 0093), starts no proxy and sets none of its variables; the
    /// sandbox shows the session directory and the whole file system where
    /// they are. Below it, a Muse Task also gets [`MUSE_OWN_RULES_ONLY`].
    ///
    /// The Claude Code settings and the platform's entry are built on a
    /// blocking thread, since both walk the file system.
    ///
    /// # Errors
    ///
    /// A [`SandboxError`] when the directory or the proxy can't be set up.
    pub async fn prepare_with(
        &self,
        reach: &Reach,
        session: PathBuf,
        working_directory: &Path,
        extra_settings: &Value,
        mcp_config: Option<&Value>,
    ) -> Result<Prepared, SandboxError> {
        settle_state(reach).await?;
        let failed = |source| SandboxError::Session {
            path: session.clone(),
            source,
        };
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&session)
            .await
            .map_err(failed)?;
        for leftover in platform::LEFTOVERS {
            remove(&session.join(leftover)).await.map_err(failed)?;
        }
        let full = reach.level() == AccessLevel::FullAccess;
        let proxy = if full {
            None
        } else {
            Some(platform::start_proxy(reach, &session, refusal(reach)).await?)
        };
        let owned = reach.clone();
        let init = self.init.clone();
        let overlays = self.overlays;
        let host_session = session.clone();
        let endpoint = proxy.as_ref().map(|proxy| proxy.endpoint().clone());
        let directory = working_directory.to_owned();
        let extra = extra_settings.clone();
        let (settings, entry) = tokio::task::spawn_blocking(move || {
            let settings = rules::merged(rules::claude_settings(&owned), &extra).to_string();
            let entry = match &endpoint {
                Some(endpoint) => {
                    let session = Session {
                        directory: &host_session,
                        proxy: endpoint,
                    };
                    platform::entry(&owned, overlays, &init, &session, &directory)
                }
                None => platform::full_entry(&owned, &directory),
            };
            (settings, entry)
        })
        .await
        .map_err(|error| failed(io::Error::other(error)))?;
        let entry = entry?;
        write_private(&session.join(SETTINGS), settings.as_bytes())
            .await
            .map_err(failed)?;
        if let Some(config) = mcp_config {
            write_private(&session.join(MCP_CONFIG), config.to_string().as_bytes())
                .await
                .map_err(failed)?;
        }
        let mut directories = Vec::new();
        for name in entry.directories {
            let path = session.join(name);
            DirBuilder::new()
                .mode(0o700)
                .create(&path)
                .await
                .map_err(failed)?;
            directories.push(path);
        }
        let environment = variables(reach, entry.proxy.as_deref(), entry.environment);
        let inside = |name: &str| {
            if full {
                session.join(name)
            } else {
                platform::inside(&session, name)
            }
        };
        Ok(Prepared {
            program: self.program.clone(),
            arguments: entry.arguments,
            environment,
            settings: inside(SETTINGS),
            mcp_config: mcp_config.map(|_| inside(MCP_CONFIG)),
            proxy,
            directories,
            session,
        })
    }
}

/// The variables a process in the sandbox of `reach` gets: with a `proxy`, its
/// `host:port`, those that lead every tool to it and [`ENVIRONMENT`]; for a
/// Muse Task below Full access [`MUSE_OWN_RULES_ONLY`]; then the `platform`'s
/// own.
fn variables(
    reach: &Reach,
    proxy: Option<&str>,
    platform: Vec<(&'static str, OsString)>,
) -> Vec<(OsString, OsString)> {
    let proxied = proxy.into_iter().flat_map(|proxy| {
        let url = OsString::from(format!("http://{proxy}"));
        PROXY_VARIABLES
            .iter()
            .map(move |name| (*name, url.clone()))
            .chain(ENVIRONMENT.map(|(name, value)| (name, OsString::from(value))))
    });
    let hides_rules = reach.harness() == Harness::Muse && reach.level() != AccessLevel::FullAccess;
    let own_rules = hides_rules.then(|| {
        let (name, value) = MUSE_OWN_RULES_ONLY;
        (name, OsString::from(value))
    });
    proxied
        .chain(own_rules)
        .chain(platform)
        .map(|(name, value)| (OsString::from(name), value))
        .collect()
}

/// What a refused host is told, after its name: where the user lets a Task
/// reach it (ADR 0048).
fn refusal(reach: &Reach) -> String {
    match reach.level() {
        AccessLevel::Sandboxed => "This Task is at Sandboxed, which reaches only Claude's own \
                                   hosts. Give it Folder access and add the host in Concierge's \
                                   Settings, under Network, or give it Home access."
            .to_owned(),
        level => format!(
            "This Task is at {level}. Add the host in Concierge's Settings, under Network, or give \
             the Task Home access."
        ),
    }
}

/// A sandbox ready for one `claude`: the command that enters it and the
/// proxy it reaches the network through. Dropping it stops the proxy and
/// removes the session directory, with what the sandbox wrote in it.
pub struct Prepared {
    program: PathBuf,
    arguments: Vec<OsString>,
    environment: Vec<(OsString, OsString)>,
    /// The Claude Code settings as `claude` sees them.
    settings: PathBuf,
    /// The MCP servers Concierge gives `claude`, as it sees them.
    mcp_config: Option<PathBuf>,
    proxy: Option<Proxy>,
    /// Directories in the session directory the sandbox writes.
    directories: Vec<PathBuf>,
    session: PathBuf,
}

impl fmt::Debug for Prepared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Prepared")
            .field("program", &self.program)
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

impl Prepared {
    /// The program that enters the sandbox.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Its arguments. `claude`'s path and command line go after them.
    #[must_use]
    pub fn arguments(&self) -> &[OsString] {
        &self.arguments
    }

    /// Variables to set on top of the rest.
    #[must_use]
    pub fn environment(&self) -> &[(OsString, OsString)] {
        &self.environment
    }

    /// The Claude Code settings file as `claude` sees it inside the
    /// sandbox, for `--settings`.
    #[must_use]
    pub fn settings(&self) -> PathBuf {
        self.settings.clone()
    }

    /// The file of MCP servers [`Sandbox::prepare_with`] was given, as
    /// `claude` sees it inside the sandbox, for `--mcp-config`; `None` when
    /// it was given none.
    #[must_use]
    pub fn mcp_config(&self) -> Option<&Path> {
        self.mcp_config.as_deref()
    }

    /// The hosts its proxy refused so far because the Access level doesn't
    /// reach them, each once, in the order it first refused them, less
    /// Claude Code's own telemetry ([`CLAUDE_TELEMETRY_HOSTS`]).
    #[must_use]
    pub fn refused_hosts(&self) -> Vec<String> {
        without_telemetry(
            self.proxy
                .as_ref()
                .map(Proxy::refused_hosts)
                .unwrap_or_default(),
        )
    }
}

/// `hosts` less those Claude Code sends its own telemetry to.
fn without_telemetry(hosts: Vec<String>) -> Vec<String> {
    let telemetry: Vec<HostPattern> = CLAUDE_TELEMETRY_HOSTS
        .iter()
        .filter_map(|host| host.parse().ok())
        .collect();
    hosts
        .into_iter()
        .filter(|host| !telemetry.iter().any(|pattern| pattern.matches(host)))
        .collect()
}

impl Drop for Prepared {
    fn drop(&mut self) {
        // The proxy goes first: it removes its socket.
        drop(self.proxy.take());
        // `remove_dir_all` doesn't follow links, so a link the sandbox left
        // in its own directory can't take the daemon anywhere else.
        // In order: the session directory goes once it is empty.
        let directories = self.directories.iter().map(std::fs::remove_dir_all);
        let files = [SETTINGS, MCP_CONFIG]
            .into_iter()
            .map(|name| std::fs::remove_file(self.session.join(name)));
        let session = std::iter::once_with(|| std::fs::remove_dir(&self.session));
        for result in directories.chain(files).chain(session) {
            if let Err(error) = result
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::debug!(%error, session = %self.session.display(), "couldn't clean up a sandbox");
            }
        }
    }
}

/// Where the sandbox program may be. On Linux, bubblewrap: each directory
/// of the `PATH`s given, in order, then `/usr/bin`, whose copy a
/// distribution's security policy may allow when others are refused. On
/// macOS, only the system's own `/usr/bin/sandbox-exec`.
#[must_use]
pub fn candidates(paths: &[&OsStr]) -> Vec<PathBuf> {
    platform::candidates(paths)
}

/// Whether `path` is a file someone can run.
pub async fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    tokio::fs::metadata(path)
        .await
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

/// Refuses a `reach` whose required state it can't write
/// ([`writable_state`]), then makes what it keeps a Muse Task from writing in
/// its data folder: the linked skills folders' folder and an empty plugin
/// registry, unless there. A link on the way, which only a Muse outside the
/// sandbox could have left, is removed first, so nothing is made where it
/// points. Nothing to make for another Task, or at Full access.
async fn settle_state(reach: &Reach) -> Result<(), SandboxError> {
    writable_state(reach)?;
    let Some(data) = reach.muse_data() else {
        return Ok(());
    };
    make_kept(data)
        .await
        .map_err(|source| SandboxError::Session {
            path: data.to_owned(),
            source,
        })
}

/// The I/O of [`settle_state`], for the Muse data folder `data`.
async fn make_kept(data: &Path) -> io::Result<()> {
    let registry = data.join(MUSE_REGISTRY);
    let folders = registry
        .parent()
        .into_iter()
        .flat_map(Path::ancestors)
        .take_while(|folder| *folder != data)
        .collect::<Vec<_>>();
    let homes = data.join(MUSE_SKILL_HOMES);
    for folder in folders.into_iter().rev().chain([homes.as_path()]) {
        remove_link(folder).await?;
        match DirBuilder::new().mode(0o700).create(folder).await {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
            _ => {}
        }
    }
    remove_link(&registry).await?;
    match write_private(&registry, MUSE_EMPTY_REGISTRY.as_bytes()).await {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
        _ => Ok(()),
    }
}

/// Removes `path` if it is a link.
async fn remove_link(path: &Path) -> io::Result<()> {
    match tokio::fs::symlink_metadata(path).await {
        Ok(metadata) if metadata.is_symlink() => tokio::fs::remove_file(path).await,
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

async fn remove(path: &Path) -> io::Result<()> {
    match tokio::fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

async fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .await?;
    file.write_all(contents).await?;
    file.flush().await
}

/// How long a probe of a sandbox gets.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// Runs `probe`, a command that tries a sandbox, for at most
/// [`PROBE_TIMEOUT`].
///
/// # Errors
///
/// What went wrong: the last line it wrote to its standard error, else how
/// it exited, why it couldn't run, or that it took too long.
pub(crate) async fn probed(probe: &mut Command) -> Result<(), String> {
    match timeout(PROBE_TIMEOUT, probe.output()).await {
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

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use super::{candidates, without_telemetry};

    #[test]
    fn claude_codes_own_telemetry_isnt_told_as_a_refused_host() {
        let refused = vec![
            "http-intake.logs.us5.datadoghq.com".to_owned(),
            "mcp.linear.app".to_owned(),
        ];

        assert_eq!(without_telemetry(refused), ["mcp.linear.app"]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn candidates_follow_the_paths_in_order_and_end_with_the_systems_own() {
        let found = candidates(&[
            OsStr::new("/a/bin:relative:/b/bin"),
            OsStr::new("/b/bin:/c/bin"),
        ]);

        assert_eq!(
            found,
            ["/a/bin", "/b/bin", "/c/bin", "/usr/bin"]
                .iter()
                .map(|directory| PathBuf::from(directory).join(crate::platform::PROGRAM))
                .collect::<Vec<_>>()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_only_candidate_is_the_systems_own_sandbox_exec() {
        let found = candidates(&[OsStr::new("/opt/homebrew/bin:/a/bin")]);

        assert_eq!(found, [PathBuf::from("/usr/bin/sandbox-exec")]);
    }
}
