//! The setup checks (phase 15 §1.4; Ensemblr 0.2 ADR 0014 as ADR 0110
//! changes it): what Ensemblr needs on this computer, each with the fixes
//! the user can take. Most fixes are a command to copy, a page to open or a
//! program to pick, and the user takes them. An Install and a Sign-in the
//! daemon runs after a click (ADR 0199, [`Fix::Install`], [`Fix::SignIn`]),
//! and [`SetupReport::runs`] says how one is going. Every check can be
//! retried, and a warning counts as passing. Ensemblr is ready when at least
//! one Harness is.
//!
//! The daemon runs the checks; [`report`] is the pure part: the roles and
//! the verdict.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::forge::Forge;
use crate::root::{ManagedDir, RootProblem};
use crate::session::HarnessId;

mod runs;

pub use runs::{FixKind, FixRun, Program, RunState, Step, Way, harness_sign_in_ways};

/// One check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "check", content = "harness", rename_all = "snake_case")]
pub enum CheckId {
    /// `config.json` parses, or there is none.
    Config,
    /// The daemon's store opened.
    Store,
    /// The root directory can be used.
    Root,
    /// The login shell's `PATH` was read.
    Shell,
    /// The keyring answers (Linux).
    Keyring,
    /// `git` runs.
    Git,
    /// `gh` runs.
    GhInstalled,
    /// `gh` is signed in to github.com.
    GhSignedIn,
    /// `glab` runs.
    GlabInstalled,
    /// `glab` is signed in to a GitLab host (ADR 0242).
    GlabSignedIn,
    /// A Harness is ready.
    Harness(HarnessId),
    /// A Linear account is connected.
    Linear,
    /// A Kaneo account is connected.
    Kaneo,
}

impl CheckId {
    /// Returns the forge whose installation or sign-in `self` checks, or `None` for other checks.
    #[must_use]
    pub const fn forge(self) -> Option<Forge> {
        match self {
            Self::GhInstalled | Self::GhSignedIn => Some(Forge::Github),
            Self::GlabInstalled | Self::GlabSignedIn => Some(Forge::Gitlab),
            _ => None,
        }
    }
}

/// Where a check stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "problem", rename_all = "snake_case")]
pub enum CheckState {
    /// Not run yet.
    Pending,
    /// Running.
    Running,
    /// It passed.
    Passed,
    /// It passed, with something to know; it counts as passing.
    Warning(CheckProblem),
    /// It failed.
    Failed(CheckProblem),
}

impl CheckState {
    /// Whether it counts as passing: passed, or passed with a warning.
    #[must_use]
    pub const fn passes(&self) -> bool {
        matches!(self, Self::Passed | Self::Warning(_))
    }
}

/// How much a check matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Ensemblr needs it.
    Needed,
    /// One of a group must pass: the Harnesses, while none is ready.
    OneOf,
    /// Nice to have: a feature needs it, or another Harness is ready.
    Optional,
}

/// What a Harness check found, from its readiness (phase 6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum HarnessProblem {
    /// No program on `PATH` and no override.
    NotInstalled,
    /// The program can't be run.
    NotExecutable {
        /// The program.
        path: PathBuf,
    },
    /// Its version couldn't be read.
    VersionUnreadable,
    /// It isn't signed in.
    NotSignedIn,
    /// It offers no model Ensemblr may run (Pi).
    NoModels,
    /// It didn't answer in time.
    ProbeTimedOut,
    /// It answered, but its models couldn't be read.
    ModelsUnreadable,
    /// It runs, at a version older than any its driver was tested with: a
    /// warning. A newer one passes ([`Fact::NewerVersion`]).
    Untested {
        /// Its version.
        version: String,
    },
    /// Its version is older than any Ensemblr can run safely, so no Session
    /// starts (Codex, Muse Code).
    TooOld {
        /// The oldest version that runs.
        needed: String,
    },
}

/// What a check found wrong, as a code (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum CheckProblem {
    /// `config.json` doesn't parse.
    ConfigUnparseable {
        /// The line, from 1.
        line: u32,
        /// The column, from 1.
        column: u32,
    },
    /// The root can't be used.
    Root {
        /// Why.
        problem: RootProblem,
    },
    /// The root's managed folders already hold something: a warning.
    RootShared {
        /// Which.
        dirs: Vec<ManagedDir>,
    },
    /// The login shell's `PATH` couldn't be read, so children get the
    /// daemon's own: a warning.
    ShellFallback,
    /// Under 1 GB free where the store is: a warning.
    LowDisk {
        /// Bytes free.
        free: u64,
    },
    /// The keyring doesn't answer.
    KeyringUnavailable,
    /// The user accepted the weaker store instead: a warning.
    KeyringFallback,
    /// `git` isn't installed.
    GitMissing,
    /// `git` is older than 2.38, which Child worktrees need to merge back
    /// (`git merge-tree --write-tree`): a warning.
    GitOld {
        /// Its version.
        version: String,
    },
    /// `gh` isn't installed.
    GhMissing,
    /// `gh` isn't signed in to github.com.
    GhSignedOut,
    /// `glab` isn't installed.
    GlabMissing,
    /// `glab` is older than `minimum`, the first release whose `auth status
    /// --output json` the daemon reads.
    GlabOld {
        /// The oldest version that works.
        minimum: String,
    },
    /// `glab` is signed in to none of the hosts a Project needs, or to no
    /// host at all.
    GlabSignedOut {
        /// The hosts that need a sign-in; empty when `glab` knows none.
        hosts: Vec<String>,
    },
    /// A Harness isn't ready.
    Harness {
        /// What its readiness says.
        problem: HarnessProblem,
    },
    /// No Linear account is connected: a warning.
    LinearNotConnected,
    /// No Kaneo account is connected: a warning.
    KaneoNotConnected,
    /// A Kaneo account requires another sign-in.
    KaneoReconnect,
    /// The Kaneo instance does not provide the required REST operations.
    KaneoSpecRefused,
    /// No account reaches the claimed Kaneo project.
    KaneoUnreachable {
        /// The claimed project key or id.
        project: String,
    },
    /// Several Kaneo projects have the claimed key, so it names none of them.
    KaneoKeyAmbiguous {
        /// The claimed key.
        key: String,
    },
    /// Linear accounts need connecting again: a warning.
    LinearReconnect {
        /// How many.
        count: u32,
    },
    /// The check's command didn't answer in time.
    TimedOut,
    /// The check's command failed.
    Exited {
        /// Its exit status, if it exited.
        status: Option<i32>,
    },
}

/// A Settings pane, for a fix that opens one and for the app's routes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsPane {
    /// You: General.
    General,
    /// You: Models.
    Models,
    /// You: Harnesses (`app.providers` in the file; phase 15 Q1).
    Harnesses,
    /// You: Memory, what agents remember (ADR 0318).
    Memory,
    /// You: Environment.
    Environment,
    /// You: Git.
    Git,
    /// You: Appearance.
    Appearance,
    /// You: Integrations (phase 14's body).
    Integrations,
    /// You: Environments, the computers the app reaches (phase 19).
    Environments,
    /// You: Automations.
    Automations,
    /// You: Diagnostics.
    Diagnostics,
    /// You: Shortcuts.
    Shortcuts,
    /// You: Experimental.
    Experimental,
    /// You: About.
    About,
    /// Repository: Environment.
    RepoEnvironment,
    /// Repository: Secrets (phase 14's body).
    RepoSecrets,
    /// Repository: Issues, the Linear and Kaneo links (ADR 0278).
    RepoIssues,
    /// Repository: Memory, what agents remember about it (ADR 0318).
    RepoMemory,
    /// Repository: Automations.
    RepoAutomations,
    /// Repository: Git.
    RepoGit,
    /// Repository: Scripts.
    RepoScripts,
    /// Repository: Settings file.
    RepoSettingsFile,
    /// Repository: Actions.
    RepoActions,
    /// Repository: Security.
    RepoSecurity,
}

impl SettingsPane {
    /// The You panes, in the nav's order.
    pub const YOU: [Self; 14] = [
        Self::General,
        Self::Models,
        Self::Harnesses,
        Self::Memory,
        Self::Environment,
        Self::Git,
        Self::Appearance,
        Self::Integrations,
        Self::Environments,
        Self::Automations,
        Self::Diagnostics,
        Self::Shortcuts,
        Self::Experimental,
        Self::About,
    ];

    /// The Repository panes, in the nav's order.
    pub const REPO: [Self; 10] = [
        Self::RepoEnvironment,
        Self::RepoSecrets,
        Self::RepoIssues,
        Self::RepoMemory,
        Self::RepoAutomations,
        Self::RepoGit,
        Self::RepoScripts,
        Self::RepoSettingsFile,
        Self::RepoActions,
        Self::RepoSecurity,
    ];

    /// Whether it is about one Project.
    #[must_use]
    pub fn is_repo(self) -> bool {
        Self::REPO.contains(&self)
    }

    /// Whether it shows one Environment's own settings, so Settings can show
    /// another Environment's in it. The rest are this app's (its look, keys,
    /// the Environments list, sign-ins, diagnostics, About) or a Project's,
    /// read where the Project lives.
    #[must_use]
    pub const fn per_environment(self) -> bool {
        matches!(
            self,
            Self::General
                | Self::Models
                | Self::Harnesses
                | Self::Environment
                | Self::Git
                | Self::Experimental
        )
    }
}

/// A way to fix a check. The app copies, opens or asks for most; an Install
/// and a Sign-in the daemon runs when the user clicks (ADR 0199).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fix", rename_all = "snake_case")]
pub enum Fix {
    /// Copy a command to run in a terminal.
    Copy {
        /// The command.
        command: String,
    },
    /// Open a page.
    OpenUrl {
        /// Its address.
        url: String,
    },
    /// Open a Settings pane.
    OpenPane {
        /// Which.
        pane: SettingsPane,
    },
    /// Open a file.
    OpenFile {
        /// Which.
        path: PathBuf,
    },
    /// Pick a Harness's program.
    ChooseExecutable {
        /// Which Harness.
        harness: HarnessId,
    },
    /// Pick another root.
    ChooseRoot,
    /// The daemon runs the program's own installer (macOS). It never needs
    /// an administrator password.
    Install {
        /// Which program.
        program: Program,
        /// The ways to do it, the one to use first. Homebrew's is there only
        /// when Homebrew is found.
        ways: Vec<Step>,
        /// The command for the user to copy when it fails, or where they
        /// would rather run it themselves.
        copy: String,
    },
    /// The daemon starts the program's own sign-in and waits for it to end.
    /// The program keeps the credential; Ensemblr never sees it.
    SignIn {
        /// Which program.
        program: Program,
        /// The ways to do it, the default account first; Claude Code's
        /// Anthropic Console account follows.
        ways: Vec<Step>,
        /// The command for the user to copy when it fails.
        copy: String,
        /// The host a GitLab sign-in is for, unquoted. `None` for every
        /// other program, where no Project names a host, and from a daemon
        /// older than this field.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        host: Option<String>,
    },
}

/// Something a check found, shown under it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "fact", content = "value", rename_all = "snake_case")]
pub enum Fact {
    /// A version.
    Version(String),
    /// A Harness's version, newer than any its driver was tested with
    /// (ADR 0228). It takes [`Fact::Version`]'s place.
    NewerVersion(String),
    /// The program that ran.
    Program(PathBuf),
    /// The forge CLI’s global git transport setting, when available.
    GitProtocol(String),
    /// A place.
    Path(PathBuf),
    /// A size.
    Bytes(u64),
    /// Who a program is signed in as: an account's email or login. The app
    /// shows it; the diagnostics bundle leaves it out (ADR 0050).
    Account(String),
    /// The accounts a forge CLI is signed in to, one per host (ADR 0240, 0242, 0245).
    /// The diagnostics bundle leaves the users out, as for
    /// [`Fact::Account`].
    Accounts(Vec<HostAccount>),
}

/// Where a forge CLI got the token it uses for a host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum TokenSource {
    /// The CLI's own store: its config file or the keyring.
    Stored,
    /// A variable of the login shell, such as `GITLAB_TOKEN`; signing out in
    /// the CLI doesn't change what Ensemblr uses (ADR 0240).
    Environment {
        /// The variable's name.
        variable: String,
    },
}

/// One account a forge CLI is signed in to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostAccount {
    /// The host, `gitlab.com`.
    pub host: String,
    /// The user's login on it; `None` when the CLI didn't say.
    pub user: Option<String>,
    /// Where the token comes from.
    pub source: TokenSource,
}

/// One check as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    /// Which.
    pub id: CheckId,
    /// Where it stands.
    pub state: CheckState,
    /// How much it matters, after [`report`].
    pub role: Role,
    /// Whether this check applies to the Projects and available forges.
    #[serde(default = "relevant_by_default")]
    pub relevant: bool,
    /// What the user can do, when it didn't pass.
    pub fixes: Vec<Fix>,
    /// What it found.
    pub facts: Vec<Fact>,
    /// When it last finished, in ms since the epoch.
    pub checked_at_ms: Option<u64>,
}

/// Every check and whether Ensemblr is ready.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupReport {
    /// At least one Harness check passes (ADR 0110).
    pub ready: bool,
    /// At least one forge has both its CLI and sign-in checks passing.
    #[serde(default)]
    pub forge_ready: bool,
    /// The checks, in the order the app shows them.
    pub checks: Vec<Check>,
    /// The Installs and Sign-ins the daemon is running, and the ones that
    /// failed and have not been cleared: at most one per [`Program`] and
    /// [`FixKind`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<FixRun>,
}

/// Returns `checks` with roles, relevance for the resolved Project `forges`,
/// and readiness verdicts: with a Harness ready,
/// the others are [`Role::Optional`]; with none, every Harness check is
/// [`Role::OneOf`]. Nothing but the Harnesses decides `ready`.
#[must_use]
pub fn report(checks: Vec<Check>, forges: &[Forge]) -> SetupReport {
    let github_ready = forge_passes(&checks, CheckId::GhInstalled, CheckId::GhSignedIn);
    let gitlab_ready = forge_passes(&checks, CheckId::GlabInstalled, CheckId::GlabSignedIn);
    let forge_ready = github_ready || gitlab_ready;
    let github_relevant = forges.contains(&Forge::Github) || github_ready || !forge_ready;
    let gitlab_relevant = forges.contains(&Forge::Gitlab) || gitlab_ready || !forge_ready;
    let ready = checks
        .iter()
        .any(|check| matches!(check.id, CheckId::Harness(_)) && check.state.passes());
    let checks = checks
        .into_iter()
        .map(|check| Check {
            role: role(&check, ready),
            relevant: match check.id.forge() {
                Some(Forge::Github) => github_relevant,
                Some(Forge::Gitlab) => gitlab_relevant,
                None => true,
            },
            ..check
        })
        .collect();
    SetupReport {
        ready,
        forge_ready,
        checks,
        runs: Vec::new(),
    }
}

/// Returns whether both `installed` and `signed_in` pass in `checks`.
fn forge_passes(checks: &[Check], installed: CheckId, signed_in: CheckId) -> bool {
    [installed, signed_in].iter().all(|id| {
        checks
            .iter()
            .any(|check| check.id == *id && check.state.passes())
    })
}

/// Returns the relevance of checks received before relevance was on the wire.
const fn relevant_by_default() -> bool {
    true
}

/// How much `check` matters, once it is known whether a Harness is ready.
const fn role(check: &Check, ready: bool) -> Role {
    match check.id {
        CheckId::Harness(_) if ready && !check.state.passes() => Role::Optional,
        CheckId::Harness(_) => Role::OneOf,
        CheckId::Config | CheckId::Store | CheckId::Root | CheckId::Shell | CheckId::Git => {
            Role::Needed
        }
        CheckId::Keyring
        | CheckId::GhInstalled
        | CheckId::GhSignedIn
        | CheckId::GlabInstalled
        | CheckId::GlabSignedIn
        | CheckId::Linear
        | CheckId::Kaneo => Role::Optional,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Check, CheckId, CheckProblem, CheckState, Fix, HarnessProblem, Program, Role, SetupReport,
        Step, Way, report,
    };
    use crate::session::HarnessId;

    fn check(id: CheckId, state: CheckState) -> Check {
        Check {
            id,
            state,
            role: Role::Needed,
            relevant: true,
            fixes: Vec::new(),
            facts: Vec::new(),
            checked_at_ms: None,
        }
    }

    fn missing() -> CheckState {
        CheckState::Failed(CheckProblem::Harness {
            problem: HarnessProblem::NotInstalled,
        })
    }

    fn harnesses(codex: CheckState) -> Vec<Check> {
        vec![
            check(CheckId::Git, CheckState::Passed),
            check(
                CheckId::GhSignedIn,
                CheckState::Failed(CheckProblem::GhSignedOut),
            ),
            check(CheckId::Harness(HarnessId::ClaudeCode), missing()),
            check(CheckId::Harness(HarnessId::Codex), codex),
            check(CheckId::Harness(HarnessId::Pi), missing()),
        ]
    }

    fn roles(report: &SetupReport) -> Vec<Role> {
        report.checks.iter().map(|check| check.role).collect()
    }

    /// Checks relevance for ready pairs and resolved Project forges.
    #[test]
    fn forge_relevance_follows_ready_pairs_and_project_forges() {
        use crate::forge::Forge::{Github, Gitlab};

        for (github, gitlab, forges, expected) in [
            (true, false, vec![], [true, false]),
            (false, true, vec![], [false, true]),
            (true, true, vec![], [true, true]),
            (false, false, vec![], [true, true]),
            (true, false, vec![Gitlab], [true, true]),
            (false, true, vec![Github], [true, true]),
            (true, true, vec![Github], [true, true]),
            (true, true, vec![Gitlab], [true, true]),
            (true, true, vec![Github, Gitlab], [true, true]),
        ] {
            let checks = [
                (CheckId::GhInstalled, github),
                (CheckId::GhSignedIn, github),
                (CheckId::GlabInstalled, gitlab),
                (CheckId::GlabSignedIn, gitlab),
                (CheckId::Git, true),
            ]
            .map(|(id, passes)| {
                check(
                    id,
                    if passes {
                        CheckState::Passed
                    } else {
                        CheckState::Pending
                    },
                )
            });
            let report = report(checks.to_vec(), &forges);
            assert_eq!(report.forge_ready, github || gitlab);
            assert!(!report.ready);
            assert_eq!(
                report
                    .checks
                    .iter()
                    .map(|check| check.relevant)
                    .collect::<Vec<_>>(),
                [expected[0], expected[0], expected[1], expected[1], true]
            );
        }
        let partial = report(vec![check(CheckId::GhSignedIn, CheckState::Passed)], &[]);
        assert!(!partial.forge_ready);
    }

    /// Checks the additive fact's wire shape and compatibility of older account facts.
    #[test]
    fn git_protocol_and_legacy_account_facts_round_trip() {
        for (fact, json) in [
            (
                super::Fact::GitProtocol("ssh".into()),
                r#"{"fact":"git_protocol","value":"ssh"}"#,
            ),
            (
                super::Fact::Account("octocat".into()),
                r#"{"fact":"account","value":"octocat"}"#,
            ),
        ] {
            assert_eq!(serde_json::to_string(&fact).unwrap(), json);
            assert_eq!(serde_json::from_str::<super::Fact>(json).unwrap(), fact);
        }
    }

    #[test]
    fn old_setup_wire_defaults_keep_checks_relevant_and_forge_unready() {
        let json = r#"{"ready":true,"checks":[{"id":{"check":"git"},"state":{"state":"passed"},"role":"needed","fixes":[],"facts":[],"checked_at_ms":null}]}"#;
        let old: SetupReport = serde_json::from_str(json).unwrap();
        assert!(old.checks[0].relevant);
        assert!(!old.forge_ready);
        assert_eq!(
            serde_json::from_str::<SetupReport>(&serde_json::to_string(&old).unwrap()).unwrap(),
            old
        );
    }

    #[test]
    fn one_ready_harness_makes_the_others_optional() {
        let report = report(harnesses(CheckState::Passed), &[]);

        assert!(report.ready);
        assert_eq!(
            roles(&report),
            [
                Role::Needed,
                Role::Optional,
                Role::Optional,
                Role::OneOf,
                Role::Optional
            ]
        );
    }

    #[test]
    fn no_harness_promotes_every_harness_check() {
        let report = report(harnesses(missing()), &[]);

        assert!(!report.ready);
        assert_eq!(&roles(&report)[2..], [Role::OneOf; 3]);
    }

    #[test]
    fn a_warning_counts_as_passing() {
        let untested = CheckState::Warning(CheckProblem::Harness {
            problem: HarnessProblem::Untested {
                version: "0.99.0".to_owned(),
            },
        });

        assert!(untested.passes());
        assert!(report(harnesses(untested), &[]).ready);
    }

    #[test]
    fn an_install_and_a_sign_in_go_on_the_wire_and_an_old_report_still_reads() {
        let install = Fix::Install {
            program: Program::Harness(HarnessId::ClaudeCode),
            ways: vec![Step {
                way: Way::Vendor,
                runs: "curl -fsSL https://claude.ai/install.sh | bash".to_owned(),
                from: "Anthropic's install script".to_owned(),
            }],
            copy: "curl -fsSL https://claude.ai/install.sh | bash".to_owned(),
        };

        let json = serde_json::to_value(&install).unwrap();

        assert_eq!(json["fix"], "install");
        assert_eq!(serde_json::from_value::<Fix>(json).unwrap(), install);
        // A report from before `runs` existed has none.
        let old = r#"{"ready":false,"checks":[]}"#;
        assert_eq!(serde_json::from_str::<SetupReport>(old).unwrap().runs, []);
        let none = serde_json::to_string(&SetupReport::default()).unwrap();
        assert!(!none.contains("runs"));
    }

    #[test]
    fn nothing_but_a_harness_decides_ready() {
        let mut checks = harnesses(missing());
        checks.push(check(CheckId::Linear, CheckState::Passed));

        assert!(!report(checks, &[]).ready);
        assert!(!report(Vec::new(), &[]).ready);
    }
}
