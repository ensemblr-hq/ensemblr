//! The tools a Task's agent starts other agents with, on any Harness
//! (ADR 0326).
//!
//! - The daemon serves them as one MCP server on the loopback ([`server`]),
//!   which a Harness in a sandbox reaches through its forwarded port.
//! - Each Harness a Task starts gets a token of its own ([`Registration`]),
//!   known to the [`Hub`] while that Harness runs. It reaches the Task it was
//!   made for and no other.
//! - A call to a tool becomes an [`Ask`] ([`tools`]) that the Task's actor
//!   answers: it owns the agents (`task::actor::agents`).
//! - An agent started this way gets neither the server nor its Harness's own
//!   Subagents, so agents are one level deep and each has a row in the Task.

mod server;
mod tools;

use std::collections::HashMap;
use std::fmt;
use std::net::{Ipv4Addr, TcpListener};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use concierge_core::{AccessLevel, Harness, Task};
use concierge_protocol::AgentSettings;
use ensemblr_bridge::ops::EnsemblrProject;
use ensemblr_harness::SpawnSettings;
use ensemblr_sandbox::random_token;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::connectors::Plan;
use crate::connectors::loopback::{self, Loopback};
use crate::task::AgentLine;

/// The name every Harness knows the server by, which its tools' names carry.
pub(crate) const SERVER_NAME: &str = "concierge-agents";

/// The tool that starts an agent.
pub(crate) const START_TOOL: &str = "start_agent";

/// The tool that writes to an agent, and sets one that ended to work again.
pub(crate) const SEND_TOOL: &str = "send_to_agent";

/// Whether `name` is a tool of the server.
pub(crate) fn is_tool(name: &str) -> bool {
    tools::NAMES.contains(&name)
}

/// The variable that holds a launch's token.
const TOKEN_VARIABLE: &str = "CONCIERGE_AGENTS_TOKEN";

/// What the agent in a Task asks for through the tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Which Harnesses and models it can start agents on.
    Harnesses,
    /// An agent for a piece of work.
    Start(Brief),
    /// A message for an agent it started.
    Send {
        /// The agent's id.
        agent: String,
        /// What it says.
        message: String,
    },
    /// The answers of agents, once one of them has one.
    Wait {
        /// The agents' ids; every one at work when empty.
        agents: Vec<String>,
    },
    /// An agent to stop.
    Stop {
        /// The agent's id.
        agent: String,
    },
}

/// What an agent is started with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Brief {
    /// The Harness to run it on, or `None` for the Task's own.
    pub(crate) harness: Option<Harness>,
    /// The model, or `None` for the Harness's default.
    pub(crate) model: Option<String>,
    /// A few words on the work, for its row.
    pub(crate) description: String,
    /// The work itself.
    pub(crate) prompt: String,
}

/// A call to a tool on its way to the Task's actor.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Call {
    /// What it asks for.
    pub(crate) ask: Ask,
    /// The arguments as the Harness sent them, which tell its call in the
    /// Task's history from another.
    pub(crate) arguments: serde_json::Value,
    /// Whether the history's call must have these very arguments. Without it
    /// the oldest call of the same tool that started nothing yet will do.
    pub(crate) exact: bool,
}

/// What a tool call is answered with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    /// What the tool says.
    Said(String),
    /// Why it did nothing, which the agent reads as the tool's error.
    Refused(String),
    /// The Harness's events don't show the call yet, so what it starts would
    /// have no row. Nothing was done.
    Unseen,
}

/// Which launches may use the tools, and the settings they follow.
pub(crate) struct Hub {
    /// The port the server listens on, once it does.
    port: OnceLock<u16>,
    /// The Task each launch's token reaches, once its actor runs.
    launches: Mutex<HashMap<String, Arc<OnceLock<AgentLine>>>>,
    /// How many launches got a token, which numbers the next one.
    registered: AtomicU64,
    settings: watch::Sender<AgentSettings>,
}

impl fmt::Debug for Hub {
    /// Writes the hub to `f` without its tokens.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Hub")
            .field("port", &self.port)
            .field("settings", &*self.settings.borrow())
            .finish_non_exhaustive()
    }
}

impl Hub {
    /// A hub that follows `settings` and serves nobody until it
    /// [listens](Self::listen). Returns it.
    pub(crate) fn new(settings: AgentSettings) -> Self {
        Self {
            port: OnceLock::new(),
            launches: Mutex::default(),
            registered: AtomicU64::new(0),
            settings: watch::Sender::new(settings),
        }
    }

    /// Returns the settings now.
    pub(crate) fn settings(&self) -> AgentSettings {
        *self.settings.borrow()
    }

    /// Makes `settings` the ones every Task follows from its next turn.
    pub(crate) fn set_settings(&self, settings: AgentSettings) {
        self.settings.send_replace(settings);
    }

    /// Takes a free port on the loopback for the server. Returns its
    /// listener for [`spawn`], or `None`, logged, when there is none: Tasks
    /// then start without the tools.
    pub(crate) fn listen(&self) -> Option<TcpListener> {
        let bound = bind().and_then(|listener| {
            listener.set_nonblocking(true)?;
            Ok((listener.local_addr()?.port(), listener))
        });
        match bound {
            Ok((port, listener)) => self.port.set(port).is_ok().then_some(listener),
            Err(error) => {
                tracing::warn!(%error, "couldn't listen for the agents' tools; Tasks start without them");
                None
            }
        }
    }

    /// Makes a token for one launch. Returns it, or `None` while the server
    /// doesn't listen or the system gives no random bytes.
    pub(crate) fn register(self: &Arc<Self>) -> Option<Registration> {
        let port = *self.port.get()?;
        let token = random_token()
            .inspect_err(|error| {
                tracing::warn!(%error, "no random bytes for a token; the Task starts without the agents' tools");
            })
            .ok()?;
        let line = Arc::default();
        self.launches().insert(token.clone(), Arc::clone(&line));
        Some(Registration {
            hub: Arc::clone(self),
            launch: self.registered.fetch_add(1, Ordering::Relaxed),
            port,
            token,
            line,
        })
    }

    /// The Task `token` reaches: `None` for a token no running launch has,
    /// and an empty line until its actor runs.
    fn line(&self, token: &str) -> Option<Arc<OnceLock<AgentLine>>> {
        self.launches().get(token).cloned()
    }

    /// The launches, also after a thread panicked holding them.
    fn launches(&self) -> MutexGuard<'_, HashMap<String, Arc<OnceLock<AgentLine>>>> {
        self.launches.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Binds a free port of `127.0.0.1`, never the sandbox proxy's, which every
/// sandbox holds itself. Returns the listener.
///
/// # Errors
///
/// When the system has no port to give.
fn bind() -> std::io::Result<TcpListener> {
    let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    if first.local_addr()?.port() != ensemblr_sandbox::PROXY_PORT {
        return Ok(first);
    }
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
}

/// Serves `hub`'s tools on `listener` until `stopping`. Returns the server's
/// task, or `None` without a listener.
pub(crate) fn spawn(
    hub: &Arc<Hub>,
    listener: Option<TcpListener>,
    stopping: watch::Receiver<bool>,
) -> Option<JoinHandle<()>> {
    Some(tokio::spawn(server::serve(
        listener?,
        Arc::clone(hub),
        stopping,
    )))
}

/// One launch's token for the tools. The hub forgets it once this is
/// dropped, which has to happen after that Harness stopped.
pub(crate) struct Registration {
    hub: Arc<Hub>,
    /// This launch's number, which no other has.
    launch: u64,
    port: u16,
    token: String,
    line: Arc<OnceLock<AgentLine>>,
}

impl fmt::Debug for Registration {
    /// Writes the registration to `f` without its token.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registration")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.hub.launches().remove(&self.token);
    }
}

impl Registration {
    /// Returns the launch's number, which the calls made with its token carry.
    pub(crate) const fn launch(&self) -> u64 {
        self.launch
    }

    /// Sends the calls made with this token to the actor behind `line`.
    pub(crate) fn connect(&self, line: AgentLine) {
        let _connected_already = self.line.set(line);
    }

    /// Gives the Harness that `settings` start for `task` the server: its
    /// entry and its variables, and below Full access the port that `plan`
    /// lets through the sandbox.
    pub(crate) fn attach(&self, task: &Task, plan: &mut Plan, settings: &mut SpawnSettings) {
        if task.access().level() != AccessLevel::FullAccess && !plan.ports.contains(&self.port) {
            plan.ports.push(self.port);
        }
        self.configure(task.harness(), settings);
    }

    /// Adds the server's entry and variables to the `settings` of a Harness
    /// on `harness` that runs in no sandbox.
    pub(crate) fn configure(&self, harness: Harness, settings: &mut SpawnSettings) {
        let server = Loopback {
            name: SERVER_NAME,
            mcp_url: &format!("http://127.0.0.1:{}/mcp", self.port),
            variable: TOKEN_VARIABLE,
            token: &self.token,
        };
        let (config, environment) = loopback::entry(harness, server);
        settings.mcp_configs.push(config);
        settings.environment.extend(environment);
    }
}

/// What a running Harness was started with for starting agents.
#[derive(Debug, Clone, Default)]
pub(crate) struct Launched {
    /// The settings it was started with, which hold until it starts again.
    pub(crate) settings: AgentSettings,
    /// Its token, when it has the tools. Shared, as a warm spare's
    /// reservation holds it beside the process.
    pub(crate) registration: Option<Arc<Registration>>,
    /// The linked Ensemblr Projects it reaches, which its agents read and never
    /// write either (ADR 0187).
    pub(crate) projects: Vec<EnsemblrProject>,
}

impl Launched {
    /// Whether a Harness on `harness` started with `now` would start
    /// differently from this one: with other Subagents of its own, or told
    /// something else about the Harnesses it can use.
    pub(crate) fn is_outdated(&self, harness: Harness, now: AgentSettings) -> bool {
        self.settings.cross_harness != now.cross_harness
            || self.settings.native.of(harness) != now.native.of(harness)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use concierge_core::{Access, AccessLevel, ApprovalMode, Harness, SessionId, Task, TaskId};
    use concierge_protocol::{AgentSettings, NativeSubagents};
    use ensemblr_harness::SpawnSettings;
    use uuid::Uuid;

    use super::{Hub, Launched, SERVER_NAME};
    use crate::connectors::Plan;

    /// A Task on `harness` at `level`.
    fn task(harness: Harness, level: AccessLevel) -> Task {
        Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            SessionId::from_uuid(Uuid::from_u128(2)),
            Access::new(level),
            ApprovalMode::Ask,
        )
        .with_harness(harness)
    }

    #[test]
    fn a_hub_that_listens_nowhere_gives_no_token() {
        let hub = Arc::new(Hub::new(AgentSettings::default()));

        assert!(hub.register().is_none());
    }

    #[test]
    fn a_token_is_known_while_its_launch_holds_it_and_stays_out_of_logs() {
        let hub = Arc::new(Hub::new(AgentSettings::default()));
        let _listener = hub.listen().unwrap();
        let registration = hub.register().unwrap();
        let other = hub.register().unwrap();
        let token = registration.token.clone();

        assert_ne!(token, other.token);
        assert!(hub.line(&token).is_some());
        assert!(!format!("{registration:?}{hub:?}").contains(&token));
        drop(registration);
        assert!(hub.line(&token).is_none());
        assert!(hub.line(&other.token).is_some());
    }

    #[test]
    fn only_a_sandboxed_harness_needs_the_port_let_through() {
        let hub = Arc::new(Hub::new(AgentSettings::default()));
        let _listener = hub.listen().unwrap();
        let registration = hub.register().unwrap();
        for harness in Harness::ALL {
            for level in [
                AccessLevel::Sandboxed,
                AccessLevel::FolderAccess,
                AccessLevel::HomeAccess,
                AccessLevel::FullAccess,
            ] {
                let mut plan = Plan::default();
                let mut settings = SpawnSettings::new("/home/ada");

                registration.attach(&task(harness, level), &mut plan, &mut settings);

                let let_through = plan.ports == [registration.port];
                assert_eq!(let_through, level != AccessLevel::FullAccess, "{level}");
                assert!(settings.mcp_configs[0].contains(SERVER_NAME), "{harness}");
            }
        }
    }

    #[test]
    fn a_harness_is_outdated_by_a_change_it_would_start_with() {
        let on = AgentSettings::default();
        let started = Launched {
            settings: on,
            registration: None,
            projects: Vec::new(),
        };
        let codex_off = AgentSettings {
            native: NativeSubagents::default().with(Harness::Codex, false),
            ..on
        };
        let own_only = AgentSettings {
            cross_harness: false,
            ..on
        };

        assert!(!started.is_outdated(Harness::ClaudeCode, on));
        assert!(started.is_outdated(Harness::Codex, codex_off));
        assert!(!started.is_outdated(Harness::ClaudeCode, codex_off));
        assert!(!started.is_outdated(Harness::Pi, codex_off));
        for harness in Harness::ALL {
            assert!(started.is_outdated(harness, own_only), "{harness}");
        }
    }
}
