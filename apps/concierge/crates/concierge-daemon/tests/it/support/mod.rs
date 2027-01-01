//! A daemon on a temporary socket and database, running the fake `claude`
//! from phase 2 (`crates/ensemblr-claude/tests/support/fake-claude`), and
//! helpers to drive it through `concierge-client`.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

mod scripts;

pub(crate) use scripts::{HANDSHAKE, REPLY};

use std::fmt::Write as _;
use std::fs;
use std::future::Future;
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use concierge_client::{
    AccountEntry, Author, AutomationSpec, Client, ClientError, EnsemblrProjectInfo, Entry,
    EntryKind, FailureKind, NoticeRemedy, RunInfo, TaskEvent, TaskInfo, TaskStatus,
    TaskSubscription, TriggerSpec, TurnOutcome, Update,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, Harness as TaskHarness, MachineId, ProjectId, TaskId,
};
use concierge_daemon::{
    Clock, ComputerUseSetup, Config, Daemon, LoginSource, Notice, Notifier, PowerEvent,
    PowerSource, Triggers, WarmSpareSetup,
};
use concierge_protocol::PROTOCOL_VERSION;
use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{Hello, HelloReply};
use ensemblr_claude::Cli;
use ensemblr_codex::Codex;
use ensemblr_muse::Muse;
use ensemblr_pi::Pi;
use ensemblr_sandbox::{Sandbox, candidates};
use serde_json::Value;
use tempfile::TempDir;
use tokio::net::UnixStream;
use tokio::sync::broadcast;
use tokio::time::{sleep, timeout};

pub(crate) mod agents;
pub(crate) mod ensemblr;
pub(crate) mod server;
pub(crate) mod transcript;

const FAKE_CLAUDE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-claude/tests/support/fake-claude"
);

/// A turn that starts answering, then waits for an interrupt and obeys it.
/// Follows [`HANDSHAKE`] in a scenario.
pub(crate) const UNTIL_INTERRUPTED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// The end of [`UNTIL_INTERRUPTED`] on its own, for a turn that begins some
/// other way: waits for an interrupt and obeys it.
pub(crate) const OBEYS_THE_INTERRUPT: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// What the fake `claude` prints to refuse another account's session.
const OTHER_ACCOUNT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-claude/tests/fixtures/resume-other-account.jsonl"
);

/// The fake `muse`, whose header says what it does.
const FAKE_MUSE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-fake-harness/scripts/fake-muse"
);

/// Just enough of `codex app-server` for a Codex Task's turns; the file
/// says what it answers.
const FAKE_CODEX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/support/fake-codex");

/// The scripted `pi` both daemons' tests share: just enough of `pi --mode
/// rpc` for a Pi Task's turns; the file says what it answers.
const FAKE_PI: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../../crates/ensemblr-fake-harness/scripts/fake-pi"
);

/// Long enough that only a hang runs into it, however busy the machine: every
/// wait for something that happens shares it.
pub(crate) const PATIENCE: Duration = Duration::from_secs(120);

/// The command Tasks at Full access are told runs the terminal client.
pub(crate) const TERMINAL_CLIENT: &str = "concierge";

/// A file the fake `claude` waits for before its turn goes on, so a test
/// decides when the turn ends instead of guessing how long it takes.
pub(crate) struct Gate {
    directory: TempDir,
}

impl Gate {
    pub(crate) fn new() -> Self {
        Self {
            directory: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self) -> PathBuf {
        self.directory.path().join("open")
    }

    /// The scenario step that waits until the gate is [open](Gate::open).
    pub(crate) fn wait(&self) -> String {
        format!("run {}\n", wait_for_file(&self.path()))
    }

    /// Lets the turns that wait at the gate go on, and every later one
    /// through.
    pub(crate) fn open(&self) {
        fs::write(self.path(), "").unwrap();
    }
}

/// A shell loop that waits for `path` to exist, checking every 50 ms, and
/// gives up once this test process is gone, so a killed test leaves no loop
/// behind.
pub(crate) fn wait_for_file(path: &Path) -> String {
    format!(
        "while [ ! -e '{}' ] && kill -0 {} 2>/dev/null; do sleep 0.05; done",
        path.display(),
        std::process::id()
    )
}

/// A notifier that remembers what it was asked to raise.
#[derive(Debug, Default)]
pub(crate) struct Recorder {
    notices: Mutex<Vec<Notice>>,
}

impl Recorder {
    pub(crate) fn notices(&self) -> Vec<Notice> {
        self.notices.lock().unwrap().clone()
    }
}

impl Notifier for Recorder {
    fn user_needed(&self, notice: Notice) {
        self.notices.lock().unwrap().push(notice);
    }
}

/// When every harness's clock starts: 30 seconds into a minute, so a
/// schedule of every minute is due 30 seconds later.
pub(crate) const START: &str = "2026-01-05T08:00:30Z";

/// How often a harness's trigger engine checks its schedules.
pub(crate) const TICK: Duration = Duration::from_millis(50);

/// A wall clock that moves only when a test moves it.
#[derive(Debug)]
pub(crate) struct ManualClock {
    now: Mutex<DateTime<Utc>>,
}

impl ManualClock {
    fn new() -> Self {
        Self {
            now: Mutex::new(DateTime::parse_from_rfc3339(START).unwrap().to_utc()),
        }
    }

    /// Moves the clock by `delta`, back when it is negative.
    pub(crate) fn advance(&self, delta: TimeDelta) {
        let mut now = self.now.lock().unwrap();
        *now += delta;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> DateTime<Utc> {
        *self.now.lock().unwrap()
    }
}

/// How the fake `claude` behaves.
#[derive(Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch is one way the fake differs from the default, set by name"
)]
pub(crate) struct Fake<'a> {
    /// What it plays every time it starts.
    pub(crate) scenario: &'a str,
    /// It knows no session to resume: `--resume` exits 1 the way Claude
    /// Code does.
    pub(crate) no_sessions: bool,
    /// Another account started its sessions: `--resume` prints the `result`
    /// Claude Code refuses it with, and exits 1.
    pub(crate) other_account: bool,
    /// Its session ids are taken: `--session-id` exits 1 saying so.
    pub(crate) id_in_use: bool,
    /// Tasks below Full access get a stand-in for bubblewrap that writes
    /// down its arguments and runs `claude` without a sandbox. Without it
    /// they have no sandbox and fail to start.
    pub(crate) sandbox: bool,
    /// The webhook server listens, on a free port.
    pub(crate) webhook: bool,
    /// How often the trigger engine checks schedules, when not [`TICK`].
    pub(crate) tick: Option<Duration>,
    /// What Computer use runs with, when not the platform's.
    pub(crate) computer_use: Option<ComputerUseSetup>,
    /// The daemon keeps a warm spare as this says, when not off.
    pub(crate) warm_spare: Option<WarmSpareSetup>,
    /// The title it makes for a session when asked, without single
    /// quotes. Without one it turns the request down, like a `claude` that
    /// can't make titles.
    pub(crate) title: Option<&'a str>,
    /// Its answer to `mcp_status`, a JSON object on one line without
    /// single quotes. Without one it turns the request down, like a
    /// `claude` that can't report its MCP servers.
    pub(crate) mcp_status: Option<&'a str>,
    /// The version `claude --version` reports, when not the fake's own.
    pub(crate) version: Option<&'a str>,
    /// The daemon probes Claude Code's MCP servers for the catalog of
    /// Connectors: once it starts, and after a launch with hosted Programs.
    pub(crate) probe: bool,
    /// The daemon lists the fake `codex`'s and `pi`'s models once it
    /// starts.
    pub(crate) model_probe: bool,
    /// How often `model_probe` lists Codex's and Muse Code's models again,
    /// when not every few hours.
    pub(crate) relist_every: Option<Duration>,
    /// It starts signed out: `auth status` says so until
    /// [`Harness::sign_in`].
    pub(crate) logged_out: bool,
    /// How often a turn renews its lease on the Sync server, when not as
    /// often as the server expects.
    pub(crate) turn_renewal: Option<Duration>,
    /// How often a message held for another Machine's turn asks the server
    /// again, when not every 30 seconds.
    pub(crate) held_retry: Option<Duration>,
    /// How long a Chat's `claude` runs with nothing to do before it stops,
    /// when not ten minutes.
    pub(crate) chat_idle: Option<Duration>,
    /// How long a call the hook holds waits for the user, when not 23
    /// hours.
    pub(crate) gate_hold: Option<Duration>,
    /// The daemon has a fake `codex` too, so Codex Tasks run.
    pub(crate) codex: bool,
    /// The daemon has the fake `muse` too, so Muse Code Tasks run.
    pub(crate) muse: bool,
    /// The fake `codex` lists GitHub and Linear as apps of its account.
    pub(crate) codex_apps: bool,
    /// The daemon has a fake `pi` too, so Pi Tasks run.
    pub(crate) pi: bool,
    /// The daemon reads Ensemblr's control file here, as a fake Ensemblr
    /// writes it ([`ensemblr::FakeEnsemblr::file`]).
    pub(crate) ensemblr: Option<&'a Path>,
    /// Release Ensemblr's data directory: while neither it nor the control
    /// file is there, Ensemblr isn't installed. `None` counts as installed.
    pub(crate) ensemblr_data_dir: Option<&'a Path>,
    /// Release Ensemblr's root before a control file names one.
    pub(crate) ensemblr_root: Option<&'a Path>,
    /// How often a live Ensemblr Task token is renewed. Production uses 30
    /// seconds; Bridge tests use a shorter interval.
    pub(crate) ensemblr_renewal: Option<Duration>,
    /// How long a Task waits for Ensemblr's memories, [`PATIENCE`] without
    /// one.
    pub(crate) ensemblr_memory_wait: Option<Duration>,
}

/// The stand-in for bubblewrap: writes its arguments to the file that
/// replaces `{{arguments}}`, one per line, then skips them, the `--`, and
/// the init program with its two arguments where there is one, and runs the
/// rest. Full access has no init: `claude` comes right after the `--`
/// (ADR 0093). On macOS it stands in for `sandbox-exec`, whose `--` comes
/// right before `claude`.
#[cfg(target_os = "linux")]
const FAKE_BWRAP: &str = r#"#!/bin/sh
printf '%s\n' "$@" > '{{arguments}}'
while [ "$1" != -- ]; do shift; done
shift
if [ "$1" = /run/concierge/init ]; then shift 3; fi
exec "$@"
"#;
#[cfg(target_os = "macos")]
const FAKE_BWRAP: &str = r#"#!/bin/sh
printf '%s\n' "$@" > '{{arguments}}'
while [ "$1" != -- ]; do shift; done
shift 1
exec "$@"
"#;

/// Adds to `wrapper`, the script that runs the fake `claude`, the refusals of
/// `--resume` and `--session-id` that `fake` asks for.
fn refuse_resume(wrapper: &mut String, fake: &Fake<'_>) {
    if fake.no_sessions {
        wrapper.push_str(
            "for argument in \"$@\"; do\n\
             \tcase \"$argument\" in --resume=*)\n\
             \t\techo 'No conversation found with session ID' >&2; exit 1 ;;\n\
             \tesac\n\
             done\n",
        );
    }
    if fake.id_in_use {
        wrapper.push_str(
            "case \"$*\" in *--session-id=*) echo 'Session ID is already in use.' >&2; exit 1 ;; esac\n",
        );
    }
    if fake.other_account {
        writeln!(
            wrapper,
            "case \"$*\" in *--resume=*) cat '{OTHER_ACCOUNT}'; exit 1 ;; esac"
        )
        .unwrap();
    }
}

/// Writes `codex-program` in `directory`: the fake `codex` with its files
/// there. Not `codex`, which is where a Task's Codex state goes in the data
/// directory.
fn write_fake_codex(directory: &Path, apps: bool) {
    let path = |name: &str| directory.join(name).display().to_string();
    let mut wrapper = String::from("#!/bin/sh\n");
    for (name, value) in [
        ("FAKE_CODEX_STDIN", path("codex-stdin")),
        ("FAKE_CODEX_THREADS", path("codex-threads")),
        ("FAKE_CODEX_LOGGED_OUT", path("codex-logged-out")),
        ("FAKE_CODEX_DIES", path("codex-dies")),
        ("FAKE_CODEX_APPS", path("codex-apps")),
        ("HOME", path("home")),
    ] {
        writeln!(wrapper, "{name}='{value}'; export {name}").unwrap();
    }
    writeln!(
        wrapper,
        "case \"$1\" in app-server) printf '%s\\n' \"${{CONCIERGE_ENSEMBLR_TOKEN-unset}}\" >> '{}' ;; esac",
        path("codex-ensemblr-tokens")
    )
    .unwrap();
    writeln!(
        wrapper,
        "case \"$1\" in app-server) printf '%s\\n' \"${{CONCIERGE_AGENTS_TOKEN-unset}}\" >> '{}' ;; esac",
        path("codex-agents-tokens")
    )
    .unwrap();
    if apps {
        fs::write(path("codex-apps"), "").unwrap();
    }
    writeln!(wrapper, "exec /bin/sh '{FAKE_CODEX}' \"$@\"").unwrap();
    fs::write(path("codex-program"), wrapper).unwrap();
    fs::set_permissions(path("codex-program"), fs::Permissions::from_mode(0o755)).unwrap();
}

/// Writes `muse-program` in `directory`: the fake `muse` with its files there.
/// Not `muse`, which is where Muse Code Tasks keep their data.
fn write_fake_muse(directory: &Path) {
    let wrapper = format!(
        "#!/bin/sh\nFAKE_MUSE_DIR='{}'; export FAKE_MUSE_DIR\nexec /bin/sh '{FAKE_MUSE}' \"$@\"\n",
        directory.display()
    );
    let program = directory.join("muse-program");
    fs::write(&program, wrapper).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Writes the fake `codex` and `pi` in `directory`, each when `fake` asks
/// for it.
fn write_other_harnesses(directory: &Path, fake: &Fake<'_>) {
    if fake.codex {
        write_fake_codex(directory, fake.codex_apps);
    }
    if fake.pi {
        write_fake_pi(directory);
    }
    if fake.muse {
        write_fake_muse(directory);
    }
}

/// Writes `pi-program` in `directory`: the fake `pi` with its files there.
/// Not `pi`, which is where the daemon writes Concierge's Pi extension in
/// the data directory.
fn write_fake_pi(directory: &Path) {
    let path = |name: &str| directory.join(name).display().to_string();
    let mut wrapper = String::from("#!/bin/sh\n");
    for (name, value) in [
        ("FAKE_PI_ARGS", path("pi-args")),
        ("FAKE_PI_STDIN", path("pi-stdin")),
        ("FAKE_PI_ASK", path("pi-ask")),
        ("FAKE_PI_DECISIONS", path("pi-decisions")),
        ("FAKE_PI_NO_MODELS", path("pi-no-models")),
        ("FAKE_PI_BROKEN", path("pi-broken")),
        ("FAKE_PI_HOME", path("home/.pi/agent")),
        ("HOME", path("home")),
    ] {
        writeln!(wrapper, "{name}='{value}'; export {name}").unwrap();
    }
    writeln!(
        wrapper,
        "case \"$1\" in --mode) printf '%s\\n' \"${{CONCIERGE_PI_MCP_SERVERS-unset}}\" >> '{}' ;; esac",
        path("pi-mcp-servers")
    )
    .unwrap();
    writeln!(wrapper, "exec /bin/sh '{FAKE_PI}' \"$@\"").unwrap();
    fs::write(path("pi-program"), wrapper).unwrap();
    fs::set_permissions(path("pi-program"), fs::Permissions::from_mode(0o755)).unwrap();
}

/// A fake `claude` with its own scenario, a home directory, and a daemon
/// that runs it.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each switch is one way the fake differs from the default, set by name"
)]
pub(crate) struct Harness {
    pub(crate) directory: TempDir,
    pub(crate) notices: Arc<Recorder>,
    /// The trigger engine's wall clock.
    pub(crate) clock: Arc<ManualClock>,
    /// The login the daemon thinks it runs in; change it before
    /// [`Harness::restart`] for a new login.
    pub(crate) login: String,
    /// Sends the trigger engine suspend and wake.
    pub(crate) power: broadcast::Sender<PowerEvent>,
    /// Whether Tasks below Full access get the stand-in for bubblewrap;
    /// change it before [`Harness::restart`] for a machine with or without
    /// a sandbox.
    pub(crate) sandbox: bool,
    webhook: bool,
    tick: Duration,
    computer_use: Option<ComputerUseSetup>,
    warm_spare: Option<WarmSpareSetup>,
    probe: bool,
    model_probe: bool,
    relist_every: Option<Duration>,
    turn_renewal: Option<Duration>,
    held_retry: Option<Duration>,
    chat_idle: Option<Duration>,
    gate_hold: Option<Duration>,
    /// Whether the daemon has the fake `codex`; change it before
    /// [`Harness::restart`] for a Machine with or without Codex.
    pub(crate) codex: bool,
    /// Whether the daemon has the fake `muse`.
    pub(crate) muse: bool,
    /// Whether the daemon has the fake `pi`; change it before
    /// [`Harness::restart`] for a Machine with or without Pi.
    pub(crate) pi: bool,
    ensemblr: Option<PathBuf>,
    ensemblr_data_dir: Option<PathBuf>,
    ensemblr_root: Option<PathBuf>,
    ensemblr_renewal: Option<Duration>,
    ensemblr_memory_wait: Duration,
    daemon: Option<Daemon>,
}

/// Appends shell code to `wrapper` that records tokens, arguments and PIDs
/// under `root` for fresh and resumed sessions. The PID follows the arguments
/// and survives the wrapper's `exec`.
///
/// Argument newlines become spaces before one `printf` appends the record and
/// its terminator together. Records larger than the shell's output buffer
/// may span multiple writes.
fn trace_sessions(wrapper: &mut String, root: &Path) {
    let path = |name: &str| root.join(name).display().to_string();
    writeln!(
        wrapper,
        "case \"$*\" in *--session-id=*|*--resume=*) \
         printf '%s\\n' \"${{CONCIERGE_ENSEMBLR_TOKEN-unset}}\" >> '{}' ;; esac",
        path("ensemblr-tokens")
    )
    .unwrap();
    writeln!(
        wrapper,
        "case \"$*\" in *--session-id=*|*--resume=*) \
         printf '%s\\n' \"${{CONCIERGE_AGENTS_TOKEN-unset}}\" >> '{}' ;; esac",
        path("agents-tokens")
    )
    .unwrap();
    writeln!(
        wrapper,
        "case \"$*\" in *--session-id=*|*--resume=*) \
         printf '%s\\n' \"$(printf '%s' \"$*\" | tr '\\n' ' ')\" >> '{}'; echo $$ >> '{}' ;; esac",
        path("invocations"),
        path("starts")
    )
    .unwrap();
}

/// Writes the stand-in sandbox program when this fixture has one.
fn write_sandbox(root: &Path, enabled: bool) {
    if enabled {
        let path = |name: &str| root.join(name).display().to_string();
        let script = FAKE_BWRAP.replace("{{arguments}}", &path("bwrap-arguments"));
        fs::write(path("bwrap"), script).unwrap();
        fs::set_permissions(path("bwrap"), fs::Permissions::from_mode(0o755)).unwrap();
    }
}

impl Harness {
    /// A daemon whose `claude` plays `scenario`, with a stand-in sandbox, so
    /// a Task can be at any Access level.
    pub(crate) fn sandboxed(scenario: &str) -> Harness {
        Self::with(&Fake {
            scenario,
            sandbox: true,
            ..Fake::default()
        })
    }

    /// A daemon whose `claude` plays `scenario` every time it starts.
    pub(crate) fn start(scenario: &str) -> Self {
        Self::with(&Fake {
            scenario,
            ..Fake::default()
        })
    }

    /// A daemon whose `claude` behaves as `fake` says.
    ///
    /// The wrapper it runs sets what the fake reads: the daemon passes
    /// `--replay-user-messages` and counts on it, and `HOME` is where a real
    /// `claude` keeps its sessions. Each `auth status` writes one line once
    /// its answer is settled, so a test that counts them can sign in after.
    /// A probe's working directory goes to a file of its own, since a Task's
    /// `claude`, which has Concierge's system prompt, may start beside a
    /// probe and write `cwd` after it; it is written before the probe's line,
    /// so a test that counts the probe finds it.
    pub(crate) fn with(fake: &Fake<'_>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name).display().to_string();
        fs::write(path("scenario"), fake.scenario).unwrap();
        fs::create_dir(path("home")).unwrap();
        let mut wrapper = String::from("#!/bin/sh\n");
        for (name, value) in [
            ("FAKE_CLAUDE_SCENARIO", path("scenario")),
            ("FAKE_CLAUDE_ARGS", path("arguments")),
            ("FAKE_CLAUDE_STDIN", path("stdin")),
            ("FAKE_CLAUDE_CWD", path("cwd")),
            ("FAKE_CLAUDE_REPLAY", "1".to_owned()),
            ("HOME", path("home")),
        ] {
            writeln!(wrapper, "{name}='{value}'; export {name}").unwrap();
        }
        if let Some(title) = fake.title {
            writeln!(
                wrapper,
                "FAKE_CLAUDE_TITLE='{title}'; export FAKE_CLAUDE_TITLE"
            )
            .unwrap();
        }
        if let Some(version) = fake.version {
            writeln!(
                wrapper,
                "FAKE_CLAUDE_VERSION='{version}'; export FAKE_CLAUDE_VERSION"
            )
            .unwrap();
        }
        if let Some(status) = fake.mcp_status {
            writeln!(
                wrapper,
                "FAKE_CLAUDE_MCP_STATUS='{status}'; export FAKE_CLAUDE_MCP_STATUS"
            )
            .unwrap();
        }
        writeln!(
            wrapper,
            "if [ -e '{}' ]; then FAKE_CLAUDE_LOGGED_IN=0; export FAKE_CLAUDE_LOGGED_IN; fi",
            path("logged-out")
        )
        .unwrap();
        if fake.logged_out {
            fs::write(path("logged-out"), "").unwrap();
        }
        writeln!(
            wrapper,
            "case \"$*\" in 'auth status'*) echo >> '{}'; if [ -e '{}' ]; then exec sleep 35; fi ;; esac",
            path("auth-checks"),
            path("auth-hangs")
        )
        .unwrap();
        refuse_resume(&mut wrapper, fake);
        writeln!(
            wrapper,
            "case \"$*\" in *--append-system-prompt*) ;; \
             *--session-id=*|*--resume=*) pwd -P > '{}' ;; esac",
            path("probe-cwd")
        )
        .unwrap();
        trace_sessions(&mut wrapper, directory.path());
        writeln!(wrapper, "exec /bin/sh '{FAKE_CLAUDE}' \"$@\"").unwrap();
        fs::write(path("claude"), wrapper).unwrap();
        fs::set_permissions(path("claude"), fs::Permissions::from_mode(0o755)).unwrap();

        write_other_harnesses(directory.path(), fake);
        write_sandbox(directory.path(), fake.sandbox);
        let mut harness = Self {
            directory,
            notices: Arc::default(),
            clock: Arc::new(ManualClock::new()),
            login: "boot-1/1".to_owned(),
            power: broadcast::channel(8).0,
            sandbox: fake.sandbox,
            webhook: fake.webhook,
            tick: fake.tick.unwrap_or(TICK),
            computer_use: fake.computer_use.clone(),
            warm_spare: fake.warm_spare,
            probe: fake.probe,
            model_probe: fake.model_probe,
            relist_every: fake.relist_every,
            turn_renewal: fake.turn_renewal,
            held_retry: fake.held_retry,
            chat_idle: fake.chat_idle,
            gate_hold: fake.gate_hold,
            codex: fake.codex,
            pi: fake.pi,
            muse: fake.muse,
            ensemblr: fake.ensemblr.map(Path::to_owned),
            ensemblr_data_dir: fake.ensemblr_data_dir.map(Path::to_owned),
            ensemblr_root: fake.ensemblr_root.map(Path::to_owned),
            ensemblr_renewal: fake.ensemblr_renewal,
            ensemblr_memory_wait: fake.ensemblr_memory_wait.unwrap_or(PATIENCE),
            daemon: None,
        };
        harness.restart();
        harness
    }

    /// Starts the daemon, or starts it again after [`Harness::stop`].
    pub(crate) fn restart(&mut self) {
        assert!(self.daemon.is_none(), "the daemon is already running");
        let mut config = Config::new(
            self.socket(),
            self.directory.path(),
            self.directory.path().join("home"),
            Some(Cli::at(self.directory.path().join("claude"))),
        )
        .with_notifier(Arc::clone(&self.notices) as Arc<dyn Notifier>)
        .with_triggers(Triggers {
            clock: Arc::clone(&self.clock) as Arc<dyn Clock>,
            login: LoginSource::Fixed(self.login.clone()),
            power: PowerSource::Events(self.power.clone()),
            webhook: self.webhook,
            tick: self.tick,
        })
        .with_terminal_client(TERMINAL_CLIENT)
        .with_catalog_probe(self.probe)
        .with_ensemblr_memory_wait(self.ensemblr_memory_wait)
        .with_model_probe(self.model_probe);
        if let Some(every) = self.relist_every {
            config.relist_every = every;
        }
        if let Some(every) = self.turn_renewal {
            config = config.with_turn_renewal(every);
        }
        if let Some(every) = self.held_retry {
            config = config.with_held_retry(every);
        }
        if let Some(after) = self.chat_idle {
            config = config.with_chat_idle(after);
        }
        if let Some(after) = self.gate_hold {
            config = config.with_tool_gate_hold(after);
        }
        if let Some(every) = self.ensemblr_renewal {
            config = config.with_ensemblr_renewal(every);
        }
        if self.webhook {
            config = config.with_webhook_port(0);
        }
        if let Some(setup) = &self.computer_use {
            config = config.with_computer_use(setup.clone());
        }
        if let Some(setup) = self.warm_spare {
            config = config.with_warm_spare(setup);
        }
        if self.codex {
            config = config.with_codex(Codex::at(self.directory.path().join("codex-program")));
        }
        if self.pi {
            config = config.with_pi(Pi::at(self.directory.path().join("pi-program")));
        }
        if self.muse {
            config = config.with_muse(Muse::new(self.directory.path().join("muse-program")));
        }
        if let Some(file) = &self.ensemblr {
            config = config.with_ensemblr(file);
        }
        if let Some(dir) = &self.ensemblr_data_dir {
            config = config.with_ensemblr_data_dir(dir);
        }
        if let Some(root) = &self.ensemblr_root {
            config = config.with_ensemblr_root(root);
        }
        if self.sandbox {
            let bwrap = self.directory.path().join("bwrap");
            config = config
                .with_sandbox(Ok(Sandbox::new(bwrap, "/nowhere/init".into())))
                .with_sandbox_settings(self.directory.path().join("sandbox.json"));
        }
        self.daemon = Some(Daemon::start(config).unwrap());
    }

    /// Stops the daemon the way SIGTERM does.
    pub(crate) async fn stop(&mut self) {
        let daemon = self.daemon.take().expect("a running daemon");
        timeout(PATIENCE, daemon.shutdown())
            .await
            .expect("the daemon to stop in time");
    }

    /// The running daemon.
    pub(crate) fn daemon(&self) -> &Daemon {
        self.daemon.as_ref().expect("a running daemon")
    }

    /// Where the webhook server listens.
    pub(crate) fn webhook_address(&self) -> SocketAddr {
        self.daemon
            .as_ref()
            .and_then(Daemon::webhook_address)
            .expect("a daemon with a webhook server")
    }

    /// Tells the trigger engine the machine woke.
    pub(crate) fn wake(&self) {
        self.power.send(PowerEvent::Woke).unwrap();
    }

    pub(crate) fn socket(&self) -> PathBuf {
        self.directory
            .path()
            .join("run")
            .join("concierge")
            .join("daemon.sock")
    }

    pub(crate) async fn client(&self) -> Client {
        Client::connect(self.socket(), "concierge-daemon tests")
            .await
            .unwrap()
    }

    /// Makes every `claude` from now on play `scenario`. One already
    /// playing the old scenario keeps it to the end.
    pub(crate) fn play(&self, scenario: &str) {
        let next = self.directory.path().join("scenario.next");
        fs::write(&next, scenario).unwrap();
        fs::rename(next, self.directory.path().join("scenario")).unwrap();
    }

    /// The arguments the last `claude` started with.
    pub(crate) fn arguments(&self) -> Vec<String> {
        let arguments = fs::read_to_string(self.directory.path().join("arguments")).unwrap();
        arguments.lines().map(str::to_owned).collect()
    }

    /// The system prompt the last `claude` was given after Claude Code's
    /// own, which spans several of the lines [`Harness::arguments`] splits.
    pub(crate) fn system_prompt(&self) -> String {
        self.try_system_prompt().expect("a system prompt")
    }

    /// [`Harness::system_prompt`], or `None` while no `claude` has written
    /// one down.
    pub(crate) fn try_system_prompt(&self) -> Option<String> {
        let arguments = fs::read_to_string(self.directory.path().join("arguments")).ok()?;
        let (_, prompt) = arguments.split_once("--append-system-prompt=")?;
        // Every argument after it starts a line with `--`; the prompt's
        // own lines never do. The last argument ends with a line break.
        let prompt = prompt
            .split_once("\n--")
            .map_or(prompt, |(prompt, _)| prompt);
        Some(prompt.strip_suffix('\n').unwrap_or(prompt).to_owned())
    }

    /// The process id of every `claude` that has started, in order.
    pub(crate) fn started(&self) -> Vec<u32> {
        self.lines("starts")
            .iter()
            .map(|line| line.parse().unwrap())
            .collect()
    }

    /// The MCP servers every inline `--mcp-config` of the last `claude`
    /// holds, by name. A file one names is left out.
    pub(crate) fn mcp_servers(&self) -> serde_json::Map<String, Value> {
        self.arguments()
            .iter()
            .filter_map(|argument| argument.strip_prefix("--mcp-config="))
            .filter_map(|config| serde_json::from_str::<Value>(config).ok())
            .filter_map(|config| config["mcpServers"].as_object().cloned())
            .flatten()
            .collect()
    }

    /// The command line of every `claude` that has started, in order.
    pub(crate) fn invocations(&self) -> Vec<String> {
        self.lines("invocations")
    }

    /// The name of every directory in the daemon's Scratch directory.
    pub(crate) fn scratches(&self) -> Vec<String> {
        fs::read_dir(self.data().join("scratch")).map_or_else(
            |_| Vec::new(),
            |entries| {
                entries
                    .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                    .collect()
            },
        )
    }

    /// The arguments the stand-in for bubblewrap last got, or `None` if it
    /// never ran.
    pub(crate) fn sandbox_arguments(&self) -> Option<Vec<String>> {
        let arguments = fs::read_to_string(self.directory.path().join("bwrap-arguments")).ok()?;
        Some(arguments.lines().map(str::to_owned).collect())
    }

    /// The working directory the last `claude` started in.
    pub(crate) fn working_directory(&self) -> PathBuf {
        let cwd = fs::read_to_string(self.directory.path().join("cwd")).unwrap();
        PathBuf::from(cwd.trim_end())
    }

    /// The working directory the last catalog probe started in: the last
    /// `claude` session without Concierge's system prompt, whatever Task
    /// started after it.
    pub(crate) fn probe_directory(&self) -> PathBuf {
        let cwd = fs::read_to_string(self.directory.path().join("probe-cwd")).unwrap();
        PathBuf::from(cwd.trim_end())
    }

    /// The daemon's data directory, as the daemon resolves it.
    pub(crate) fn data(&self) -> PathBuf {
        fs::canonicalize(self.directory.path()).unwrap()
    }

    /// How many times `claude auth status` has run. Each one's answer is
    /// settled: [`Harness::sign_in`] after it doesn't change it.
    pub(crate) fn auth_checks(&self) -> usize {
        fs::read_to_string(self.directory.path().join("auth-checks"))
            .unwrap_or_default()
            .lines()
            .count()
    }

    /// Signs the fake `claude` in, when it started signed out.
    pub(crate) fn sign_in(&self) {
        fs::remove_file(self.directory.path().join("logged-out")).unwrap();
    }

    /// Makes every later `claude auth status` say nothing for longer than the
    /// daemon waits for it.
    pub(crate) fn hang_auth_checks(&self) {
        fs::write(self.directory.path().join("auth-hangs"), "").unwrap();
    }

    /// The user's home directory, as `claude` sees it.
    pub(crate) fn home(&self) -> PathBuf {
        fs::canonicalize(self.directory.path().join("home")).unwrap()
    }

    /// Where `task`'s Scratch is.
    pub(crate) fn scratch(&self, task: TaskId) -> PathBuf {
        self.data().join("scratch").join(task.to_string())
    }

    /// Where `project`'s directory is.
    pub(crate) fn project_directory(&self, project: ProjectId) -> PathBuf {
        self.data().join("projects").join(project.to_string())
    }

    /// A new directory for a Folder, resolved the way the daemon resolves
    /// one.
    pub(crate) fn folder(&self, name: &str) -> PathBuf {
        let folder = self.directory.path().join("folders").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::canonicalize(folder).unwrap()
    }

    /// Every line the daemon wrote to every fake `codex`, as JSON.
    pub(crate) fn codex_stdin(&self) -> Vec<Value> {
        self.json_lines("codex-stdin")
    }

    /// The arguments of every `pi --mode rpc` the daemon started, one start
    /// a line, oldest first.
    pub(crate) fn pi_starts(&self) -> Vec<String> {
        self.lines("pi-args")
    }

    /// Every line the daemon wrote to every fake `pi`, as JSON.
    pub(crate) fn pi_stdin(&self) -> Vec<Value> {
        self.json_lines("pi-stdin")
    }

    /// How the fake `pi` was told to go on with each command it asked
    /// about: `allow` or `deny`, oldest first.
    pub(crate) fn pi_decisions(&self) -> Vec<String> {
        self.lines("pi-decisions")
    }

    /// Every thread the fake `codex` started, oldest first.
    pub(crate) fn codex_threads(&self) -> Vec<String> {
        self.lines("codex-threads")
    }

    /// The Ensemblr token each `claude` session got in its environment,
    /// `unset` for none, oldest first.
    pub(crate) fn ensemblr_tokens(&self) -> Vec<String> {
        self.lines("ensemblr-tokens")
    }

    /// The same for each `codex app-server`.
    pub(crate) fn codex_ensemblr_tokens(&self) -> Vec<String> {
        self.lines("codex-ensemblr-tokens")
    }

    /// What each `pi --mode rpc` got in `CONCIERGE_PI_MCP_SERVERS`, `unset`
    /// for nothing, oldest first.
    pub(crate) fn pi_mcp_servers(&self) -> Vec<String> {
        self.lines("pi-mcp-servers")
    }

    /// The lines of the file `name` in the harness's directory, each as
    /// JSON.
    fn json_lines(&self, name: &str) -> Vec<Value> {
        self.lines(name)
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// The lines of the file `name` in the harness's directory, none when
    /// it can't be read.
    pub(crate) fn lines(&self, name: &str) -> Vec<String> {
        fs::read_to_string(self.directory.path().join(name))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    /// Every line the daemon wrote to every `claude`, as JSON.
    pub(crate) fn stdin(&self) -> Vec<Value> {
        self.json_lines("stdin")
    }
}

/// The next event, failing the test if none comes in time.
pub(crate) async fn next(subscription: &mut TaskSubscription) -> TaskEvent {
    timeout(PATIENCE, subscription.next())
        .await
        .expect("an event in time")
        .expect("a working subscription")
}

/// Every update up to and including the one `stop` picks out.
pub(crate) async fn updates_until(
    subscription: &mut TaskSubscription,
    stop: impl Fn(&Update) -> bool,
) -> Vec<Update> {
    let mut updates = Vec::new();
    loop {
        match next(subscription).await {
            TaskEvent::Update(update) => {
                let done = stop(&update);
                updates.push(update);
                if done {
                    return updates;
                }
            }
            other => panic!("expected an update, got {other:?}"),
        }
    }
}

/// Waits until `done` holds, failing the test if it doesn't in time.
pub(crate) async fn eventually(done: impl Fn() -> bool) {
    timeout(PATIENCE, async {
        while !done() {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the condition to hold in time");
}

/// Runs `scenario` in a new Auto Task and returns the updates of its
/// first message, up to the one `stop` picks out.
pub(crate) async fn in_auto_mode(
    scenario: &str,
    stop: impl Fn(&Update) -> bool,
) -> (Harness, Vec<Update>) {
    let harness = Harness::start(&format!("{HANDSHAKE}{scenario}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "go ahead", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, stop).await;
    (harness, updates)
}

/// Whether `update` ends a turn.
pub(crate) fn turn_finished(update: &Update) -> bool {
    matches!(update, Update::TurnFinished { .. })
}

/// The text deltas among `updates`, joined.
pub(crate) fn streamed_text(updates: &[Update]) -> String {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::Text { delta } => Some(delta.as_str()),
            _ => None,
        })
        .collect()
}

/// A new directory called `name` in the `harness`'s, as the daemon names it.
pub(crate) fn directory(harness: &Harness, name: &str) -> PathBuf {
    let path = harness.directory.path().join(name);
    fs::create_dir(&path).unwrap();
    fs::canonicalize(path).unwrap()
}

/// Whether the process `pid` runs. A zombie, which has ended and only waits
/// to be reaped, doesn't.
pub(crate) fn alive(pid: u32) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("ps to run");
    let state = String::from_utf8_lossy(&output.stdout);
    let state = state.trim();
    !state.is_empty() && !state.starts_with('Z')
}

/// What `check` finds, asked until it finds something.
///
/// # Panics
///
/// After [`PATIENCE`], naming `what` it waited for.
pub(crate) async fn until<T, F, Fut>(what: &str, mut check: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    timeout(PATIENCE, async {
        loop {
            if let Some(found) = check().await {
                return found;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// Waits until the file at `path` holds `text`, naming `what` when it never
/// does.
pub(crate) async fn file_with(what: &str, path: PathBuf, text: &str) {
    until(what, || async {
        (fs::read_to_string(&path).ok()? == text).then_some(())
    })
    .await;
}

/// The history of `task`, or `None` when `client` can't attach to it.
pub(crate) async fn history(client: &Client, task: TaskId) -> Option<Vec<Entry>> {
    let (entries, _subscription) = client.attach(task).await.ok()?;
    Some(entries)
}

/// `task` as `client`'s Task list has it, once `check` accepts it.
pub(crate) async fn listed_with(
    client: &Client,
    task: TaskId,
    check: impl Fn(&TaskInfo) -> bool,
) -> TaskInfo {
    until("the Task in the Task list", || async {
        client
            .list_tasks(false)
            .await
            .unwrap()
            .into_iter()
            .find(|info| info.id == task && check(info))
    })
    .await
}

/// Sends `text` to `task` and answers the updates up to the turn's end.
pub(crate) async fn say(client: &Client, task: TaskId, text: &str) -> Vec<Update> {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await
}

/// [`say`] for a Task with Folders this Machine hasn't mapped, sent past
/// the question about them.
pub(crate) async fn say_past_unmapped(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message_past_unmapped(task, text, Vec::new(), true)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// Sends `text` to `task` and answers how the turn ended.
pub(crate) async fn turn(client: &Client, task: TaskId, text: &str) -> TurnOutcome {
    match say(client, task, text).await.last() {
        Some(Update::TurnFinished { outcome }) => outcome.clone(),
        other => panic!("not a turn's end: {other:?}"),
    }
}

/// A client of `harness` with a new Task in `mode` that was just sent
/// `text`, and the subscription it is read through.
pub(crate) async fn sent(
    harness: &Harness,
    mode: ApprovalMode,
    text: &str,
) -> (Client, TaskInfo, TaskSubscription) {
    let client = harness.client().await;
    let task = client.create_task(mode).await.unwrap();
    let subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, text, Vec::new())
        .await
        .unwrap();
    (client, task, subscription)
}

/// Starts an Ask Task on `scenario`, after the handshake, sends it a message
/// and waits until it asks for a permission.
pub(crate) async fn waiting_for_permission(
    scenario: &str,
) -> (Harness, Client, TaskInfo, TaskSubscription) {
    let harness = Harness::start(&format!("{HANDSHAKE}{scenario}"));
    let (client, task, mut subscription) = sent(&harness, ApprovalMode::Ask, "write a note").await;
    updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    (harness, client, task, subscription)
}

/// Sends `text` to `task` and waits until Claude is answering it.
pub(crate) async fn start_turn(client: &Client, task: TaskId, text: &str) -> TaskSubscription {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    subscription
}

/// The notices in `task`'s history, with their remedies.
pub(crate) async fn notices(client: &Client, task: TaskId) -> Vec<(String, Option<NoticeRemedy>)> {
    client
        .history(task, None, 100)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::Notice {
                text,
                remedy,
                cause: None,
            } => Some((text, remedy)),
            _ => None,
        })
        .collect()
}

/// A new Task in `mode` that was sent `text` and has started to answer, with
/// the subscription it is read through.
pub(crate) async fn answering(
    client: &Client,
    mode: ApprovalMode,
    text: &str,
) -> (TaskInfo, TaskSubscription) {
    let task = client.create_task(mode).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, text, Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    (task, subscription)
}

/// A new Task at Folder access in Ask, in no Project and with no Folders.
pub(crate) async fn folder_access_task(client: &Client) -> TaskInfo {
    client
        .create_task_at(
            AccessLevel::FolderAccess,
            ApprovalMode::Ask,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
}

/// The Ensemblr Project `id`, called `name`, as a client links it.
pub(crate) fn linked(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: None,
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

/// The id of this Machine among those of `account`.
pub(crate) fn this(account: &AccountEntry) -> MachineId {
    account
        .machines
        .iter()
        .find(|machine| machine.this)
        .unwrap()
        .id
}

/// The kind and words of the daemon's refusal in `error`.
///
/// # Panics
///
/// When the daemon didn't refuse.
pub(crate) fn refusal(error: ClientError) -> (FailureKind, String) {
    match error {
        ClientError::Daemon(failure) => (failure.kind, failure.message),
        other => panic!("not a refusal: {other:?}"),
    }
}

/// Whether `error` is the daemon refusing with `kind`.
pub(crate) fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

/// The words of the daemon's refusal in `error`.
///
/// # Panics
///
/// When the daemon didn't refuse.
pub(crate) fn refusal_message(error: ClientError) -> String {
    refusal(error).1
}

/// A turn that answers at once.
pub(crate) fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}")
}

/// Whether `client`'s daemon lists `task`, archived or not.
pub(crate) async fn has(client: &Client, task: TaskId) -> bool {
    let tasks = client.list_tasks(true).await.unwrap();
    tasks.iter().any(|info| info.id == task)
}

/// What the user said to `task`, oldest first.
pub(crate) async fn users_messages(client: &Client, task: TaskId) -> Vec<String> {
    let history = client.history(task, None, 100).await.unwrap().entries;
    history
        .iter()
        .rev()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message {
                author: Author::User,
                text,
                ..
            } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// What the agent said in `task`, newest first.
pub(crate) async fn replies(client: &Client, task: TaskId) -> Vec<String> {
    client
        .history(task, None, 100)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::Message {
                author: Author::Claude,
                text,
                ..
            } => Some(text),
            _ => None,
        })
        .collect()
}

/// [`replies`], each trimmed and in lower case, as the live tests compare them.
pub(crate) async fn normalized_replies(client: &Client, task: TaskId) -> Vec<String> {
    replies(client, task)
        .await
        .iter()
        .map(|reply| reply.trim().to_lowercase())
        .collect()
}

/// The answer the fake `claude` of `harness` got to `request`.
pub(crate) fn the_answer_to(harness: &Harness, request: &str) -> Value {
    harness
        .stdin()
        .into_iter()
        .find(|line| line["response"]["request_id"] == request)
        .unwrap_or_else(|| panic!("no answer to {request} in {:?}", harness.stdin()))
}

/// Whether `update` says the Task failed.
pub(crate) fn is_failed(update: &Update) -> bool {
    matches!(
        update,
        Update::Status {
            status: TaskStatus::Failed { .. }
        }
    )
}

/// The prompt of [`automation`].
pub(crate) const PROMPT: &str = "Sort the new receipts";

/// An Automation called `name` that starts from `trigger`: at Full access in
/// Auto, in no Project, with [`PROMPT`].
pub(crate) fn automation(name: &str, trigger: TriggerSpec) -> AutomationSpec {
    AutomationSpec {
        name: name.to_owned(),
        prompt: PROMPT.to_owned(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger,
        machines: None,
    }
}

/// Runs `automation` now and returns its Run.
///
/// # Panics
///
/// When the daemon refuses, or only queues the request.
pub(crate) async fn started_run(client: &Client, automation: AutomationId) -> RunInfo {
    client
        .run_automation_now(automation)
        .await
        .unwrap()
        .started()
        .unwrap()
}

/// Creates an Ask Chat on Pi with Full access and no Connectors through
/// `client`. Returns it.
pub(crate) async fn pi_task(client: &Client) -> TaskInfo {
    client
        .create_task_on(
            Some(TaskHarness::Pi),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap()
}

/// A new Codex Task at Full access in Ask, with no Grants.
pub(crate) async fn codex_task(client: &Client) -> TaskInfo {
    client
        .create_task_on(
            Some(TaskHarness::Codex),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap()
}

/// A connection to `harness`'s daemon, made by hand as the client `name` and
/// welcomed, for a test that hangs up or stops reading.
pub(crate) async fn welcomed(harness: &Harness, name: &str) -> UnixStream {
    let mut stream = UnixStream::connect(harness.socket()).await.unwrap();
    let hello = Hello {
        protocol: PROTOCOL_VERSION,
        client: name.to_owned(),
    };
    write_message(&mut stream, &hello).await.unwrap();
    let reply: Option<HelloReply> = read_message(&mut stream).await.unwrap();
    assert!(
        matches!(reply, Some(HelloReply::Welcome { .. })),
        "{reply:?}"
    );
    stream
}

/// A daemon in `directory` with no `claude`, and a client of it.
pub(crate) async fn daemon_without_claude(directory: &Path) -> (Daemon, Client) {
    fs::create_dir(directory.join("home")).unwrap();
    let socket = directory.join("concierge").join("daemon.sock");
    let config = Config::new(&socket, directory, directory.join("home"), None);
    let daemon = Daemon::start(config).unwrap();
    let client = Client::connect(&socket, "tests").await.unwrap();
    (daemon, client)
}

/// Every file below `directory`, with its bytes; none when it can't be read.
pub(crate) fn files_below(directory: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                files_below(&path)
            } else {
                vec![(path.clone(), fs::read(&path).unwrap())]
            }
        })
        .collect()
}

/// The sandbox a live test runs Tasks below Full access in, or `None`, with
/// the reason printed, when this machine has none or `concierge-sandbox-init`
/// isn't built beside the test binary.
pub(crate) async fn live_sandbox() -> Option<Sandbox> {
    let init = std::env::current_exe()
        .unwrap()
        .parent()
        .and_then(Path::parent)
        .map(|target| target.join("concierge-sandbox-init"))
        .filter(|init| init.is_file());
    let Some(init) = init else {
        eprintln!("skipping: build concierge-sandbox-init first");
        return None;
    };
    let path = std::env::var_os("PATH").unwrap_or_default();
    match Sandbox::probe(candidates(&[path.as_os_str()]), init).await {
        Ok(sandbox) => Some(sandbox),
        Err(unavailable) => {
            eprintln!("skipping: {unavailable}");
            None
        }
    }
}
