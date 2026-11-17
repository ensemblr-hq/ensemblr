//! What the daemon runs with: its places, the `PATH`, programs and git
//! variables its children get, and which Harnesses it offers.
//! Tests point every place at a temporary directory and put a fake `gh`
//! first on `PATH`.

use std::ffi::OsString;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ensemblr_core::paths::Places;
use ensemblr_core::port;
use ensemblr_core::product::Product;
use ensemblr_fake_harness::FakeConfig;

/// Environment variables to set (`Some`) or remove (`None`).
pub(crate) type EnvChanges = Vec<(OsString, Option<OsString>)>;

/// The daemon's configuration.
#[derive(Debug, Clone)]
pub struct Config {
    /// The identity injected by the production entry point or a test.
    pub product: Product,
    /// Where it keeps everything (ADR 0106).
    pub places: Places,
    /// The `PATH` every child gets: this process's, to which the daemon's
    /// binary appends where installers, Nix and Homebrew put programs
    /// (`ensemblr_harness::with_install_directories`). Terminals get the
    /// login shell's instead.
    pub path: OsString,
    /// The `git` program.
    pub git: PathBuf,
    /// The `gh` program.
    pub gh: PathBuf,
    /// Variables every `git` command gets on top, such as tests'
    /// `GIT_AUTHOR_*`, `GIT_COMMITTER_*` and `GIT_CONFIG_GLOBAL`.
    pub git_env: Vec<(OsString, OsString)>,
    /// The SSH agent the user's login shell uses, as variables to set
    /// (`Some`) or remove (`None`), which every child `spawn::command`
    /// starts and every terminal gets once `spawn::adopt_login_agent` has
    /// asked. Unset until then, and in a daemon that runs none of the
    /// user's own programs.
    pub ssh_agent: Arc<OnceLock<EnvChanges>>,
    /// The fake Harness, which runs the `fake/<script>` models (phase 5).
    /// `None`, the default, refuses them with `harness_unavailable`;
    /// `main.rs` sets it only under `ENSEMBLR_NEXT_FAKE_HARNESS=1`
    /// ([`crate::fake_from_env`]).
    pub fake: Option<FakeConfig>,
    /// Whether it looks for Claude Code, Codex and Pi (phase 6). `true` in
    /// [`Config::new`]; tests set it `false`, and `main.rs` under
    /// `ENSEMBLR_NEXT_HARNESSES=0`, so they never start the user's own
    /// agents, their hooks or their MCP servers. A daemon that runs the
    /// fake runs only the fake either way.
    pub harnesses: bool,
    /// Where Linear is and which store secrets go to (phase 14). The
    /// default reaches nothing and keeps secrets in memory; `main.rs` sets
    /// [`crate::IntegrationsConfig::production`].
    pub integrations: crate::IntegrationsConfig,
    /// How long a tool call's gate may wait for the user before the daemon
    /// refuses it: [`ensemblr_harness::TOOL_GATE_HOLD`], which tests
    /// shorten.
    pub tool_gate_hold: Duration,
    /// Where Claude Code, Codex and Pi keep their transcripts on this
    /// Machine, which a Move reads and writes (ADR 0194). Tests point them
    /// at temporary directories so nothing reads the user's.
    pub harness_homes: Homes,
    /// The ports new Workspaces get: [`port::PORTS`] in [`Config::new`];
    /// `main.rs` reads the Channel's port range variable (ADR 0196). A
    /// Workspace keeps the port it has.
    pub ports: RangeInclusive<u16>,
}

/// Where each Harness keeps its files on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Homes {
    /// The user's home, where `~/.claude/projects` is.
    pub home: PathBuf,
    /// Codex's home, `$CODEX_HOME` or `~/.codex`.
    pub codex: PathBuf,
    /// Pi's, `$PI_CODING_AGENT_DIR` or `~/.pi/agent`.
    pub pi: PathBuf,
}

impl Homes {
    /// This daemon's: from its own environment.
    ///
    /// shortcut: the daemon's environment, not the login shell's that the
    /// Harness probe reads; upgrade when `sessions` hands its backends'
    /// homes out.
    #[must_use]
    pub fn here() -> Self {
        let variable = |name: &str| {
            std::env::var_os(name)
                .filter(|value| Path::new(value).is_absolute())
                .map(PathBuf::from)
        };
        let home = variable("HOME").unwrap_or_else(|| PathBuf::from("/"));
        Self {
            codex: variable("CODEX_HOME").unwrap_or_else(|| home.join(".codex")),
            pi: variable("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi/agent")),
            home,
        }
    }
}

impl Config {
    /// `places`, with this process's `PATH`, and `git` and `gh` found on it.
    #[must_use]
    pub fn new(places: Places) -> Self {
        Self {
            product: Product::development(),
            places,
            path: std::env::var_os("PATH").unwrap_or_default(),
            git: PathBuf::from("git"),
            gh: PathBuf::from("gh"),
            git_env: Vec::new(),
            ssh_agent: Arc::default(),
            fake: None,
            harnesses: true,
            integrations: crate::IntegrationsConfig::default(),
            tool_gate_hold: ensemblr_harness::TOOL_GATE_HOLD,
            harness_homes: Homes::here(),
            ports: port::PORTS,
        }
    }
}
