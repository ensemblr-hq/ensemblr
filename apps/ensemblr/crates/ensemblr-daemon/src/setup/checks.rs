//! Each check's work: the groups that run in one task (`gh --version`
//! then `gh auth status`; the three Harnesses from one probe), the command
//! checks with their timeout, and what each finds as an [`Outcome`].

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::HarnessId;
use ensemblr_core::config;
use ensemblr_core::integrations::IssueLink;
use ensemblr_core::root::{RootProblem, RootVerdict};
use ensemblr_core::setup::{CheckId, CheckProblem, CheckState, Fact, Fix};
use ensemblr_core::worktree::supports_merge_tree;
use ensemblr_protocol::places::physical;
use ensemblr_protocol::{
    HarnessInfo, Readiness, Request, RequestId, Response, ServerFrame, Update,
};
use tokio::sync::mpsc;

use super::accounts;
use super::fixes::{self, Offer};
use crate::config::Config;
use crate::integrations::kaneo::{claim_problems, repository_claims};
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::shared::Shared;
use crate::{sessions, spawn};

/// How long a check's command may take.
const TIMEOUT: Duration = Duration::from_secs(10);

/// The most of a command's output the bundle keeps.
const OUTPUT_MAX: usize = 4096;

/// How long the start's Harness checks wait for the start's probe, as
/// a Session's start does.
const PROBE_PATIENCE: Duration = Duration::from_secs(20);

/// How many summaries frames the start's wait for the probe holds; the
/// hub keeps the rest for later, and only the Harnesses' matter.
const FRAMES: usize = 16;

/// Under this much free space where the store is, the store check warns.
const LOW_DISK: u64 = 1 << 30;

/// What one run of a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Outcome {
    /// Where it stands.
    pub(crate) state: CheckState,
    /// What the user can do about it.
    pub(crate) fixes: Vec<Fix>,
    /// What it found.
    pub(crate) facts: Vec<Fact>,
    /// What its command printed, trimmed, for the bundle.
    pub(crate) output: Option<String>,
}

impl Outcome {
    /// Passed, with `facts`.
    pub(crate) const fn passed(facts: Vec<Fact>) -> Self {
        Self {
            state: CheckState::Passed,
            fixes: Vec::new(),
            facts,
            output: None,
        }
    }

    /// Failed with `problem`, which `fixes` fix.
    pub(crate) const fn failed(problem: CheckProblem, fixes: Vec<Fix>) -> Self {
        Self {
            state: CheckState::Failed(problem),
            fixes,
            facts: Vec::new(),
            output: None,
        }
    }

    /// Not known yet.
    pub(crate) const fn pending() -> Self {
        Self {
            state: CheckState::Pending,
            fixes: Vec::new(),
            facts: Vec::new(),
            output: None,
        }
    }

    fn with_output(self, output: Option<String>) -> Self {
        Self { output, ..self }
    }
}

/// The checks that run in one task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    Config,
    Store,
    Root,
    Git,
    Gh,
    Glab,
    Harnesses,
    Linear,
    Kaneo,
}

impl Group {
    /// Every group that runs something: the shell, the keyring and Linear
    /// wait for their phases.
    pub(super) const ALL: [Self; 9] = [
        Self::Config,
        Self::Store,
        Self::Root,
        Self::Git,
        Self::Gh,
        Self::Glab,
        Self::Harnesses,
        Self::Linear,
        Self::Kaneo,
    ];

    /// Returns whether `id` belongs to this command group, using its forge ownership.
    pub(super) const fn holds(self, id: CheckId) -> bool {
        matches!(
            (self, id.forge()),
            (Self::Gh, Some(ensemblr_core::forge::Forge::Github))
                | (Self::Glab, Some(ensemblr_core::forge::Forge::Gitlab))
        ) || matches!(
            (self, id),
            (Self::Config, CheckId::Config)
                | (Self::Store, CheckId::Store | CheckId::Keyring)
                | (Self::Root, CheckId::Root)
                | (Self::Git, CheckId::Git)
                | (Self::Harnesses, CheckId::Harness(_))
                | (Self::Linear, CheckId::Linear)
                | (Self::Kaneo, CheckId::Kaneo)
        )
    }

    /// Runs the group's checks `ids`: what each found.
    pub(super) async fn run(
        self,
        shared: &Arc<Shared>,
        ids: &[CheckId],
        probe: bool,
    ) -> Vec<(CheckId, Outcome)> {
        let config = &shared.config;
        match self {
            Self::Config => vec![(CheckId::Config, config_file(&config.places.config_file()))],
            Self::Store => {
                let mut found = vec![(CheckId::Store, store(&config.places.database()))];
                if ids.contains(&CheckId::Keyring) {
                    found.push((
                        CheckId::Keyring,
                        crate::integrations::keyring::check(shared).await,
                    ));
                }
                found
            }
            Self::Root => vec![(CheckId::Root, root(shared).await)],
            Self::Git => vec![(CheckId::Git, git(config).await)],
            Self::Gh => gh(config, offer(config).await).await,
            Self::Glab => glab(shared, offer(config).await, probe).await,
            Self::Harnesses => harnesses(shared, ids, probe, offer(config).await).await,
            Self::Linear => vec![(CheckId::Linear, linear(shared))],
            Self::Kaneo => vec![(CheckId::Kaneo, kaneo(shared, repository_claims(shared)))],
        }
    }
}

/// What a Fix can offer on this Mac: Homebrew's way when `brew` is found.
async fn offer(config: &Config) -> Offer {
    let brew = cfg!(target_os = "macos")
        && ensemblr_harness::find_brew_in(&config.installs.brew_directories)
            .await
            .is_some();
    Offer { brew }
}

/// A Linear account is connected (phase 14): a warning, never a block, for
/// the daemon in `shared`.
fn linear(shared: &Shared) -> Outcome {
    let problem = crate::integrations::tracker::TrackerRegistry::implementations()[0]
        .check(shared)
        .into_iter()
        .next();
    tracker_outcome(problem)
}

/// A tracker's Setup outcome from `problem`, the first its check found: passed
/// with none, else a warning with a fix that opens Integrations.
fn tracker_outcome(problem: Option<CheckProblem>) -> Outcome {
    let Some(problem) = problem else {
        return Outcome::passed(Vec::new());
    };
    Outcome {
        state: CheckState::Warning(problem),
        fixes: vec![Fix::OpenPane {
            pane: ensemblr_core::setup::SettingsPane::Integrations,
        }],
        facts: Vec::new(),
        output: None,
    }
}

/// `config.json` parses, or there is none.
fn config_file(path: &Path) -> Outcome {
    let open = || {
        vec![Fix::OpenFile {
            path: path.to_owned(),
        }]
    };
    match std::fs::read_to_string(path) {
        Ok(text) => match config::parse(&text) {
            Ok(_) => Outcome::passed(vec![Fact::Path(path.to_owned())]),
            Err(config::Unparseable { line, column }) => {
                Outcome::failed(CheckProblem::ConfigUnparseable { line, column }, open())
            }
        },
        Err(error) if error.kind() == ErrorKind::NotFound => {
            Outcome::passed(vec![Fact::Path(path.to_owned())])
        }
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read config.json");
            Outcome::failed(CheckProblem::Exited { status: None }, open())
        }
    }
}

/// The store opened: the daemon answers at all. It warns when the disk
/// under it is nearly full.
fn store(database: &Path) -> Outcome {
    let size = std::fs::metadata(database).map_or(0, |metadata| metadata.len());
    let facts = vec![Fact::Path(database.to_owned()), Fact::Bytes(size)];
    let free = database
        .parent()
        .and_then(|dir| rustix::fs::statvfs(dir).ok())
        .map(|stat| stat.f_bavail.saturating_mul(stat.f_frsize));
    match free {
        Some(free) if free < LOW_DISK => Outcome {
            state: CheckState::Warning(CheckProblem::LowDisk { free }),
            ..Outcome::passed(facts)
        },
        _ => Outcome::passed(facts),
    }
}

/// The file in the data directory that names a root adopted from Ensemblr
/// 0.2, written by the 0.3 releases that could still adopt one (ADR 0295).
const ADOPTED_ROOT: &str = "cutover-applied";

/// Whether `data_dir` records `root` as adopted from Ensemblr 0.2, so that it
/// may hold content of its own. A missing or unreadable record reads as not
/// adopted.
fn adopted(data_dir: &Path, root: &Path) -> bool {
    #[derive(serde::Deserialize)]
    struct Record {
        root: PathBuf,
    }
    crate::files::read_small_text(&data_dir.join(ADOPTED_ROOT), crate::files::SMALL_FILE_MAX)
        .and_then(|text| serde_json::from_str::<Record>(&text).ok())
        .is_some_and(|record| record.root == root.canonicalize().unwrap_or_else(|_| physical(root)))
}

/// The root in use, the one the user chose if they did, judged as a new one
/// would be by `root::disk_verdict`. A root that holds Ensemblr's own
/// Projects is in use, not shared, and a root adopted from Ensemblr 0.2 may
/// hold content of its own. Until the disk check answers, the outcome stays
/// pending.
async fn root(shared: &Arc<Shared>) -> Outcome {
    let path = crate::root::current(shared);
    let checking = Arc::clone(shared);
    let judged = path.clone();
    let verdict = tokio::task::spawn_blocking(move || {
        match crate::root::disk_verdict(&judged, &checking.config.isolation) {
            RootVerdict::Refused {
                problem: RootProblem::UnmanagedContent { .. },
            } if adopted(&checking.config.places.data_dir, &judged) => RootVerdict::Usable,
            verdict => verdict,
        }
    })
    .await;
    let Ok(verdict) = verdict else {
        return Outcome::pending();
    };
    let ours = {
        let records = shared.state.records();
        !records.projects.is_empty() || !records.workspaces.is_empty()
    };
    match verdict {
        RootVerdict::Usable => Outcome::passed(vec![Fact::Path(path)]),
        RootVerdict::Shared { .. } if ours => Outcome::passed(vec![Fact::Path(path)]),
        RootVerdict::Shared { dirs } => Outcome {
            state: CheckState::Warning(CheckProblem::RootShared { dirs }),
            ..Outcome::passed(vec![Fact::Path(path)])
        },
        RootVerdict::Refused { problem } => Outcome {
            facts: vec![Fact::Path(path)],
            ..Outcome::failed(CheckProblem::Root { problem }, vec![Fix::ChooseRoot])
        },
    }
}

/// `git --version`.
async fn git(config: &Config) -> Outcome {
    if git_is_stub(config).await {
        return Outcome::failed(CheckProblem::GitMissing, fixes::git());
    }
    match command(config, &config.git, ["--version"]).await {
        Ok(ran) if ran.status == Some(0) => {
            let version = version(&ran.text);
            let old = !supports_merge_tree(&ran.text);
            let facts = version.clone().map(Fact::Version).into_iter().collect();
            let mut outcome = Outcome::passed(facts);
            if let (true, Some(version)) = (old, version) {
                outcome.state = CheckState::Warning(CheckProblem::GitOld { version });
            }
            outcome.with_output(Some(ran.text))
        }
        Ok(ran) => Outcome::failed(CheckProblem::Exited { status: ran.status }, Vec::new())
            .with_output(Some(ran.text)),
        Err(NotRun::Missing) => Outcome::failed(CheckProblem::GitMissing, fixes::git()),
        Err(NotRun::Problem(problem)) => Outcome::failed(problem, Vec::new()),
    }
}

/// Whether the `git` that would run is Apple's stub, which only asks for the
/// Command Line Tools (and can raise its dialog on every run). Found without
/// running it: `xcode-select -p` fails until the tools are there. macOS
/// only; a `git` from anywhere else (Homebrew, Nix) is never the stub.
pub(super) async fn git_is_stub(config: &Config) -> bool {
    if !cfg!(target_os = "macos") {
        return false;
    }
    let resolved = if config.git.is_absolute() {
        Some(config.git.clone())
    } else {
        std::env::split_paths(&config.path)
            .map(|directory| directory.join(&config.git))
            .find(|candidate| candidate.is_file())
    };
    if resolved.as_deref() != Some(config.installs.git_stub.as_path()) {
        return false;
    }
    let tools = tokio::process::Command::new(&config.installs.xcode_select)
        .arg("-p")
        .stdin(std::process::Stdio::null())
        .output();
    !matches!(tokio::time::timeout(TIMEOUT, tools).await, Ok(Ok(out)) if out.status.success())
}

/// Returns GitHub installation and sign-in outcomes under `config`, with
/// installation `offer` as the fix when gh is missing.
async fn gh(config: &Config, offer: Offer) -> Vec<(CheckId, Outcome)> {
    let installed = match command(config, &config.gh, ["--version"]).await {
        Ok(ran) if ran.status == Some(0) => {
            let facts = forge_facts(config, &config.gh, version(&ran.text));
            Outcome::passed(facts).with_output(Some(ran.text))
        }
        Ok(ran) => Outcome::failed(CheckProblem::Exited { status: ran.status }, Vec::new())
            .with_output(Some(ran.text)),
        Err(NotRun::Missing) => Outcome::failed(CheckProblem::GhMissing, fixes::gh(offer)),
        Err(NotRun::Problem(problem)) => Outcome::failed(problem, Vec::new()),
    };
    let (installed, signed_in) = if installed.state.passes() {
        tokio::join!(
            with_git_protocol(config, &config.gh, installed),
            signed_in(config)
        )
    } else {
        let signed_in = Outcome {
            output: None,
            ..installed.clone()
        };
        (installed, signed_in)
    };
    vec![
        (CheckId::GhInstalled, installed),
        (CheckId::GhSignedIn, signed_in),
    ]
}

/// Returns the version `found` and executable path for `program` under `config`.
fn forge_facts(config: &Config, program: &Path, found: Option<String>) -> Vec<Fact> {
    let resolved =
        crate::gh::resolve_program(config, program).unwrap_or_else(|| program.to_owned());
    found
        .map(Fact::Version)
        .into_iter()
        .chain(std::iter::once(Fact::Program(resolved)))
        .collect()
}

/// Returns `installed` with the optional global git protocol of `program` under `config`.
/// Only successful stdout containing a supported transport becomes a fact.
async fn with_git_protocol(config: &Config, program: &Path, installed: Outcome) -> Outcome {
    let args = if program == config.glab {
        vec!["config", "get", "git_protocol", "--global"]
    } else {
        vec!["config", "get", "git_protocol"]
    };
    let protocol = command(config, program, args)
        .await
        .ok()
        .filter(|ran| ran.status == Some(0))
        .map(|ran| ran.stdout.trim().to_owned())
        .filter(|protocol| matches!(protocol.as_str(), "https" | "ssh"))
        .map(Fact::GitProtocol);
    Outcome {
        facts: installed.facts.into_iter().chain(protocol).collect(),
        ..installed
    }
}

/// Returns the active github.com sign-in outcome under `config` from `gh auth status`.
async fn signed_in(config: &Config) -> Outcome {
    let args = ["auth", "status", "--hostname", "github.com", "--active"];
    match command(config, &config.gh, args).await {
        Ok(ran) if ran.status == Some(0) => {
            let facts = accounts::gh_account(&ran.text).into_iter().collect();
            Outcome::passed(facts).with_output(Some(ran.text))
        }
        Ok(ran) => Outcome::failed(CheckProblem::GhSignedOut, fixes::gh_sign_in())
            .with_output(Some(ran.text)),
        Err(NotRun::Missing) => {
            Outcome::failed(CheckProblem::GhMissing, fixes::gh(Offer::default()))
        }
        Err(NotRun::Problem(problem)) => Outcome::failed(problem, Vec::new()),
    }
}

/// The Harnesses `ids` names, from phase 6's readiness: probed again with
/// `probe`, else as the start's probe found them once it has.
async fn harnesses(
    shared: &Arc<Shared>,
    ids: &[CheckId],
    probe: bool,
    offer: Offer,
) -> Vec<(CheckId, Outcome)> {
    let infos = if probe {
        match Box::pin(sessions::handle(shared, Request::ProbeHarnesses)).await {
            Ok(Response::Harnesses { harnesses }) => harnesses,
            _ => shared.live.hub.harnesses(),
        }
    } else {
        probed(shared).await
    };
    let mut found = Vec::new();
    for (id, harness) in ids.iter().filter_map(|id| match id {
        CheckId::Harness(harness) => Some((*id, *harness)),
        _ => None,
    }) {
        let info = infos.iter().find(|info| info.harness == harness);
        let mut outcome = fixes::harness(harness, info, offer);
        if harness == HarnessId::ClaudeCode && outcome.state.passes() {
            let program = info.and_then(|info| info.program.as_deref());
            if let Some(account) = accounts::claude_account_of(program).await {
                outcome.facts.push(account);
            }
        }
        found.push((id, outcome));
    }
    found
}

/// The Harnesses once the start's probe has found each, or after
/// [`PROBE_PATIENCE`]: the hub's, followed through an internal summaries
/// subscription only until then.
async fn probed(shared: &Arc<Shared>) -> Vec<HarnessInfo> {
    let looks = shared.config.harnesses || shared.config.fake.is_some();
    let unsettled = |infos: &[HarnessInfo]| {
        (looks && infos.is_empty())
            || infos
                .iter()
                .any(|info| matches!(info.readiness, Readiness::Unprobed))
    };
    let hub = &shared.live.hub;
    let (frames, mut received) = mpsc::channel(FRAMES);
    let connection = ConnectionId(u64::MAX);
    let subscription = RequestId(u64::MAX);
    let _start = hub.subscribe_summaries(Subscriber::new(
        subscription,
        Outbox::new(connection, frames),
    ));
    // After subscribing: a probe that ended just before is seen here.
    if unsettled(&hub.harnesses()) {
        let settled = async {
            while let Some(frame) = received.recv().await {
                if let ServerFrame::Update {
                    update: Update::HarnessesChanged { harnesses },
                    ..
                } = frame
                    && !unsettled(&harnesses)
                {
                    return;
                }
            }
        };
        let _late = tokio::time::timeout(PROBE_PATIENCE, settled).await;
    }
    hub.unsubscribe(connection, subscription);
    hub.harnesses()
}

/// A command check's command, once it ended.
struct Ran {
    status: Option<i32>,
    /// Standard output alone, trimmed to [`OUTPUT_MAX`].
    stdout: String,
    /// Its standard output then its error output, trimmed to
    /// [`OUTPUT_MAX`].
    text: String,
}

/// Why a command check's command didn't run to its end.
enum NotRun {
    /// There is no such program.
    Missing,
    /// It hung, or couldn't start.
    Problem(CheckProblem),
}

/// Runs `config`'s `program` with `args` for at most [`TIMEOUT`], scoping forge
/// credentials to an explicit hostname. Returns captured output or a check failure.
async fn command<I, S>(config: &Config, program: &Path, args: I) -> Result<Ran, NotRun>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let args: Vec<std::ffi::OsString> = args
        .into_iter()
        .map(|arg| arg.as_ref().to_owned())
        .collect();
    let target = args.windows(2).find_map(|pair| match pair {
        [flag, host] if flag == "--hostname" => host.to_str(),
        _ => None,
    });
    let mut command = spawn::command(config, program);
    if program == config.glab {
        crate::glab::scope_api_tokens(config, &mut command, target).await;
    }
    command.args(args);
    let output = match tokio::time::timeout(TIMEOUT, command.output()).await {
        Err(_) => return Err(NotRun::Problem(CheckProblem::TimedOut)),
        Ok(Err(error)) if error.kind() == ErrorKind::NotFound => return Err(NotRun::Missing),
        Ok(Err(error)) => {
            tracing::warn!(%error, program = %program.display(), "couldn't run a setup check");
            return Err(NotRun::Problem(CheckProblem::Exited { status: None }));
        }
        Ok(Ok(output)) => output,
    };
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&output.stderr));
    Ok(Ran {
        status: output.status.code(),
        stdout: trimmed(String::from_utf8_lossy(&output.stdout).trim()),
        text: trimmed(text.trim()),
    })
}

/// `text`, at most [`OUTPUT_MAX`] bytes of it, cut at a character.
fn trimmed(text: &str) -> String {
    text.get(..text.floor_char_boundary(OUTPUT_MAX))
        .unwrap_or_default()
        .to_owned()
}

/// The version a `--version` line names: its first word that starts with
/// a digit, as in `git version 2.47.1` and `gh version 2.62.0 (2024-11-06)`.
fn version(text: &str) -> Option<String> {
    text.lines()
        .next()?
        .split_whitespace()
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))
        .map(str::to_owned)
}

/// Checks `shared`'s glab version and hosts with installation `offer`, returning both outcomes.
/// With `probe`, an explicit recheck also fills a missing global identity from a successful account.
async fn glab(shared: &Shared, offer: Offer, probe: bool) -> Vec<(CheckId, Outcome)> {
    let config = &shared.config;
    let installed = glab_installed(config, offer).await;
    let (installed, signed_in) = if installed.state == CheckState::Passed {
        tokio::join!(
            with_git_protocol(config, &config.glab, installed),
            glab_signed_in(shared, probe)
        )
    } else {
        (installed.clone(), installed)
    };
    vec![
        (CheckId::GlabInstalled, installed),
        (CheckId::GlabSignedIn, signed_in),
    ]
}

/// Whether a `glab` version is at least 1.122: its first two numbers.
fn glab_supported(found: Option<&str>) -> bool {
    found
        .and_then(|v| {
            let mut parts = v.split('.');
            Some((
                parts.next()?.parse::<u64>().ok()?,
                parts.next()?.parse::<u64>().ok()?,
            ))
        })
        .is_some_and(|v| v >= (1, 122))
}

/// Returns the glab installation outcome under `config`, with installation `offer`
/// as the fix for an absent or unsupported version.
async fn glab_installed(config: &Config, offer: Offer) -> Outcome {
    match command(config, &config.glab, ["version"]).await {
        Ok(ran) if ran.status == Some(0) => {
            let found = version(&ran.text);
            if glab_supported(found.as_deref()) {
                Outcome::passed(forge_facts(config, &config.glab, found))
                    .with_output(Some(ran.text))
            } else {
                Outcome::failed(
                    CheckProblem::GlabOld {
                        minimum: "1.122.0".into(),
                    },
                    fixes::glab(offer),
                )
            }
        }
        Ok(ran) => Outcome::failed(
            CheckProblem::Exited { status: ran.status },
            fixes::glab(offer),
        ),
        Err(NotRun::Missing) => Outcome::failed(CheckProblem::GlabMissing, fixes::glab(offer)),
        Err(NotRun::Problem(problem)) => Outcome::failed(problem, Vec::new()),
    }
}

/// Judges the hosts `glab` is signed in to against the required ones. With
/// `probe`, fills a missing global git identity from a successful account.
async fn glab_signed_in(shared: &Shared, probe: bool) -> Outcome {
    let config = &shared.config;
    {
        let accounts = crate::glab::auth_status_hosts(config).await;
        if probe {
            for account in accounts.iter().filter(|account| account.user.is_some()) {
                if super::git_identity::after_glab_sign_in(config, &account.host)
                    .await
                    .is_err()
                {
                    tracing::warn!(
                        "Signed in to GitLab, but couldn't fill the missing global git identity"
                    );
                }
            }
        }
        let required = super::required_gitlab_hosts(shared);
        let signed_in_host = |host: &str| {
            accounts
                .iter()
                .any(|account| account.host == host && account.user.is_some())
        };
        let any_signed_in = accounts.iter().any(|account| account.user.is_some());
        let passes = if required.is_empty() {
            any_signed_in
        } else {
            required.iter().all(|host| signed_in_host(host))
        };
        let missing: Vec<_> = required
            .into_iter()
            .filter(|host| !signed_in_host(host))
            .collect();
        let facts = vec![accounts::glab_accounts(&accounts)];
        if passes {
            Outcome::passed(facts)
        } else {
            let fixes = if missing.is_empty() {
                fixes::glab_sign_in_any_host()
            } else {
                missing
                    .iter()
                    .flat_map(|host| fixes::glab_sign_in(host))
                    .collect()
            };
            Outcome {
                facts,
                ..Outcome::failed(CheckProblem::GlabSignedOut { hosts: missing }, fixes)
            }
        }
    }
}

/// Returns the advisory Kaneo Setup outcome for `shared`, whose Issue links name
/// the Kaneo projects `claims`, opening Integrations for repairs. It reads caches
/// only.
pub(super) fn kaneo(shared: &Shared, claims: Vec<IssueLink>) -> Outcome {
    if claims.is_empty() {
        return Outcome::passed(Vec::new());
    }
    tracker_outcome(claim_problems(shared, claims).into_iter().next())
}

#[cfg(test)]
mod tests {
    use super::{trimmed, version};

    /// Verifies setup leaves public and Enterprise token selection to gh.
    #[tokio::test]
    async fn setup_preserves_public_tokens_independently_of_enterprise_host() {
        use std::os::unix::fs::PermissionsExt as _;
        let temp = tempfile::tempdir().unwrap();
        let gh = temp.path().join("gh");
        std::fs::write(
            &gh,
            "#!/bin/sh\nprintf '%s' \"${GH_TOKEN-unset}:${GH_ENTERPRISE_TOKEN-unset}\"\n",
        )
        .unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = crate::config::Config {
            gh,
            ..crate::config::Config::new(ensemblr_core::paths::Places::under(temp.path()))
                .without_file_watching()
        }
        .with_login_environment(vec![
            ("GH_HOST".into(), "enterprise.example".into()),
            ("GH_TOKEN".into(), "fake-token".into()),
            ("GH_ENTERPRISE_TOKEN".into(), "fake-enterprise".into()),
        ]);
        let ran = super::command(
            &config,
            &config.gh,
            ["auth", "status", "--hostname", "github.com"],
        )
        .await;
        assert_eq!(ran.ok().unwrap().text, "fake-token:fake-enterprise");
    }

    #[test]
    fn a_version_line_gives_its_version() {
        assert_eq!(version("git version 2.47.1\n").as_deref(), Some("2.47.1"));
        assert_eq!(
            version(
                "gh version 2.62.0 (2024-11-06)\nhttps://github.com/cli/cli/releases/tag/v2.62.0"
            )
            .as_deref(),
            Some("2.62.0")
        );
        assert_eq!(version("no digits here"), None);
    }

    #[test]
    fn output_is_cut_at_a_character() {
        let long = "é".repeat(3000);

        let cut = trimmed(&long);

        assert!(cut.len() <= super::OUTPUT_MAX);
        assert!(cut.chars().all(|c| c == 'é'));
    }
}
