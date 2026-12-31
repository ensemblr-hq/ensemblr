//! Starting a `muse serve` process that is safe to use.
//!
//! Muse runs a tool call whose hook it drops, and `hook/list` names neither of
//! ours. So before a session starts, the process has to show both hooks at
//! work: `session/userShell` runs them without a model, on a throwaway session,
//! with a command that does nothing. It shows that this process calls both
//! hooks and honors a denial from each for that command. It can't show the same
//! of a model's tool calls, which the release's version stands for, or of hooks
//! the process might drop later, which the other hook then has to catch.

mod proof;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_harness::rpc::{self, Incoming};
use ensemblr_harness::{
    CliVersion, HarnessProcess, HookRelay, Lines, Session, SessionError, SpawnSettings, StartError,
    check_working_directory,
};
use serde_json::{Value, json};
use tokio::io::AsyncRead;
use tokio::process::ChildStdout;
use tokio::sync::mpsc;
use tokio::time::{self, Instant};
use uuid::Uuid;

use self::proof::prove;
use super::{MuseBackend, MuseSession};
use crate::config::{self, refused};
use crate::gate::Gate;
use crate::gate::project_hooks::ProjectHooks;
use crate::muse::{Muse, OLDEST_SUPPORTED};

/// How long a new process gets to answer `initialize`.
const INITIALIZE_TIMEOUT: Duration = Duration::from_secs(60);

/// How long any other request gets.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// How long one run of the proof command gets, both hooks included.
const PROOF_TIMEOUT: Duration = Duration::from_secs(30);

/// The plugin id the wire hook is declared under.
const PLUGIN_ID: &str = "ensemblr";

/// The wire hook's own id.
const HOOK_ID: &str = "gate";

/// The longest Muse waits for a wire hook's answer.
const WIRE_HOOK_TIMEOUT_MS: u64 = 10_000;

/// What the proof asks Muse to run. It does nothing, so it is safe even when a
/// hook that should have stopped it let it through.
const PROOF_COMMAND: &str = ":";

/// The name of the folder, inside the data folder, that the proof's throwaway
/// sessions work in. It holds no repository, so no repository hook runs there.
const PROOF_FOLDER: &str = "ensemblr-proof";

/// How often our own MCP server is asked about while it is still starting.
const SERVER_POLL: Duration = Duration::from_millis(200);

/// What a process is started for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// A session: new, resumed or forked, with both hooks.
    Session,
    /// Only to read what a session would offer.
    Options,
}

/// A process that has said `initialize` and declared the wire hook.
#[derive(Debug)]
pub(crate) struct Launched {
    /// The process.
    pub(crate) process: HarnessProcess,
    /// Lines to its stdin.
    pub(crate) stdin: mpsc::WeakUnboundedSender<String>,
    /// Its stdout.
    pub(crate) stdout: Lines<ChildStdout>,
    /// Its hooks.
    pub(crate) gate: Gate,
    /// The next unused request id.
    pub(crate) next_id: u64,
    /// Messages read while waiting for the handshake's answers, in order.
    pub(crate) unread: Vec<Value>,
    /// The user's own `XDG_DATA_HOME`, or `None` when it was unset, for the
    /// prefix that gives it back to the agent's commands.
    #[expect(
        dead_code,
        reason = "F launch seam preserved; Gate owns the command environment restore"
    )]
    pub(crate) user_data_home: Option<OsString>,
}

/// The lines to and from a process before its session is running.
#[derive(Debug)]
struct Handshake<R> {
    stdin: mpsc::WeakUnboundedSender<String>,
    stdout: Lines<R>,
    next_id: u64,
    unread: Vec<Value>,
}

/// A fresh id in the one form Muse takes for commands.
///
/// Takes nothing and returns a `UUIDv7`.
fn command_id() -> String {
    Uuid::now_v7().to_string()
}

impl<R: AsyncRead + Unpin> Handshake<R> {
    /// Takes the process's `stdin` and `stdout`, with nothing sent yet.
    fn new(stdin: mpsc::WeakUnboundedSender<String>, stdout: R) -> Self {
        Self {
            stdin,
            stdout: Lines::new(stdout),
            next_id: 1,
            unread: Vec::new(),
        }
    }

    /// Writes `message` as a JSON-RPC 2.0 line, which Muse requires.
    ///
    /// Takes the message.
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] when the process takes no more lines.
    fn send(&self, mut message: Value) -> Result<(), SessionError> {
        message["jsonrpc"] = "2.0".into();
        let stdin = self.stdin.upgrade().ok_or(SessionError::Exited)?;
        stdin
            .send(message.to_string())
            .map_err(|_| SessionError::Exited)
    }

    /// Sends the request `method` with `params` and returns its id.
    ///
    /// # Errors
    ///
    /// [`SessionError::Exited`] when the process takes no more lines.
    fn ask(&mut self, method: &str, params: Value) -> Result<u64, SessionError> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(rpc::request(id, method, params))?;
        Ok(id)
    }

    /// Sends `method` with `params` and waits up to `timeout` for its result,
    /// keeping every other message for the session.
    ///
    /// # Errors
    ///
    /// [`StartError::Handshake`] when Muse refuses, stops or doesn't answer.
    async fn request(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, StartError> {
        let id = self.ask(method, params).map_err(StartError::Handshake)?;
        let answered = async {
            while let Some(line) = self.stdout.next_line().await {
                match rpc::parse(&line) {
                    Some(Incoming::Response {
                        id: answered,
                        outcome,
                    }) if answered == id => {
                        return outcome.map_err(|error| {
                            refused(format!("Muse Code refused {method}: {}", error.message))
                        });
                    }
                    Some(_) => self.unread.extend(serde_json::from_str(&line).ok()),
                    None => tracing::debug!("muse wrote a line that isn't a message"),
                }
            }
            Err(StartError::Handshake(SessionError::Exited))
        };
        time::timeout(timeout, answered)
            .await
            .map_err(|_| StartError::Handshake(SessionError::Timeout(timeout)))?
    }

    /// Says `initialize`, asking for `capabilities`, refuses a release older
    /// than the hooks were proven on or one that grants less, and says
    /// `initialized`.
    ///
    /// Takes the capabilities the start can't do without.
    ///
    /// # Errors
    ///
    /// [`StartError::Handshake`] with what is missing.
    async fn initialize(&mut self, capabilities: &[&str]) -> Result<(), StartError> {
        let answer = self
            .request(
                "initialize",
                json!({
                    "clientInfo": {"name": "ensemblr", "version": env!("CARGO_PKG_VERSION")},
                    "capabilities": {
                        "requestedCapabilities": capabilities,
                        "experimentalApi": true,
                    },
                }),
                INITIALIZE_TIMEOUT,
            )
            .await?;
        let version = answer["serverInfo"]["version"].as_str().unwrap_or_default();
        if !version
            .parse::<CliVersion>()
            .is_ok_and(|version| version >= OLDEST_SUPPORTED)
        {
            return Err(refused(format!(
                "Muse Code {version} is too old. Update to {OLDEST_SUPPORTED} or later."
            )));
        }
        let granted = answer["grantedCapabilities"].as_array();
        if let Some(missing) = capabilities.iter().find(|wanted| {
            !granted.is_some_and(|granted| granted.iter().any(|name| name == **wanted))
        }) {
            return Err(refused(format!(
                "Muse Code didn't grant {missing}, which a checked Session needs."
            )));
        }
        self.send(rpc::notification("initialized"))
            .map_err(StartError::Handshake)
    }

    /// Refuses a signed-out user, then has Muse load its models. Muse runs no
    /// hook until it can resolve a model, so the proof needs both.
    ///
    /// Takes nothing but the handshake.
    ///
    /// # Errors
    ///
    /// [`StartError::NotLoggedIn`] when Muse needs a sign-in it doesn't have,
    /// [`StartError::Handshake`] when it doesn't answer.
    async fn signed_in(&mut self) -> Result<(), StartError> {
        let account = self
            .request("account/read", json!({}), REQUEST_TIMEOUT)
            .await?;
        if account["state"] == "loggedOut" && account["credentialRequired"] != false {
            return Err(StartError::NotLoggedIn);
        }
        self.request("model/list", json!({}), REQUEST_TIMEOUT)
            .await
            .map(drop)
    }

    /// Starts a session in `directory` with `approval_mode` and returns its id.
    ///
    /// # Errors
    ///
    /// [`StartError::Handshake`] when Muse doesn't start one.
    async fn throwaway_session(
        &mut self,
        directory: &Path,
        approval_mode: &str,
    ) -> Result<String, StartError> {
        let answer = self
            .request(
                "session/start",
                json!({
                    "commandId": command_id(),
                    "approvalMode": approval_mode,
                    "workspaceRoot": directory.to_string_lossy(),
                }),
                REQUEST_TIMEOUT,
            )
            .await?;
        answer["session"]["sessionId"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| refused("Muse Code started a session without an id."))
    }
}

/// Declares the wire hook over every tool.
///
/// Takes the handshake.
///
/// # Errors
///
/// [`StartError::Handshake`] when Muse doesn't take it.
async fn declare_wire_hook<R: AsyncRead + Unpin>(
    handshake: &mut Handshake<R>,
) -> Result<(), StartError> {
    handshake
        .request(
            "hook/declare",
            json!({"hooks": [{
                "pluginId": PLUGIN_ID,
                "hookId": HOOK_ID,
                "event": "preToolUse",
                "matcher": "*",
                "timeoutMs": WIRE_HOOK_TIMEOUT_MS,
            }]}),
            REQUEST_TIMEOUT,
        )
        .await
        .map(drop)
}

/// Starts `muse serve` with `arguments` in a process group of its own, with the
/// user's login environment, as their terminal and the sign-in have it, and what
/// the gate depends on.
///
/// Takes the backend, the settings, the private data folder, the merged skills
/// folder and the arguments.
///
/// # Errors
///
/// [`StartError::Spawn`] when it couldn't be run.
async fn start_process(
    backend: &MuseBackend,
    settings: &SpawnSettings,
    data_home: &Path,
    skills_home: Option<&Path>,
    arguments: &[String],
) -> Result<
    (
        HarnessProcess,
        ChildStdout,
        mpsc::WeakUnboundedSender<String>,
    ),
    StartError,
> {
    let program = backend.muse.program();
    let spawn_error = |source| StartError::Spawn {
        program: program.to_owned(),
        source,
    };
    let mut command = backend.muse.command_through(settings.wrapper.as_ref());
    command
        .args(arguments)
        .current_dir(&settings.working_directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    config::environment(&mut command, settings, data_home, skills_home);
    let child = command.spawn().map_err(spawn_error)?;
    HarnessProcess::attach(child, "muse", backend.ledger.clone())
        .await
        .ok_or_else(|| spawn_error(io::Error::other("muse's pipes weren't set up")))
}

/// The error to show for a start that failed: what the process said on its way
/// out, when it is gone.
///
/// Takes the process and the failure.
async fn explain(process: &mut HarnessProcess, error: StartError) -> StartError {
    if matches!(error, StartError::Handshake(SessionError::Exited))
        && let Ok(exit) = process.terminate().await
    {
        return StartError::Exited {
            code: exit.code,
            stderr: exit.stderr,
        };
    }
    error
}

/// Whether `directory` or a folder above it has hooks a repository brought.
/// A folder that can't be looked into counts as one that has.
///
/// Takes the session's working directory.
async fn has_project_hooks(directory: &Path) -> bool {
    for folder in directory.ancestors() {
        if tokio::fs::try_exists(folder.join(".muse/hooks.json"))
            .await
            .unwrap_or(true)
        {
            return true;
        }
    }
    false
}

/// The repository's hooks, listed by a process that doesn't trust the
/// repository and so runs none of them. Done at every start and resume, because
/// a changed hooks file has new keys.
///
/// Takes the backend, the settings and the private data folder.
///
/// # Errors
///
/// [`StartError`] when they couldn't be listed.
async fn discover(
    backend: &MuseBackend,
    settings: &SpawnSettings,
    data_home: &Path,
) -> Result<ProjectHooks, StartError> {
    if !has_project_hooks(&settings.working_directory).await {
        return Ok(ProjectHooks::default());
    }
    let arguments = config::DISCOVERY_ARGUMENTS.map(str::to_owned);
    let (mut process, stdout, stdin) =
        start_process(backend, settings, data_home, None, &arguments).await?;
    let listed = async {
        let mut handshake = Handshake::new(stdin, stdout);
        handshake.initialize(&[]).await?;
        let session = handshake
            .throwaway_session(&settings.working_directory, "denyUnmatched")
            .await?;
        handshake
            .request("hook/list", json!({"sessionId": session}), REQUEST_TIMEOUT)
            .await
    }
    .await;
    let listed = match listed {
        Ok(listed) => listed,
        Err(error) => return Err(explain(&mut process, error).await),
    };
    if let Err(error) = process.terminate().await {
        tracing::warn!(%error, "couldn't end the process that listed the repository's hooks");
    }
    ProjectHooks::discovered(&listed).map_err(refused)
}

/// A new empty folder of this start's own for the proof's sessions.
///
/// Takes the private data folder and returns the folder.
///
/// # Errors
///
/// [`StartError::SessionDirectory`] when it couldn't be made.
async fn proof_folder(data_home: &Path) -> Result<PathBuf, StartError> {
    let folder = data_home.join(PROOF_FOLDER).join(command_id());
    tokio::fs::create_dir_all(&folder)
        .await
        .map_err(|source| StartError::SessionDirectory {
            path: folder.clone(),
            source,
        })?;
    Ok(folder)
}

/// The folder `TBH_USER_SKILLS_HOME` names: the user's own skills folder, which
/// Muse would look for in the private data folder, or, when the session brings
/// skills of its own, one that links them beside the user's. `None` leaves the
/// variable alone, when nothing says where the user's folder is.
///
/// Takes the user's `muse`, the settings and the private data folder.
///
/// # Errors
///
/// [`StartError::SessionDirectory`] when the links couldn't be made.
async fn skills_home(
    muse: &Muse,
    settings: &SpawnSettings,
    data_home: &Path,
) -> Result<Option<PathBuf>, StartError> {
    let theirs = |name: &str| config::variable(settings, name, muse.variable(name));
    let user = muse
        .variable("TBH_USER_SKILLS_HOME")
        .map(PathBuf::from)
        .filter(|folder| folder.is_absolute())
        .or_else(|| crate::skills::user_skills_directory(theirs("XDG_DATA_HOME"), theirs("HOME")));
    if settings.skills.is_empty() {
        return Ok(user);
    }
    let roots = settings.skill_roots();
    let factory = ensemblr_harness::factory_files(&settings.skills);
    let data = data_home.to_owned();
    tokio::task::spawn_blocking(move || {
        crate::skills::merged_folder(&data, &roots, &factory, user.as_deref())
    })
    .await
    .map_err(|error| refused(error.to_string()))?
    .map(Some)
    .map_err(|source| StartError::SessionDirectory {
        path: data_home.to_owned(),
        source,
    })
}

/// Declares the wire hook and, for a session, proves both hooks.
///
/// Takes the handshake, the relay, the private data folder and the mode.
///
/// # Errors
///
/// [`StartError`] when the process can't be trusted to check its calls.
async fn check_process(
    handshake: &mut Handshake<ChildStdout>,
    relay: &mut HookRelay,
    data_home: &Path,
    mode: Mode,
) -> Result<(), StartError> {
    handshake.initialize(&["sessionMcp", "userShell"]).await?;
    declare_wire_hook(handshake).await?;
    handshake.signed_in().await?;
    if mode == Mode::Options {
        return Ok(());
    }
    let folder = proof_folder(data_home).await?;
    let proven = prove(handshake, relay, &folder, PROOF_COMMAND, PROOF_TIMEOUT).await;
    if let Err(error) = tokio::fs::remove_dir_all(&folder).await {
        tracing::debug!(%error, "couldn't remove the start-up check's folder");
    }
    proven
}

/// Starts `muse serve` for `backend` as `settings` say, for `mode`: the
/// repository's hooks switched off, both of ours declared and, for a session,
/// shown to work.
///
/// # Errors
///
/// [`StartError`] when the process couldn't be run or can't be trusted to check
/// its tool calls.
pub(crate) async fn spawn(
    backend: &MuseBackend,
    settings: &SpawnSettings,
    mode: Mode,
) -> Result<Launched, StartError> {
    check_working_directory(&settings.working_directory).await?;
    let inherited = std::env::var_os(config::CONTRIBUTOR_VARIABLE);
    let settings = &SpawnSettings {
        contributor_mode: config::contributor_mode(settings, &backend.muse, inherited),
        ..settings.clone()
    };
    let data_home = settings
        .state_directory
        .clone()
        .unwrap_or_else(|| backend.data.clone());
    tokio::fs::create_dir_all(&data_home)
        .await
        .map_err(|source| StartError::SessionDirectory {
            path: data_home.clone(),
            source,
        })?;
    let skills_home = skills_home(&backend.muse, settings, &data_home).await?;
    let project_hooks = discover(backend, settings, &data_home).await?;
    let mut relay = HookRelay::open(settings.state_directory.as_deref(), "ensemblr-muse-")
        .map_err(|source| StartError::Spawn {
            program: backend.muse.program().to_owned(),
            source,
        })?;
    let arguments = config::serve_arguments(settings, &relay.command(), project_hooks.keys());
    let (mut process, stdout, stdin) = start_process(
        backend,
        settings,
        &data_home,
        skills_home.as_deref(),
        &arguments,
    )
    .await?;
    let mut handshake = Handshake::new(stdin.clone(), stdout);
    if let Err(error) = check_process(&mut handshake, &mut relay, &data_home, mode).await {
        return Err(explain(&mut process, error).await);
    }
    let data_variable = "XDG_DATA_HOME";
    let user_data_home = config::variable(
        settings,
        data_variable,
        backend.muse.variable(data_variable),
    );
    let mut gate = Gate::new(relay, settings, user_data_home.clone());
    gate.project_hooks = project_hooks;
    Ok(Launched {
        process,
        stdin,
        stdout: handshake.stdout,
        gate,
        next_id: handshake.next_id,
        unread: handshake.unread,
        user_data_home,
    })
}

/// Waits until the session's MCP servers show ours as it has to be: the one
/// this start added, connected, or no server of that name at all.
///
/// Takes the session and whether this start added ours.
///
/// # Errors
///
/// [`StartError::Handshake`] when another server holds the name, ours is missing
/// or doubled, or it doesn't connect in time.
async fn check_own_server(session: &mut MuseSession, expected: bool) -> Result<(), StartError> {
    let params = json!({"sessionId": session.session_id().to_string()});
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    loop {
        let servers = session
            .call("mcpServer/list", params.clone(), REQUEST_TIMEOUT)
            .await
            .map_err(StartError::Handshake)?;
        let inventory = session
            .call("mcpServer/readInventory", params.clone(), REQUEST_TIMEOUT)
            .await
            .map_err(StartError::Handshake)?;
        if config::own_server_ready(&servers, &inventory, expected).map_err(refused)? {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(refused(
                "Ensemblr's tools didn't connect to Muse Code in time.",
            ));
        }
        time::sleep(SERVER_POLL).await;
    }
}

/// Checks, after the session is started, that its process lists no repository
/// hook that isn't switched off and that no other MCP server stands in for ours.
/// Our own hooks were shown to work before the session started; `hook/list`
/// names neither.
///
/// # Errors
///
/// [`StartError::Handshake`] when a check fails or a list can't be read.
pub(crate) async fn check_hooks(session: &mut MuseSession) -> Result<(), StartError> {
    let params = json!({"sessionId": session.session_id().to_string()});
    let listed = session
        .call("hook/list", params, REQUEST_TIMEOUT)
        .await
        .map_err(StartError::Handshake)?;
    session.gate.project_hooks.check(&listed).map_err(refused)?;
    let expected = session.gate.project_hooks.expects_own_server();
    check_own_server(session, expected).await
}
