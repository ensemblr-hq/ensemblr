//! What a daemon starts with.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use concierge_computer_use::{Backend, KillSwitch};
use concierge_protocol::LogSink;
use ensemblr_claude::Cli;
use ensemblr_codex::Codex;
use ensemblr_muse::Muse;
use ensemblr_pi::Pi;
use ensemblr_sandbox::{Sandbox, Unavailable};
use tokio::sync::broadcast;

use crate::automation::{Clock, PowerEvent, SystemClock};
use crate::notify::{Notifier, SilentNotifier};

/// Where the daemon keeps its socket, history, Project directories and
/// Scratch, and what it runs.
#[derive(Clone)]
pub struct Config {
    /// The socket clients connect to. Its directory is made private to the
    /// user; every sandbox's session directory goes in it too.
    pub socket: PathBuf,
    /// The data directory, which must exist: the history database is
    /// `concierge.db` in it, every Project's directory is under `projects/`
    /// and every Task's Scratch under `scratch/`.
    pub data: PathBuf,
    /// The user's home directory: where a Task outside any Project runs at
    /// Home and Full access.
    pub home: PathBuf,
    /// The user's `claude`, or `None` when it couldn't be found. Every Task
    /// then fails to start with a message that says so.
    pub cli: Option<Cli>,
    /// The user's `codex`, or `None` when it couldn't be found. Codex
    /// Tasks are then read-only here (ADR 0087). [`Config::new`] starts
    /// without one; [`Config::with_codex`] sets it.
    pub codex: Option<Codex>,
    /// The user's `muse`, or `None` when it couldn't be found. Muse Tasks are
    /// read-only without one; [`Config::with_muse`] sets it.
    pub muse: Option<Muse>,
    /// The user's `pi`, or `None` when it couldn't be found. Pi Tasks are
    /// then read-only here (ADR 0089). [`Config::new`] starts without one;
    /// [`Config::with_pi`] sets it.
    pub pi: Option<Pi>,
    /// How the daemon looks for `claude` again when it started without
    /// one. Finding it restarts the daemon (ADR 0050).
    pub claude_search: ClaudeSearch,
    /// Where an Install runs (ADR 0199).
    pub installs: InstallSetting,
    /// What raises a notification for a permission request nobody is
    /// watching.
    pub notifier: Arc<dyn Notifier>,
    /// The sandbox Tasks below Full access run in, or why there's none. A
    /// Task below Full access then fails to start with that reason, which
    /// says what to change.
    pub sandbox: Result<Sandbox, Unavailable>,
    /// The user's sandbox settings, `sandbox.json`, read each time a
    /// sandbox is prepared. `None` means the defaults.
    pub sandbox_settings: Option<PathBuf>,
    /// The localhost port of the webhook server, which the URL of every
    /// Automation with a webhook Trigger points at. 0 picks a free port,
    /// which [`Daemon::webhook_address`](crate::Daemon::webhook_address)
    /// then tells.
    pub webhook_port: u16,
    /// Where the trigger engine reads the time, the login and power events
    /// from.
    pub triggers: Triggers,
    /// What Computer use runs with.
    pub computer_use: ComputerUseSetup,
    /// Whether the daemon keeps a `claude` started for the next Chat.
    pub warm_spare: WarmSpareSetup,
    /// Whether the daemon starts short-lived `claude`s that only report
    /// their MCP servers, to keep the catalog of Connectors fresh
    /// (ADR 0056). [`Config::new`] leaves it off, so a daemon nothing asked
    /// to probe starts a `claude` only when a Task needs it.
    pub catalog_probe: bool,
    /// Whether the daemon starts a short-lived `codex` and `pi`, when it
    /// has them, that only list their models, so the composer offers them
    /// before a Task on either sends its first message. [`Config::new`]
    /// leaves it off, so a daemon nothing asked to probe starts neither
    /// until a Task needs it.
    pub model_probe: bool,
    /// How often `model_probe` lists Codex's and Muse Code's models again, and
    /// Claude Code's when no warm spare did (ADR 0327), which tests shorten.
    pub relist_every: Duration,
    /// How often a turn renews its lease on the Sync server (ADR 0077).
    /// `None` is the 30 seconds the server expects; tests that wait for a
    /// renewal to find the lease lost use a shorter wait.
    pub turn_renewal: Option<Duration>,
    /// How often a message held for another Machine's turn asks the server
    /// again whether that turn is over. `None` is 30 seconds.
    pub held_retry: Option<Duration>,
    /// How long a Chat's Harness runs with nothing to do before it stops;
    /// the next message resumes its session (ADR 0168). `None` is ten
    /// minutes; tests use a shorter wait.
    pub chat_idle: Option<Duration>,
    /// How long a call the hook holds for the user waits before the daemon
    /// refuses it. `None`, or longer than
    /// [`TOOL_GATE_HOLD`](ensemblr_harness::TOOL_GATE_HOLD), is that; tests
    /// use a shorter wait.
    pub tool_gate_hold: Option<Duration>,
    /// Where the daemon's log goes, which its diagnostics report. The
    /// library doesn't set logging up; the binary does and says where.
    pub log: LogSink,
    /// The command that runs the terminal client, `concierge`, which a
    /// Task at Full access is told to drive Concierge with: `concierge`
    /// when the login shell's `PATH` finds this daemon's own, its full
    /// path otherwise. `None` tells no Task about it (ADR 0036).
    pub terminal_client: Option<PathBuf>,
    /// The `PATH` the user's login shell gave the Harness the daemon found:
    /// the sandbox shows its directories, Hosted programs run with it
    /// (ADR 0013, ADR 0200). `None` takes it from `cli`, as before.
    pub login_path: Option<OsString>,
    /// The user's home trash, `$XDG_DATA_HOME/Trash`, which Storage moves
    /// files to (ADR 0051). `None` means `.local/share/Trash` in `home` on
    /// Linux and Finder's `.Trash` in `home` on macOS.
    pub trash: Option<PathBuf>,
    /// Ensemblr's control file, which the Ensemblr Connector reads and
    /// watches (ADR 0112, ADR 0124). `None`, as [`Config::new`] leaves it,
    /// turns the Connector's link off: no Task gets Ensemblr's server and
    /// no message from Ensemblr is taken, so a daemon in a test never
    /// reaches the Ensemblr of the machine it runs on.
    pub ensemblr: Option<PathBuf>,
    /// Release Ensemblr's data directory: while neither it nor the control
    /// file is there, Ensemblr isn't installed and the apps show no part of
    /// the Bridge. `None`, as [`Config::new`] leaves it, counts as
    /// installed, as a control file named by hand does.
    pub ensemblr_data_dir: Option<PathBuf>,
    /// Release Ensemblr's root before its control file names one. No Task
    /// writes Ensemblr's root while Ensemblr is installed: every change to a
    /// Workspace goes through Ensemblr's agents. `None`, as [`Config::new`]
    /// leaves it, keeps only a root a control file names.
    pub ensemblr_root: Option<PathBuf>,
    /// How often an attached Harness renews its Ensemblr Task token.
    /// `None` is 30 seconds; tests use a shorter interval.
    pub ensemblr_renewal: Option<Duration>,
    /// How long a starting Task waits for Ensemblr's Shared memory: a
    /// second without one. Tests change it.
    pub ensemblr_memory_wait: Option<Duration>,
}

/// How a daemon that started without `claude` looks for it again, each
/// time a client checks (ADR 0050).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ClaudeSearch {
    /// It doesn't. [`Config::new`] starts here, so a daemon in a test never
    /// finds the `claude` of the machine it runs on.
    #[default]
    Off,
    /// The way the binary looked at start: the login shell's `PATH`, then
    /// where the installers put it (ADR 0013).
    LoginShell,
    /// At this path alone, once an executable is there.
    At(PathBuf),
}

/// Where the daemon runs an Install (ADR 0199).
#[derive(Debug, Clone, Default)]
pub enum InstallSetting {
    /// The user's own home, `PATH` and Homebrew, on macOS. Elsewhere the
    /// daemon installs nothing. [`Config::new`] starts here.
    #[default]
    System,
    /// Here, with the program `curl` and the `brew` this names: for a test,
    /// which runs fake programs in a temp home on any platform.
    Fixed(ensemblr_harness::InstallContext),
}

/// How long a warm spare lives before it is replaced, so an idle `claude`
/// isn't kept for days. Each replacement starts the user's MCP servers and
/// runs their `SessionStart` hooks again, so it isn't short (ADR 0023).
const DEFAULT_SPARE_MAX_AGE: Duration = Duration::from_hours(4);

/// How often the models of Claude Code, Codex and Muse Code are listed again
/// (ADR 0327): as often as the warm spare, which lists Claude Code's, is
/// replaced.
const RELIST_EVERY: Duration = DEFAULT_SPARE_MAX_AGE;

/// How often the daemon checks that the warm spare still runs.
const DEFAULT_SPARE_CHECK: Duration = Duration::from_secs(10);

/// How long a Chat that took the warm spare keeps its `claude` without a
/// first message, so a Chat opened and abandoned doesn't hold a process.
const DEFAULT_SPARE_UNUSED: Duration = Duration::from_mins(5);

/// How long a Chat's Harness runs with nothing to do before it stops, so
/// every Task the user wrote to doesn't hold a process until the daemon
/// stops. Long enough that a reply within a few minutes skips the restart
/// (ADR 0168).
pub(crate) const CHAT_IDLE: Duration = Duration::from_mins(10);

/// How long a Run's Harness runs once its turn is over: not at all. Nobody
/// waits to write to it, and an Automation that runs often would otherwise
/// pile up processes (ADR 0168).
pub(crate) const RUN_IDLE: Duration = Duration::ZERO;

/// Whether the daemon keeps one `claude` started ahead of the next Chat
/// (ADR 0023). [`WarmSpareSetup::default`] is off, so a daemon that
/// nothing asked to keep one starts a `claude` only when a Task needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarmSpareSetup {
    /// Whether a spare is kept.
    pub enabled: bool,
    /// How long it lives before a fresh one replaces it, by the wall clock
    /// or the monotonic one, whichever says longer. A spare the machine
    /// slept through is replaced at once.
    pub max_age: Duration,
    /// How often it is checked: still running, same `claude`, not too old.
    pub check_every: Duration,
    /// How long a Chat that took the spare keeps it while it has had no
    /// message. Its `claude` then stops; the first message starts another.
    pub unused_after: Duration,
}

impl WarmSpareSetup {
    /// Keeps a spare, with the usual lifetime and check.
    #[must_use]
    pub const fn on() -> Self {
        Self {
            enabled: true,
            max_age: DEFAULT_SPARE_MAX_AGE,
            check_every: DEFAULT_SPARE_CHECK,
            unused_after: DEFAULT_SPARE_UNUSED,
        }
    }

    /// Keeps none.
    #[must_use]
    pub const fn off() -> Self {
        Self {
            enabled: false,
            ..Self::on()
        }
    }
}

impl Default for WarmSpareSetup {
    fn default() -> Self {
        Self::off()
    }
}

/// How long the user has to answer a Computer use consent prompt before
/// the turn goes without it.
const DEFAULT_CONSENT_PATIENCE: Duration = Duration::from_secs(300);

/// How long a UI has to show the Computer use overlay before Computer use
/// refuses to start (ADR 0022).
const DEFAULT_OVERLAY_PATIENCE: Duration = Duration::from_secs(3);

/// What Computer use runs with (ADR 0022). [`ComputerUseSetup::default`]
/// is this platform's backend and kill switch, without the MCP server.
#[derive(Debug, Clone)]
pub struct ComputerUseSetup {
    /// Captures the screen and injects input.
    pub backend: Arc<dyn Backend>,
    /// Ends a session whatever Claude does.
    pub kill_switch: Arc<dyn KillSwitch>,
    /// `concierge-computer-use-mcp`, which `claude` starts. `None` when it
    /// isn't installed: a Task with the Grant then gets a notice instead.
    pub mcp: Option<PathBuf>,
    /// How long a consent prompt waits for an answer. Running out denies.
    pub consent_patience: Duration,
    /// How long the daemon waits for a UI to show the overlay. Running out
    /// fails closed.
    pub overlay_patience: Duration,
}

impl Default for ComputerUseSetup {
    fn default() -> Self {
        Self {
            backend: concierge_computer_use::platform_backend(),
            kill_switch: concierge_computer_use::platform_kill_switch(),
            mcp: None,
            consent_patience: DEFAULT_CONSENT_PATIENCE,
            overlay_patience: DEFAULT_OVERLAY_PATIENCE,
        }
    }
}

/// The port the webhook server listens on unless told otherwise.
const DEFAULT_WEBHOOK_PORT: u16 = 47831;

/// How often the trigger engine checks schedules unless told otherwise.
const DEFAULT_TICK: Duration = Duration::from_secs(30);

/// What the trigger engine reads the world from. [`Triggers::default`] is
/// the real machine; tests swap parts out.
#[derive(Debug, Clone)]
pub struct Triggers {
    /// The wall clock schedules are checked against.
    pub clock: Arc<dyn Clock>,
    /// Which login this daemon runs in.
    pub login: LoginSource,
    /// Where suspend and wake come from.
    pub power: PowerSource,
    /// Whether the webhook server listens, on 127.0.0.1 and
    /// [`Config::webhook_port`].
    pub webhook: bool,
    /// How often schedules are checked against the clock. It is also how
    /// late a schedule can notice a wake the engine wasn't told about.
    pub tick: Duration,
}

impl Default for Triggers {
    fn default() -> Self {
        Self {
            clock: Arc::new(SystemClock),
            login: LoginSource::Detect,
            power: PowerSource::Detect,
            webhook: true,
            tick: DEFAULT_TICK,
        }
    }
}

/// Which login this daemon runs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginSource {
    /// Ask the system: the boot id and logind's user session.
    Detect,
    /// This token. A daemon started with a token other than the last one
    /// counts as a new login.
    Fixed(String),
}

/// Where suspend and wake come from.
#[derive(Debug, Clone)]
pub enum PowerSource {
    /// logind's `PrepareForSleep` on the system bus.
    Detect,
    /// Whatever is sent on this channel.
    Events(broadcast::Sender<PowerEvent>),
    /// Nowhere: the machine never seems to wake.
    Ignored,
}

impl Config {
    /// A configuration that raises no notifications and has no sandbox;
    /// [`Config::with_notifier`] and [`Config::with_sandbox`] set them.
    #[must_use]
    pub fn new(
        socket: impl Into<PathBuf>,
        data: impl Into<PathBuf>,
        home: impl Into<PathBuf>,
        cli: Option<Cli>,
    ) -> Self {
        Self {
            socket: socket.into(),
            data: data.into(),
            home: home.into(),
            cli,
            codex: None,
            muse: None,
            pi: None,
            claude_search: ClaudeSearch::default(),
            installs: InstallSetting::default(),
            notifier: Arc::new(SilentNotifier),
            sandbox: Err(Unavailable {
                reason: "the daemon was started without one".to_owned(),
                fix: "Tasks at Full access still run.".to_owned(),
            }),
            sandbox_settings: None,
            webhook_port: DEFAULT_WEBHOOK_PORT,
            triggers: Triggers::default(),
            computer_use: ComputerUseSetup::default(),
            warm_spare: WarmSpareSetup::default(),
            catalog_probe: false,
            model_probe: false,
            relist_every: RELIST_EVERY,
            turn_renewal: None,
            held_retry: None,
            chat_idle: None,
            tool_gate_hold: None,
            log: LogSink::Stderr,
            terminal_client: None,
            login_path: None,
            trash: None,
            ensemblr: None,
            ensemblr_data_dir: None,
            ensemblr_root: None,
            ensemblr_renewal: None,
            ensemblr_memory_wait: None,
        }
    }

    /// This configuration running Muse Code Tasks on `muse` (ADR 0324).
    #[must_use]
    pub fn with_muse(self, muse: Muse) -> Self {
        Self {
            muse: Some(muse),
            ..self
        }
    }

    /// This configuration running Codex Tasks on `codex` (ADR 0087).
    #[must_use]
    pub fn with_codex(self, codex: Codex) -> Self {
        Self {
            codex: Some(codex),
            ..self
        }
    }

    /// This configuration running Pi Tasks on `pi` (ADR 0089).
    #[must_use]
    pub fn with_pi(self, pi: Pi) -> Self {
        Self {
            pi: Some(pi),
            ..self
        }
    }

    /// This configuration moving what Storage removes to the home trash
    /// at `trash`.
    #[must_use]
    pub fn with_trash(self, trash: impl Into<PathBuf>) -> Self {
        Self {
            trash: Some(trash.into()),
            ..self
        }
    }

    /// This configuration reading Ensemblr's control file at `file`.
    #[must_use]
    pub fn with_ensemblr(self, file: impl Into<PathBuf>) -> Self {
        Self {
            ensemblr: Some(file.into()),
            ..self
        }
    }

    /// This configuration taking Ensemblr as installed only once `dir`,
    /// Release Ensemblr's data directory, or the control file is there.
    #[must_use]
    pub fn with_ensemblr_data_dir(self, dir: impl Into<PathBuf>) -> Self {
        Self {
            ensemblr_data_dir: Some(dir.into()),
            ..self
        }
    }

    /// This configuration keeping `root`, Release Ensemblr's, read only for
    /// every Task while Ensemblr is installed and names no other.
    #[must_use]
    pub fn with_ensemblr_root(self, root: impl Into<PathBuf>) -> Self {
        Self {
            ensemblr_root: Some(root.into()),
            ..self
        }
    }

    /// Where the daemon looks for Ensemblr.
    pub(crate) fn ensemblr_places(&self) -> crate::ensemblr::EnsemblrPlaces {
        crate::ensemblr::EnsemblrPlaces {
            file: self.ensemblr.clone(),
            data_dir: self.ensemblr_data_dir.clone(),
            default_root: self.ensemblr_root.clone(),
        }
    }

    /// Returns the config with `wait` as the longest a starting Task waits
    /// for Ensemblr's Shared memory.
    #[must_use]
    pub fn with_ensemblr_memory_wait(self, wait: Duration) -> Self {
        Self {
            ensemblr_memory_wait: Some(wait),
            ..self
        }
    }

    /// This configuration renewing an Ensemblr Task token every `every`,
    /// not every 30 seconds.
    #[must_use]
    pub fn with_ensemblr_renewal(self, every: Duration) -> Self {
        Self {
            ensemblr_renewal: Some(every),
            ..self
        }
    }

    /// This configuration looking for `claude` again as `search` says, when
    /// it starts without one.
    #[must_use]
    pub fn with_claude_search(self, search: ClaudeSearch) -> Self {
        Self {
            claude_search: search,
            ..self
        }
    }

    /// This configuration running Installs in `context`, with its home,
    /// `PATH`, `curl` and `brew`, wherever the daemon runs.
    #[must_use]
    pub fn with_install_context(self, context: ensemblr_harness::InstallContext) -> Self {
        Self {
            installs: InstallSetting::Fixed(context),
            ..self
        }
    }

    /// This configuration telling Tasks at Full access to drive Concierge
    /// with `command`, the terminal client.
    #[must_use]
    pub fn with_terminal_client(self, command: impl Into<PathBuf>) -> Self {
        Self {
            terminal_client: Some(command.into()),
            ..self
        }
    }

    /// This configuration with the login shell's `PATH` as the Harness the
    /// daemon found got it.
    #[must_use]
    pub fn with_login_path(self, path: Option<OsString>) -> Self {
        Self {
            login_path: path,
            ..self
        }
    }

    /// This configuration reporting that the daemon logs to `log`.
    #[must_use]
    pub fn with_log(self, log: LogSink) -> Self {
        Self { log, ..self }
    }

    /// This configuration keeping a warm spare as `setup` says.
    #[must_use]
    pub fn with_warm_spare(self, setup: WarmSpareSetup) -> Self {
        Self {
            warm_spare: setup,
            ..self
        }
    }

    /// This configuration probing Claude Code's MCP servers for the catalog
    /// of Connectors when `enabled`.
    #[must_use]
    pub fn with_catalog_probe(self, enabled: bool) -> Self {
        Self {
            catalog_probe: enabled,
            ..self
        }
    }

    /// This configuration listing Codex's and Pi's models once it starts
    /// when `enabled`.
    #[must_use]
    pub fn with_model_probe(self, enabled: bool) -> Self {
        Self {
            model_probe: enabled,
            ..self
        }
    }

    /// This configuration renewing the lease on a turn every `every`, not
    /// every 30 seconds. The server lets a lease go after 90 seconds, so
    /// `every` must stay well under that.
    #[must_use]
    pub fn with_turn_renewal(self, every: Duration) -> Self {
        Self {
            turn_renewal: Some(every),
            ..self
        }
    }

    /// This configuration having a message held for another Machine's turn
    /// ask the server again every `every`, not every 30 seconds.
    #[must_use]
    pub fn with_held_retry(self, every: Duration) -> Self {
        Self {
            held_retry: Some(every),
            ..self
        }
    }

    /// This configuration stopping a Chat's Harness after `after` with
    /// nothing to do, not after ten minutes.
    #[must_use]
    pub fn with_chat_idle(self, after: Duration) -> Self {
        Self {
            chat_idle: Some(after),
            ..self
        }
    }

    /// This configuration refusing a held call after `after`, not after
    /// [`TOOL_GATE_HOLD`](ensemblr_harness::TOOL_GATE_HOLD).
    #[must_use]
    pub fn with_tool_gate_hold(self, after: Duration) -> Self {
        Self {
            tool_gate_hold: Some(after),
            ..self
        }
    }

    /// This configuration with Computer use running as `setup` says.
    #[must_use]
    pub fn with_computer_use(self, setup: ComputerUseSetup) -> Self {
        Self {
            computer_use: setup,
            ..self
        }
    }

    /// This configuration with the trigger engine reading `triggers`.
    #[must_use]
    pub fn with_triggers(self, triggers: Triggers) -> Self {
        Self { triggers, ..self }
    }

    /// This configuration with `notifier` raising its notifications.
    #[must_use]
    pub fn with_notifier(self, notifier: Arc<dyn Notifier>) -> Self {
        Self { notifier, ..self }
    }

    /// This configuration with `sandbox` for Tasks below Full access.
    #[must_use]
    pub fn with_sandbox(self, sandbox: Result<Sandbox, Unavailable>) -> Self {
        Self { sandbox, ..self }
    }

    /// This configuration with the webhook server on `port`.
    #[must_use]
    pub fn with_webhook_port(self, port: u16) -> Self {
        Self {
            webhook_port: port,
            ..self
        }
    }

    /// This configuration reading the user's sandbox settings from `path`.
    #[must_use]
    pub fn with_sandbox_settings(self, path: impl Into<PathBuf>) -> Self {
        Self {
            sandbox_settings: Some(path.into()),
            ..self
        }
    }
}

impl fmt::Debug for Config {
    /// Writes the configuration's settings to `f`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("socket", &self.socket)
            .field("data", &self.data)
            .field("home", &self.home)
            .field("cli", &self.cli)
            .field("codex", &self.codex)
            .field("muse", &self.muse)
            .field("pi", &self.pi)
            .field("sandbox", &self.sandbox)
            .field("sandbox_settings", &self.sandbox_settings)
            .field("webhook_port", &self.webhook_port)
            .field("triggers", &self.triggers)
            .field("computer_use", &self.computer_use)
            .field("warm_spare", &self.warm_spare)
            .field("catalog_probe", &self.catalog_probe)
            .field("model_probe", &self.model_probe)
            .field("relist_every", &self.relist_every)
            .field("turn_renewal", &self.turn_renewal)
            .field("held_retry", &self.held_retry)
            .field("chat_idle", &self.chat_idle)
            .field("tool_gate_hold", &self.tool_gate_hold)
            .field("ensemblr_renewal", &self.ensemblr_renewal)
            .field("ensemblr_memory_wait", &self.ensemblr_memory_wait)
            .field("log", &self.log)
            .field("trash", &self.trash)
            .finish_non_exhaustive()
    }
}
