//! Programs on this computer that a Task's Connectors use, run by the daemon
//! outside the sandbox.
//!
//! A stdio MCP server inside the sandbox hits every limit of the Access
//! level: files, hosts, caches and Unix sockets. Even at Full access,
//! where the sandbox only keeps read-only Folders, macOS refuses every
//! Apple Event from inside Seatbelt (ADR 0185). So the daemon starts a
//! Connector's program on the host instead, with the user's environment, and
//! `claude` reaches it through a forwarded port: Claude Code starts
//! `concierge-sandbox-init --pipe <port>` in its place, which connects,
//! sends the program's token and carries its stdio over the connection.
//!
//! Each connection that sends a program's token starts that program anew; the
//! end of the connection kills it, and its exit closes the connection. Every
//! program runs in a process group of its own, so killing it kills what it
//! started too.

use std::ffi::OsString;
use std::fmt;
use std::io;
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use ensemblr_base::{AccessLevel, hex};
use rustix::process::{Pid, Signal, kill_process_group};
use serde_json::{Map, Value, json};
use subtle::ConstantTimeEq as _;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, ChildStderr, Command};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{sleep, timeout};

use crate::sandbox::{PROXY_PORT, Sandbox};

/// The variable `concierge-sandbox-init --pipe` reads its token from.
const TOKEN_VARIABLE: &str = "CONCIERGE_PIPE_TOKEN";
/// How many random bytes make a token.
const TOKEN_BYTES: usize = 32;
/// The longest first line a connection may send, newline included.
const MAX_TOKEN_LINE: u64 = 128;
/// How long a connection gets to send its token.
const TOKEN_TIMEOUT: Duration = Duration::from_secs(10);
/// The most connections served at once, waiting for a token or not.
const MAX_CONNECTIONS: usize = 64;
/// The pause after a failed `accept`, so a descriptor shortage can't spin.
const ACCEPT_BACKOFF: Duration = Duration::from_millis(100);
/// How long a program gets to exit by itself once its input has ended.
const EXIT_GRACE: Duration = Duration::from_secs(2);
/// How long what a program wrote before it exited gets to reach `claude`.
const OUTPUT_GRACE: Duration = Duration::from_secs(1);
/// The longest line of a program's stderr that goes to the log as one.
const MAX_LOG_LINE: u64 = 4096;

/// What [`HostedPrograms::start_recorded`] calls with a program's process
/// group, the pid of its leader. The value it returns is dropped once the
/// program has been reaped.
pub type OnStarted = Arc<dyn Fn(u32) -> Box<dyn Send + Sync> + Send + Sync>;

/// A program on this computer that a Connector runs: the stdio MCP server
/// Claude Code would otherwise start inside the sandbox.
#[derive(Clone, PartialEq, Eq)]
pub struct HostedProgram {
    /// The Connector's name, as Claude Code knows the server.
    pub name: String,
    /// The program, found on the `PATH` it runs with if it isn't a path.
    pub command: String,
    /// Its arguments.
    pub args: Vec<String>,
    /// Variables set for it on top of the rest.
    pub env: Vec<(String, String)>,
}

impl fmt::Debug for HostedProgram {
    /// Leaves the variables' values out: they can hold an API key.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let variables: Vec<&str> = self.env.iter().map(|(name, _)| name.as_str()).collect();
        formatter
            .debug_struct("HostedProgram")
            .field("name", &self.name)
            .field("command", &self.command)
            .field("args", &self.args)
            .field("env", &variables)
            .finish()
    }
}

/// Programs on this computer the daemon runs for one Task's `claude`.
/// Dropping it stops listening and kills every program it started, with
/// everything they started.
pub struct HostedPrograms {
    port: u16,
    shared: Arc<Shared>,
    acceptor: JoinHandle<()>,
}

impl fmt::Debug for HostedPrograms {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = self
            .shared
            .programs
            .iter()
            .map(|hosted| hosted.program.name.as_str())
            .collect();
        formatter
            .debug_struct("HostedPrograms")
            .field("port", &self.port)
            .field("programs", &names)
            .finish_non_exhaustive()
    }
}

/// What every connection needs.
struct Shared {
    programs: Vec<Hosted>,
    environment: Vec<(OsString, OsString)>,
    working_directory: PathBuf,
    running: Arc<Running>,
    /// Told of every program's group, if anyone keeps track.
    on_started: Option<OnStarted>,
}

/// A program and the token that starts it.
struct Hosted {
    program: HostedProgram,
    token: String,
}

impl HostedPrograms {
    /// Listens on a free port on 127.0.0.1. Each program runs, when its pipe
    /// connects with its token, in `working_directory`, with the daemon's
    /// own environment, `environment` set over it (the login shell's PATH),
    /// none of the AppImage runtime's variables
    /// ([`ensemblr_base::appimage::LEAKED`]), and the program's own `env`
    /// over that.
    ///
    /// # Errors
    ///
    /// When it can't listen, or can't get random bytes for the tokens.
    pub async fn start(
        programs: Vec<HostedProgram>,
        environment: Vec<(OsString, OsString)>,
        working_directory: PathBuf,
    ) -> io::Result<Self> {
        Self::start_with(programs, environment, working_directory, None).await
    }

    /// [`HostedPrograms::start`], calling `on_started` with the process
    /// group of every program it starts, so a daemon that dies without
    /// killing them can't leave them running for good. What it returns is
    /// held until the program is reaped.
    ///
    /// # Errors
    ///
    /// As [`HostedPrograms::start`].
    pub async fn start_recorded(
        programs: Vec<HostedProgram>,
        environment: Vec<(OsString, OsString)>,
        working_directory: PathBuf,
        on_started: OnStarted,
    ) -> io::Result<Self> {
        Self::start_with(programs, environment, working_directory, Some(on_started)).await
    }

    /// What [`Self::start`] and [`Self::start_recorded`] share: listens for
    /// `programs`, giving each a token, to run each with `environment` in
    /// `working_directory` when its pipe connects. `on_started`, when set,
    /// hears the process group of each one started.
    ///
    /// # Errors
    ///
    /// As [`HostedPrograms::start`].
    async fn start_with(
        programs: Vec<HostedProgram>,
        environment: Vec<(OsString, OsString)>,
        working_directory: PathBuf,
        on_started: Option<OnStarted>,
    ) -> io::Result<Self> {
        let listener = listen().await?;
        let port = listener.local_addr()?.port();
        let programs = programs
            .into_iter()
            .map(|program| {
                Ok(Hosted {
                    program,
                    token: random_token().map_err(|error| {
                        io::Error::other(format!("couldn't get random bytes for a token: {error}"))
                    })?,
                })
            })
            .collect::<io::Result<Vec<Hosted>>>()?;
        let shared = Arc::new(Shared {
            running: Arc::new(Running::new(programs.len())),
            programs,
            environment,
            working_directory,
            on_started,
        });
        let acceptor = tokio::spawn(accept_loop(listener, Arc::clone(&shared)));
        Ok(Self {
            port,
            shared,
            acceptor,
        })
    }

    /// The port it listens on, on this machine's `127.0.0.1`. The sandbox
    /// forwards it: pass it to [`crate::Reach::with_connectors`].
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// `{"mcpServers": {<name>: {"type":"stdio","command":<the init's path
    /// inside the sandbox>,"args":["--pipe","<port>"],"env":
    /// {"CONCIERGE_PIPE_TOKEN":"<that program's token>"}}}}`, one entry per
    /// program, for the `--mcp-config` of a `claude` in `sandbox` at
    /// `level`. An entry by the same name as a server the user configured
    /// takes its place.
    #[must_use]
    pub fn mcp_config(&self, sandbox: &Sandbox, level: AccessLevel) -> Value {
        let init = sandbox.init_inside(level);
        let port = self.port.to_string();
        let servers: Map<String, Value> = self
            .shared
            .programs
            .iter()
            .map(|hosted| {
                let server = json!({
                    "type": "stdio",
                    "command": init,
                    "args": ["--pipe", port],
                    "env": { TOKEN_VARIABLE: hosted.token },
                });
                (hosted.program.name.clone(), server)
            })
            .collect();
        json!({ "mcpServers": servers })
    }
}

impl Drop for HostedPrograms {
    fn drop(&mut self) {
        self.shared.running.close();
        self.acceptor.abort();
    }
}

/// Listens on a free port of `127.0.0.1`, never the proxy's: the sandbox
/// holds that one itself.
async fn listen() -> io::Result<TcpListener> {
    let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    if first.local_addr()?.port() != PROXY_PORT {
        return Ok(first);
    }
    // While the first is held, the second gets another port.
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await
}

/// A per-launch credential: [`TOKEN_BYTES`] random bytes, in hex.
///
/// # Errors
///
/// When the system gives no random bytes.
pub fn random_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0_u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes)?;
    Ok(hex::encode(&bytes))
}

/// Accepts connections until aborted. The `JoinSet` owns every connection,
/// so aborting this loop ends them all and drops their programs.
async fn accept_loop(listener: TcpListener, shared: Arc<Shared>) {
    let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    // Past the cap a connection is dropped unanswered.
                    if let Ok(permit) = Arc::clone(&permits).try_acquire_owned() {
                        connections.spawn(serve(stream, Arc::clone(&shared), permit));
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "Connectors' programs couldn't accept a connection");
                    sleep(ACCEPT_BACKOFF).await;
                }
            },
            Some(_) = connections.join_next() => {}
        }
    }
}

/// Serves one connection, holding its `permit` until it ends: starts the
/// program whose token it sends and splices the two together. The record
/// [`register`] makes is held until the program is reaped.
///
/// The program's group is recorded before the first await after the spawn:
/// an abort there drops the instance, which kills the whole group, where
/// dropping the child would kill only its leader. A group the closed
/// programs refuse is killed at once, and dropping the instance kills the
/// group while its leader is unreaped, if the program didn't exit by itself.
/// Shutting the connection down fails when the other side is gone already,
/// which is fine.
///
/// # Arguments
///
/// * `stream` - the connection.
/// * `shared` - the programs and what they start with.
/// * `permit` - its place among the connections.
async fn serve(stream: TcpStream, shared: Arc<Shared>, permit: OwnedSemaphorePermit) {
    let (read, mut writer) = stream.into_split();
    let mut reader = BufReader::new(read);
    let Some(index) = authenticate(&mut reader, &shared.programs).await else {
        return;
    };
    let Some(hosted) = shared.programs.get(index) else {
        return;
    };
    let name = &hosted.program.name;
    shared.running.stop(index);
    let spawned = spawn(
        &hosted.program,
        &shared.environment,
        &shared.working_directory,
    );
    let mut child = match spawned {
        Ok(child) => child,
        Err(error) => {
            tracing::warn!(connector = %name, %error, "couldn't start a Connector's program");
            return;
        }
    };
    if let Some(stderr) = child.stderr.take() {
        tokio::spawn(log_stderr(name.clone(), stderr));
    }
    let group = group_of(&child);
    let instance = group.and_then(|group| shared.running.register(index, group));
    if let (None, Some(group)) = (&instance, group) {
        kill(group);
    }
    let _registration = register(shared.on_started.clone(), child.id()).await;
    if instance.is_some() {
        splice(&mut reader, &mut writer, &mut child).await;
    }
    drop(instance);
    if let Err(error) = child.start_kill()
        && error.kind() != io::ErrorKind::InvalidInput
    {
        tracing::debug!(connector = %name, %error, "couldn't kill a Connector's program");
    }
    if let Err(error) = child.wait().await {
        tracing::debug!(connector = %name, %error, "couldn't reap a Connector's program");
    }
    let _ = writer.shutdown().await;
    drop(permit);
}

/// The index of the program whose token the connection sends as its first
/// line, within [`TOKEN_TIMEOUT`] and [`MAX_TOKEN_LINE`]; `None` for
/// anything else.
async fn authenticate(reader: &mut BufReader<OwnedReadHalf>, programs: &[Hosted]) -> Option<usize> {
    let mut line = Vec::with_capacity(80);
    let mut limited = (&mut *reader).take(MAX_TOKEN_LINE);
    timeout(TOKEN_TIMEOUT, limited.read_until(b'\n', &mut line))
        .await
        .ok()?
        .ok()?;
    let token = line.strip_suffix(b"\n")?;
    matching(token.strip_suffix(b"\r").unwrap_or(token), programs)
}

/// The index of the program whose token `token` is. Every token is
/// compared in full, in constant time, so the time taken tells nothing
/// about any of them.
fn matching(token: &[u8], programs: &[Hosted]) -> Option<usize> {
    let mut found = None;
    for (index, hosted) in programs.iter().enumerate() {
        if bool::from(hosted.token.as_bytes().ct_eq(token)) {
            found = Some(index);
        }
    }
    found
}

/// Starts `program` in `working_directory`, its stdio piped, in a process
/// group of its own, so killing that kills what it started too. It gets
/// `environment` over this process's, none of the AppImage runtime's
/// variables, and its own `env` on top of that.
///
/// # Errors
///
/// When the program can't be started.
fn spawn(
    program: &HostedProgram,
    environment: &[(OsString, OsString)],
    working_directory: &Path,
) -> io::Result<Child> {
    let mut command = Command::new(&program.command);
    command
        .args(&program.args)
        .envs(environment.iter().map(|(name, value)| (name, value)));
    ensemblr_base::appimage::scrub(command.as_std_mut());
    command
        .envs(program.env.iter().map(|(name, value)| (name, value)))
        .current_dir(working_directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true)
        .spawn()
}

/// Calls `on_started` with `pid`, off the async threads: what it does may
/// write a file. What it returns is held until the caller drops it.
async fn register(on_started: Option<OnStarted>, pid: Option<u32>) -> Option<Box<dyn Send + Sync>> {
    let (on_started, pid) = on_started.zip(pid)?;
    match tokio::task::spawn_blocking(move || on_started(pid)).await {
        Ok(held) => Some(held),
        Err(error) => {
            tracing::warn!(%error, "couldn't record a Connector's process group");
            None
        }
    }
}

/// The process group `child` leads, while it's unreaped.
fn group_of(child: &Child) -> Option<Pid> {
    child
        .id()
        .and_then(|pid| i32::try_from(pid).ok())
        .filter(|&pid| pid > 1)
        .and_then(Pid::from_raw)
}

/// Copies the connection to the program's stdin and its stdout to the
/// connection. Returns when the program closes its stdout, when it exits, or
/// [`EXIT_GRACE`] after the connection's end, whichever comes first.
async fn splice(
    reader: &mut BufReader<OwnedReadHalf>,
    writer: &mut OwnedWriteHalf,
    child: &mut Child,
) {
    let (Some(mut stdin), Some(mut stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return;
    };
    let inbound = async move {
        // A reset ends a connection as often as a clean end does.
        let _ = tokio::io::copy(reader, &mut stdin).await;
        // The end of its input.
        drop(stdin);
        sleep(EXIT_GRACE).await;
    };
    let outbound = async {
        let _ = tokio::io::copy(&mut stdout, writer).await;
    };
    tokio::pin!(outbound);
    tokio::select! {
        () = &mut outbound => {}
        () = inbound => {}
        _ = child.wait() => {
            let _ = timeout(OUTPUT_GRACE, &mut outbound).await;
        }
    }
}

/// Puts each line the program writes to stderr in the log, under the
/// Connector's name, until it closes.
async fn log_stderr(name: String, stderr: ChildStderr) {
    let mut reader = BufReader::new(stderr);
    let mut line = Vec::new();
    loop {
        line.clear();
        match (&mut reader)
            .take(MAX_LOG_LINE)
            .read_until(b'\n', &mut line)
            .await
        {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                tracing::debug!(connector = %name, line = %text.trim_end(), "a Connector's program wrote");
            }
        }
    }
}

/// The process group each program runs in, if it runs.
struct Running(Mutex<State>);

struct State {
    /// Whether the programs were dropped: nothing may start any more.
    closed: bool,
    /// The id the next instance gets.
    next: u64,
    /// Each program's instance and its group.
    groups: Vec<Option<(u64, Pid)>>,
}

/// One running instance of a program. Dropping it kills its group, unless
/// another instance took its place.
struct Instance {
    running: Arc<Running>,
    index: usize,
    id: u64,
}

impl Running {
    fn new(programs: usize) -> Self {
        Self(Mutex::new(State {
            closed: false,
            next: 0,
            groups: vec![None; programs],
        }))
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Kills what runs of program `index`, before a new instance starts.
    fn stop(&self, index: usize) {
        let old = self.state().groups.get_mut(index).and_then(Option::take);
        if let Some((_, group)) = old {
            kill(group);
        }
    }

    /// Records `group` as program `index`'s instance, killing one that
    /// started meanwhile. `None` once closed: the caller kills its own.
    fn register(self: &Arc<Self>, index: usize, group: Pid) -> Option<Instance> {
        let mut state = self.state();
        if state.closed {
            return None;
        }
        let id = state.next;
        state.next += 1;
        let old = state.groups.get_mut(index)?.replace((id, group));
        drop(state);
        if let Some((_, group)) = old {
            kill(group);
        }
        Some(Instance {
            running: Arc::clone(self),
            index,
            id,
        })
    }

    /// Kills instance `id` of program `index`, if it's still that program's.
    fn release(&self, index: usize, id: u64) {
        let mut state = self.state();
        let Some(slot) = state.groups.get_mut(index) else {
            return;
        };
        if let Some((own, group)) = *slot
            && own == id
        {
            *slot = None;
            drop(state);
            kill(group);
        }
    }

    /// Kills every program and lets none start again.
    fn close(&self) {
        let groups: Vec<Pid> = {
            let mut state = self.state();
            state.closed = true;
            state
                .groups
                .iter_mut()
                .filter_map(|slot| slot.take().map(|(_, group)| group))
                .collect()
        };
        for group in groups {
            kill(group);
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.running.release(self.index, self.id);
    }
}

fn kill(group: Pid) {
    if let Err(error) = kill_process_group(group, Signal::KILL)
        && error != rustix::io::Errno::SRCH
    {
        tracing::debug!(%error, "couldn't kill a Connector's program");
    }
}

#[cfg(test)]
mod tests {
    use super::{Hosted, HostedProgram, matching, random_token};

    fn hosted(name: &str, token: &str) -> Hosted {
        Hosted {
            program: HostedProgram {
                name: name.to_owned(),
                command: "cat".to_owned(),
                args: Vec::new(),
                env: vec![("API_KEY".to_owned(), "secret".to_owned())],
            },
            token: token.to_owned(),
        }
    }

    #[test]
    fn a_token_picks_its_own_program_and_nothing_else_picks_any() {
        let programs = [hosted("mail", "aaaa"), hosted("notes", "bbbb")];

        assert_eq!(matching(b"aaaa", &programs), Some(0));
        assert_eq!(matching(b"bbbb", &programs), Some(1));
        for wrong in [&b"aaa"[..], b"aaaaa", b"", b"AAAA"] {
            assert_eq!(matching(wrong, &programs), None, "{wrong:?}");
        }
    }

    #[test]
    fn tokens_are_64_hex_digits_and_differ() {
        let (first, second) = (random_token().unwrap(), random_token().unwrap());

        assert_eq!(first.len(), 64);
        assert!(first.chars().all(|digit| digit.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }

    #[test]
    fn a_programs_debug_leaves_its_variables_values_out() {
        let shown = format!("{:?}", hosted("mail", "aaaa").program);

        assert!(shown.contains("API_KEY"), "{shown}");
        assert!(!shown.contains("secret"), "{shown}");
    }
}
