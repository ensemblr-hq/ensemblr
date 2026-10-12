//! The OS sandbox a `claude` runs in below Full access, and the proxy it
//! reaches the network through.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use concierge_core::AccessLevel;
use serde_json::{Value, json};
use tokio::fs::DirBuilder;

use crate::network::HostPattern;
use crate::platform;
use crate::proxy::{Proxy, ProxyError};
use crate::reach::{CLAUDE_TELEMETRY_HOSTS, Reach};
use crate::rules;

/// The port the sandbox's programs reach the proxy on, inside the
/// sandbox's own network namespace.
pub const PROXY_PORT: u16 = 3128;

/// Where a sandbox finds what the daemon prepared for it: the proxy's
/// socket and the Claude Code settings.
pub(crate) const SESSION: &str = "/run/concierge/session";

/// Where a sandbox finds the init program.
pub(crate) const INIT: &str = "/run/concierge/init";

/// The proxy's socket in a session directory.
pub(crate) const PROXY_SOCKET: &str = "proxy.sock";

/// The Claude Code settings in a session directory.
const SETTINGS: &str = "settings.json";

/// Variables every sandboxed process gets: the proxy, for every tool that
/// reads the usual variables and for Node's own `fetch`, and no
/// self-updates of a Claude Code that can't write its own install. Loopback
/// stays off the proxy: a server the sandbox starts listens on its own
/// `127.0.0.1`, and the init forwards the ports [`Reach::ports`] names from
/// there to this machine's (ADR 0054).
const ENVIRONMENT: [(&str, &str); 10] = [
    ("HTTP_PROXY", "http://127.0.0.1:3128"),
    ("HTTPS_PROXY", "http://127.0.0.1:3128"),
    ("ALL_PROXY", "http://127.0.0.1:3128"),
    ("http_proxy", "http://127.0.0.1:3128"),
    ("https_proxy", "http://127.0.0.1:3128"),
    ("all_proxy", "http://127.0.0.1:3128"),
    ("NO_PROXY", "localhost,127.0.0.1,::1"),
    ("no_proxy", "localhost,127.0.0.1,::1"),
    ("NODE_USE_ENV_PROXY", "1"),
    ("DISABLE_AUTOUPDATER", "1"),
];

/// An OS sandbox that works on this machine: bubblewrap on Linux.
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
    "Tasks below Full access run in a sandbox, and it can't start on this machine: {reason}. {fix}"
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
                            tracing::info!(program = %program.display(), %reason, "this sandbox shows caches empty");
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

    /// Whether the sandbox shows the user's caches under a layer of its own,
    /// which takes its writes and is gone when it stops. Where it can't, it
    /// shows them empty, so tools fetch again and nothing lasts.
    #[must_use]
    pub const fn overlays(&self) -> bool {
        self.overlays
    }

    /// Prepares a sandbox for one `claude` that reaches `reach` and runs in
    /// `working_directory`: makes `session`, a private directory only this
    /// sandbox uses, writes Claude Code's settings into it and starts the
    /// proxy on a socket in it.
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
        self.prepare_with(reach, session, working_directory, &json!({}))
            .await
    }

    /// [`Sandbox::prepare`], with `extra_settings` merged into the Claude
    /// Code settings it writes: arrays under `permissions` concatenated
    /// after the generated ones, every other top-level key set from
    /// `extra_settings`. Nothing in it takes a generated rule away.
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
    ) -> Result<Prepared, SandboxError> {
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
        for leftover in [PROXY_SOCKET, SETTINGS] {
            remove(&session.join(leftover)).await.map_err(failed)?;
        }
        let owned = reach.clone();
        let init = self.init.clone();
        let overlays = self.overlays;
        let host_session = session.clone();
        let directory = working_directory.to_owned();
        let extra = extra_settings.clone();
        // Both walk the file system.
        let (settings, arguments) = tokio::task::spawn_blocking(move || {
            let settings = rules::merged(rules::claude_settings(&owned), &extra).to_string();
            let arguments = platform::arguments(&owned, overlays, &init, &host_session, &directory);
            (settings, arguments)
        })
        .await
        .map_err(|error| failed(io::Error::other(error)))?;
        write_private(&session.join(SETTINGS), settings.as_bytes())
            .await
            .map_err(failed)?;
        let proxy = Proxy::start(
            session.join(PROXY_SOCKET),
            reach.network().clone(),
            reach.ports(),
            reach.connector_hosts(),
            refusal(reach),
        )
        .await?;
        Ok(Prepared {
            program: self.program.clone(),
            arguments,
            environment: ENVIRONMENT
                .iter()
                .map(|(name, value)| (OsString::from(name), OsString::from(value)))
                .collect(),
            proxy: Some(proxy),
            session,
        })
    }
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
/// removes the session directory.
pub struct Prepared {
    program: PathBuf,
    arguments: Vec<OsString>,
    environment: Vec<(OsString, OsString)>,
    proxy: Option<Proxy>,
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
        Path::new(SESSION).join(SETTINGS)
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
        let settings = self.session.join(SETTINGS);
        for result in [
            std::fs::remove_file(&settings),
            std::fs::remove_dir(&self.session),
        ] {
            if let Err(error) = result
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::debug!(%error, session = %self.session.display(), "couldn't clean up a sandbox");
            }
        }
    }
}

/// Where bubblewrap may be: each directory of the `PATH`s given, in order,
/// then `/usr/bin`, whose copy a distribution's security policy may allow
/// when others are refused.
#[must_use]
pub fn candidates(paths: &[&OsStr]) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let found = paths
        .iter()
        .flat_map(std::env::split_paths)
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(platform::PROGRAM))
        .chain([Path::new("/usr/bin").join(platform::PROGRAM)]);
    for candidate in found {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates
}

async fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    tokio::fs::metadata(path)
        .await
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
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
}
