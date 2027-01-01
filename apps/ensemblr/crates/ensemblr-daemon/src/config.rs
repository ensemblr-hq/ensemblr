//! What the daemon runs with: its places, the `PATH`, programs and git
//! variables its children get, and which Harnesses it offers.
//! Tests point every place at a temporary directory and put a fake `gh`
//! first on `PATH`.

use std::ffi::OsString;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use ensemblr_core::paths::{Isolation, Places};
use ensemblr_core::port;
use ensemblr_core::product::Product;
use ensemblr_fake_harness::FakeConfig;
use ensemblr_protocol::SecretValue;
use tokio::time::Instant;

/// Environment variables to set (`Some`) or remove (`None`).
pub(crate) type EnvChanges = Vec<(OsString, Option<OsString>)>;

/// How long a read of the login shell's forge variables stays good before
/// another may start (ADR 0240).
pub(crate) const LOGIN_REREAD: Duration = Duration::from_secs(10);

/// The variables the forge CLIs take their token, host and configuration
/// from (ADR 0240). Every value is a secret: none is logged, shown or
/// stored outside [`LoginEnvironment`].
pub(crate) const FORGE_VARIABLES: [&str; 18] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "GH_HOST",
    "GH_CONFIG_DIR",
    "GITLAB_TOKEN",
    "GITLAB_ACCESS_TOKEN",
    "OAUTH_TOKEN",
    "GITLAB_HOST",
    "GITLAB_URI",
    "GITLAB_URL",
    "GL_HOST",
    "GITLAB_API_HOST",
    "GITLAB_API_PROTOCOL",
    "GLAB_API_PROTOCOL",
    "API_PROTOCOL",
    "GLAB_CONFIG_DIR",
];

/// What a read of the login shell answers: every variable it sets.
pub(crate) type ShellEnvironment = Vec<(OsString, OsString)>;

/// The forge variables of the user's login shell, which every child the
/// daemon starts for a forge CLI gets (ADR 0240), and when they were last
/// read. Clones share one store.
#[derive(Clone, Default)]
pub struct LoginEnvironment {
    state: Arc<LoginState>,
}

/// What [`LoginEnvironment`] keeps.
#[derive(Default)]
struct LoginState {
    /// The forge variables the shell set at the last read that answered.
    forge: RwLock<Vec<(&'static str, SecretValue)>>,
    /// The shell's `CLAUDE_CONFIG_DIR` at that read.
    claude: RwLock<Option<OsString>>,
    /// When the last read started.
    last_read: Mutex<Option<Instant>>,
    /// What a read answers instead of asking the shell, in tests.
    fixed: Mutex<Option<ShellEnvironment>>,
    /// How many reads started.
    reads: AtomicUsize,
}

impl fmt::Debug for LoginEnvironment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoginEnvironment")
            .field("reads", &self.reads())
            .finish_non_exhaustive()
    }
}

impl LoginEnvironment {
    /// A store whose reads answer `environment` instead of asking the
    /// shell, and which has taken its forge variables already. For tests.
    #[must_use]
    pub fn fixed(environment: Vec<(OsString, OsString)>) -> Self {
        let login = Self::default();
        login.adopt(&environment);
        login.set_fixed(environment);
        login
    }

    /// Changes what the next read answers. For tests.
    pub fn set_fixed(&self, environment: Vec<(OsString, OsString)>) {
        *self
            .state
            .fixed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(environment);
    }

    /// How many reads started.
    #[must_use]
    pub fn reads(&self) -> usize {
        self.state.reads.load(Ordering::Relaxed)
    }

    /// Whether a read may start at `now`: `false` inside [`LOGIN_REREAD`]
    /// of the last one. Starting one is recorded here, so two callers that
    /// ask together start one read.
    pub(crate) fn begin_read(&self, now: Instant) -> bool {
        let mut last = self
            .state
            .last_read
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if last.is_some_and(|last| now.saturating_duration_since(last) < LOGIN_REREAD) {
            return false;
        }
        *last = Some(now);
        self.state.reads.fetch_add(1, Ordering::Relaxed);
        true
    }

    /// What a read answers: the fixed environment when a test set one, else
    /// the user's login shell's. Empty when the shell won't say.
    pub(crate) async fn read(&self) -> ShellEnvironment {
        let fixed = self
            .state
            .fixed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match fixed {
            Some(environment) => environment,
            None => ensemblr_harness::user_login_environment().await,
        }
    }

    /// Takes the forge variables and `CLAUDE_CONFIG_DIR` `environment`
    /// sets, replacing the ones kept. An empty `environment` is a read that failed and changes
    /// nothing; a variable it doesn't set, or sets empty or not as text, is
    /// no longer kept. A shell family replaces that forge's entire inherited
    /// family when it contains any tracked variable; credentials and authority
    /// are never borrowed across sources.
    pub(crate) fn adopt(&self, environment: &ShellEnvironment) {
        if environment.is_empty() {
            return;
        }
        *self
            .state
            .claude
            .write()
            .unwrap_or_else(PoisonError::into_inner) = environment
            .iter()
            .find_map(|(name, value)| (name == "CLAUDE_CONFIG_DIR").then(|| value.clone()));
        let taken = FORGE_VARIABLES
            .iter()
            .filter_map(|&name| {
                environment
                    .iter()
                    .find(|(variable, _)| variable == name)
                    .and_then(|(_, value)| value.to_str())
                    .filter(|value| !value.is_empty())
                    .map(|value| (name, SecretValue::new(value.to_owned())))
            })
            .collect();
        *self
            .state
            .forge
            .write()
            .unwrap_or_else(PoisonError::into_inner) = taken;
    }

    /// The `CLAUDE_CONFIG_DIR` the login shell gives its processes, if it
    /// set one at the last read.
    pub(crate) fn claude_config_directory(&self) -> Option<OsString> {
        self.state
            .claude
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Calls `each` with the name and the value of every forge variable the
    /// login shell set.
    pub(crate) fn for_each(&self, mut each: impl FnMut(&'static str, &str)) {
        for (name, value) in self
            .state
            .forge
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
        {
            each(name, value.expose());
        }
    }

    /// The forge variables the login shell set, by name.
    pub(crate) fn names(&self) -> Vec<&'static str> {
        let mut names = Vec::new();
        self.for_each(|name, _| names.push(name));
        names
    }
}

/// How long Settings waits for an account to list what can be linked. Most
/// answer from the cache or within a second, and a slow one's read goes on.
const ISSUE_CHOICES_WAIT: Duration = Duration::from_secs(3);

/// How long a list of the forges' issues waits for what it reads before it
/// answers with what it holds.
const FORGE_ISSUES_WAIT: Duration = Duration::from_secs(2);

/// How long a request that follows the list of the forges' issues waits for it
/// to change before it says it is unchanged.
const FORGE_ISSUES_FOLLOW_WAIT: Duration = Duration::from_secs(30);

/// How long a whole search of the forges' issues takes before it answers with
/// the hits it has, each source still unfinished named as failed.
const FORGE_SEARCH_WAIT: Duration = Duration::from_secs(15);

/// The daemon's configuration.
#[derive(Debug, Clone)]
pub struct Config {
    /// The identity injected by the production entry point or a test.
    pub product: Product,
    /// Where it keeps everything (ADR 0106).
    pub places: Places,
    /// Which places it refuses to start on (ADR 0218): [`Isolation::Scratch`]
    /// in [`Config::new`], so a test or a bench that forgets its temporary
    /// directories fails instead of reaching the installed app's;
    /// `main.rs` asks for [`Isolation::Installed`] only in release builds.
    pub isolation: Isolation,
    /// The `PATH` every child gets: this process's, to which the daemon's
    /// binary appends where installers, Nix and Homebrew put programs
    /// (`ensemblr_harness::with_install_directories`). Terminals get the
    /// login shell's instead.
    pub path: OsString,
    /// The `git` program.
    pub git: PathBuf,
    /// The `gh` program.
    pub gh: PathBuf,
    /// The `glab` program.
    pub glab: PathBuf,
    /// Variables every `git` command gets on top, such as tests'
    /// `GIT_AUTHOR_*`, `GIT_COMMITTER_*` and `GIT_CONFIG_GLOBAL`.
    pub git_env: Vec<(OsString, OsString)>,
    /// The SSH agent the user's login shell uses, as variables to set
    /// (`Some`) or remove (`None`), which every child `spawn::command`
    /// starts and every terminal gets once `spawn::refresh_login_environment`
    /// has asked. Unset until then, and in a daemon that runs none of the
    /// user's own programs. Kept from the first read of the login shell.
    pub ssh_agent: Arc<OnceLock<EnvChanges>>,
    /// The forge variables of the login shell (ADR 0240), re-read at most
    /// every [`LOGIN_REREAD`] by `spawn::refresh_login_environment`, which
    /// every child `spawn::command` starts gets.
    pub login: LoginEnvironment,
    /// The fake Harness, which runs the `fake/<script>` models (phase 5).
    /// `None`, the default, refuses them with `harness_unavailable`;
    /// `main.rs` sets it only under `ENSEMBLR_FAKE_HARNESS=1`
    /// ([`crate::fake_from_env_for`]).
    pub fake: Option<FakeConfig>,
    /// Whether it looks for Claude Code, Codex, Pi and Muse Code (phase 6). `true` in
    /// [`Config::new`]; tests set it `false`, and `main.rs` under
    /// `ENSEMBLR_HARNESSES=0`, so they never start the user's own
    /// agents, their hooks or their MCP servers. A daemon that runs the
    /// fake runs only the fake either way.
    pub harnesses: bool,
    /// Whether it imports Claude Code's memories from
    /// `harness_homes` or `CLAUDE_CONFIG_DIR`, while Shared memory is on.
    /// `false` in [`Config::new`], so that no test reads the user's own;
    /// `main.rs` sets it for a daemon that runs the user's Harnesses.
    pub import_memories: bool,
    /// Where Linear is and which store secrets go to (phase 14). The
    /// default reaches nothing and keeps secrets in memory; `main.rs` sets
    /// [`crate::IntegrationsConfig::production`].
    pub integrations: crate::IntegrationsConfig,
    /// How long Continue at reset waits past the provider's reset time.
    pub continue_margin: Duration,
    /// How long a tool call's gate may wait for the user before the daemon
    /// refuses it: [`ensemblr_harness::TOOL_GATE_HOLD`], which tests
    /// shorten.
    pub tool_gate_hold: Duration,
    /// Where each Harness keeps its transcripts on this
    /// Machine, which a Move reads and writes (ADR 0194). Tests point them
    /// at temporary directories so nothing reads the user's.
    pub harness_homes: Homes,
    /// The ports new Workspaces get: [`port::PORTS`] in [`Config::new`];
    /// `main.rs` reads the Channel's port range variable (ADR 0196). A
    /// Workspace keeps the port it has.
    pub ports: RangeInclusive<u16>,
    /// What the Install and Sign-in Fixes run, which tests point at fakes
    /// (ADR 0199).
    pub installs: Installs,
    /// Whether it watches `config.json`, the open Workspaces and Pi's sign-ins
    /// for changes.
    /// `true` in [`Config::new`]; only tests that need no file events set it
    /// `false`, because macOS starts one event stream at a time across the
    /// whole system.
    pub watch_files: bool,
    /// How often it lists the models of Claude Code, Codex and Muse Code again
    /// (ADR 0327), which tests shorten.
    pub relist_every: Duration,
    /// How long a turn waits for its checkpoint before it goes ahead without
    /// one: `ensemblr_core::checkpoint::CAPTURE_LIMIT_MS`, which tests raise
    /// so a busy machine drops none.
    pub checkpoint_limit: Duration,
    /// How long Settings waits for an account to list what a repository can be
    /// linked to, before it shows the others
    /// ([`ISSUE_CHOICES_WAIT`] in [`Config::new`], which tests raise).
    pub issue_choices_wait: Duration,
    /// How long a list or search of the forges' issues waits for what it reads
    /// before it answers ([`FORGE_ISSUES_WAIT`] in [`Config::new`], which tests
    /// raise).
    pub forge_issues_wait: Duration,
    /// How long a request that follows the list of the forges' issues waits
    /// for a change ([`FORGE_ISSUES_FOLLOW_WAIT`] in [`Config::new`], which
    /// tests raise).
    pub forge_issues_follow_wait: Duration,
    /// How long a whole search of the forges' issues takes
    /// ([`FORGE_SEARCH_WAIT`] in [`Config::new`], which tests raise).
    pub forge_search_wait: Duration,
    /// How long a Fleet connection gets to send its `Hello`
    /// ([`HELLO_WAIT`](crate::fleet::HELLO_WAIT)).
    pub fleet_hello_wait: Duration,
    /// How long the daemon runs before it archives a Workspace a pickup left
    /// behind, so an app can connect and say what is open ([`Config::new`]
    /// takes the engine's time between ticks; tests that can't move the clock
    /// give none).
    pub first_archive_after: Duration,
}

/// The programs and addresses an Install or a Sign-in uses. The default is
/// the real ones; tests give fakes, so no test starts a real installer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installs {
    /// Where Homebrew's `brew` may be, in order.
    pub brew_directories: Vec<PathBuf>,
    /// `curl`, for the vendors' install scripts.
    pub curl: PathBuf,
    /// `codesign`, which reads the signature of a downloaded `gh`.
    pub codesign: PathBuf,
    /// `unzip`, which unpacks the `gh` archive.
    pub unzip: PathBuf,
    /// `xcode-select`, which starts macOS's Command Line Tools install.
    pub xcode_select: PathBuf,
    /// The `git` that is Apple's stub until the Command Line Tools are
    /// installed: it asks for them instead of running.
    pub git_stub: PathBuf,
    /// How often git is asked for while the Command Line Tools install.
    pub poll: Duration,
    /// How long a Sign-in gets before it is stopped.
    pub sign_in_limit: Duration,
    /// GitHub's API address for `cli/cli`'s latest release.
    pub gh_release: String,
    /// Where Harness programs are when a test says so; `None` asks the
    /// login shell, as everywhere else.
    pub harness_programs: Vec<(ensemblr_core::HarnessId, PathBuf)>,
}

impl Default for Installs {
    fn default() -> Self {
        Self {
            brew_directories: ensemblr_harness::BREW_DIRECTORIES
                .iter()
                .map(PathBuf::from)
                .collect(),
            curl: PathBuf::from("/usr/bin/curl"),
            codesign: PathBuf::from("/usr/bin/codesign"),
            unzip: PathBuf::from("/usr/bin/unzip"),
            xcode_select: PathBuf::from("/usr/bin/xcode-select"),
            git_stub: PathBuf::from("/usr/bin/git"),
            poll: Duration::from_secs(3),
            sign_in_limit: Duration::from_mins(15),
            gh_release: "https://api.github.com/repos/cli/cli/releases/latest".to_owned(),
            harness_programs: Vec::new(),
        }
    }
}

/// The folder below the data directory that holds Muse Code's private data.
const MUSE_DIRECTORY: &str = "muse";

/// Where each Harness keeps its files on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Homes {
    /// The user's home, where `~/.claude/projects` is.
    pub home: PathBuf,
    /// Codex's home, `$CODEX_HOME` or `~/.codex`.
    pub codex: PathBuf,
    /// Pi's, `$PI_CODING_AGENT_DIR` or `~/.pi/agent`.
    pub pi: PathBuf,
    /// The private data folder Ensemblr's Muse Code Sessions keep theirs in,
    /// `<data>/muse`: the backend passes it, and Moves pack and place from it.
    pub muse: PathBuf,
}

impl Homes {
    /// This daemon's: from its own environment, and Muse's folder below
    /// `data_dir`, the daemon's.
    ///
    /// shortcut: the daemon's environment, not the login shell's that the
    /// Harness probe reads; upgrade when `sessions` hands its backends'
    /// homes out.
    #[must_use]
    pub fn here(data_dir: &Path) -> Self {
        let variable = |name: &str| {
            std::env::var_os(name)
                .filter(|value| Path::new(value).is_absolute())
                .map(PathBuf::from)
        };
        let home = variable("HOME").unwrap_or_else(|| PathBuf::from("/"));
        Self {
            codex: variable("CODEX_HOME").unwrap_or_else(|| home.join(".codex")),
            pi: variable("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi/agent")),
            muse: data_dir.join(MUSE_DIRECTORY),
            home,
        }
    }
}

impl Config {
    /// This configuration with a login shell that sets `environment`,
    /// whose forge variables its children get at once. For tests, which
    /// never run the user's own shell.
    #[must_use]
    pub fn with_login_environment(self, environment: Vec<(OsString, OsString)>) -> Self {
        Self {
            login: LoginEnvironment::fixed(environment),
            ..self
        }
    }

    /// `places`, with this process's `PATH`, and `git` and `gh` found on it.
    #[must_use]
    pub fn new(places: Places) -> Self {
        Self {
            product: Product::development(),
            harness_homes: Homes::here(&places.data_dir),
            places,
            isolation: ensemblr_protocol::places::scratch(),
            path: std::env::var_os("PATH").unwrap_or_default(),
            git: PathBuf::from("git"),
            gh: PathBuf::from("gh"),
            glab: PathBuf::from("glab"),
            git_env: Vec::new(),
            ssh_agent: Arc::default(),
            login: LoginEnvironment::default(),
            fake: None,
            harnesses: true,
            import_memories: false,
            integrations: crate::IntegrationsConfig::default(),
            continue_margin: crate::sessions::CONTINUE_MARGIN,
            tool_gate_hold: ensemblr_harness::TOOL_GATE_HOLD,
            ports: port::PORTS,
            installs: Installs::default(),
            watch_files: true,
            relist_every: crate::sessions::RELIST_EVERY,
            checkpoint_limit: Duration::from_millis(ensemblr_core::checkpoint::CAPTURE_LIMIT_MS),
            issue_choices_wait: ISSUE_CHOICES_WAIT,
            forge_issues_wait: FORGE_ISSUES_WAIT,
            forge_issues_follow_wait: FORGE_ISSUES_FOLLOW_WAIT,
            forge_search_wait: FORGE_SEARCH_WAIT,
            fleet_hello_wait: crate::fleet::HELLO_WAIT,
            first_archive_after: crate::automation::engine::TICK,
        }
    }

    /// This configuration with no file watching. For tests that need no file
    /// events.
    #[must_use]
    pub fn without_file_watching(self) -> Self {
        Self {
            watch_files: false,
            ..self
        }
    }
}
