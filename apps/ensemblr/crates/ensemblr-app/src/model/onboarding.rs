//! The first-run wizard as plain data (phase 15, Builder C): its steps
//! (Welcome, Harness, Forge, Linear, Ready), each one's gate over the
//! setup report, which are done or deferred, the start the user picked on
//! Welcome, and what Ready says of each deferred step.

use ensemblr_core::HarnessId;
use ensemblr_core::forge::Forge;
use ensemblr_core::setup::{Check, CheckId, CheckState, SetupReport};

/// A step of the wizard, in order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Step {
    /// How the user wants to start.
    #[default]
    Welcome,
    /// An agent program, installed and signed in.
    Harness,
    /// A forge's CLI (`gh` or `glab`), installed and signed in; either is
    /// enough.
    Forge,
    /// Linear, connected; optional.
    Linear,
    /// What is set and what isn't, and the start picked.
    Ready,
}

impl Step {
    /// The steps with a gate, which the progress line counts.
    pub(crate) const GATED: [Self; 3] = [Self::Harness, Self::Forge, Self::Linear];

    /// The step after this one.
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Welcome => Self::Harness,
            Self::Harness => Self::Forge,
            Self::Forge => Self::Linear,
            Self::Linear | Self::Ready => Self::Ready,
        }
    }

    /// The step before this one.
    pub(crate) const fn back(self) -> Self {
        match self {
            Self::Welcome | Self::Harness => Self::Welcome,
            Self::Forge => Self::Harness,
            Self::Linear => Self::Forge,
            Self::Ready => Self::Linear,
        }
    }

    /// Its place among the gated steps, from 1.
    pub(crate) fn number(self) -> Option<usize> {
        Self::GATED
            .iter()
            .position(|step| *step == self)
            .map(|at| at + 1)
    }
}

/// How the user wants to start, picked on Welcome and done on Ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    /// Open a hosted Project: clone a repository from GitHub, GitLab or any
    /// git URL.
    Remote,
    /// Open project: a checkout already on this computer, used where it is.
    Folder,
    /// Quick start: a new private repository.
    New,
}

impl Start {
    /// Every start, in the order Setup's Welcome and the main screen's
    /// welcome both offer them: what is already here first.
    pub(crate) const ALL: [Self; 3] = [Self::Folder, Self::Remote, Self::New];
}

/// Where a gated step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Its gate passes.
    Resolved,
    /// The user left it for later.
    Deferred,
    /// Not reached, or neither.
    Open,
}

/// What a step left undone costs, as Ready says it: what won't work yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Consequence {
    /// No Harness is ready: no agent can start.
    Agents,
    /// No forge's CLI is installed and signed in: no clones of private
    /// repositories, no pull or merge requests.
    PullRequests,
    /// Linear isn't connected: no issues.
    Issues,
}

/// Every check of `report` for one of the three Harnesses, in their
/// order; a Harness the report doesn't list yet is left out.
pub(crate) fn harness_checks(report: &SetupReport) -> Vec<(HarnessId, &Check)> {
    [HarnessId::ClaudeCode, HarnessId::Codex, HarnessId::Pi]
        .into_iter()
        .filter_map(|harness| {
            report
                .checks
                .iter()
                .find(|check| check.id == CheckId::Harness(harness))
                .map(|check| (harness, check))
        })
        .collect()
}

/// The check `id` of `report`.
pub(crate) fn check(report: &SetupReport, id: CheckId) -> Option<&Check> {
    report.checks.iter().find(|check| check.id == id)
}

fn passes(report: &SetupReport, id: CheckId) -> bool {
    check(report, id).is_some_and(|check| check.state.passes())
}

/// Whether `forge`'s CLI is installed and signed in.
pub(crate) fn forge_passes(report: &SetupReport, forge: Forge) -> bool {
    let (installed, signed_in) = match forge {
        Forge::Github => (CheckId::GhInstalled, CheckId::GhSignedIn),
        Forge::Gitlab => (CheckId::GlabInstalled, CheckId::GlabSignedIn),
    };
    passes(report, installed) && passes(report, signed_in)
}

/// Whether some forge is ready: either CLI alone is enough.
pub(crate) fn forge_ready(report: &SetupReport) -> bool {
    [Forge::Github, Forge::Gitlab]
        .into_iter()
        .any(|forge| forge_passes(report, forge))
}

/// The one forge that is ready, or `None` when both are or neither is,
/// which words read as the neutral "other".
pub(crate) fn ready_forge(report: &SetupReport) -> Option<Forge> {
    match (
        forge_passes(report, Forge::Github),
        forge_passes(report, Forge::Gitlab),
    ) {
        (true, false) => Some(Forge::Github),
        (false, true) => Some(Forge::Gitlab),
        _ => None,
    }
}

/// A forge's rows are optional, and quiet, while the other forge is ready.
pub(crate) fn forge_optional(forge: Forge, report: &SetupReport) -> bool {
    let other = match forge {
        Forge::Github => Forge::Gitlab,
        Forge::Gitlab => Forge::Github,
    };
    !forge_passes(report, forge) && forge_passes(report, other)
}

/// Whether every check of `forge` is irrelevant to the Projects and the
/// forges that are available: the daemon says so, and the forge isn't used.
pub(crate) fn forge_irrelevant(forge: Forge, report: &SetupReport) -> bool {
    let ids = match forge {
        Forge::Github => [CheckId::GhInstalled, CheckId::GhSignedIn],
        Forge::Gitlab => [CheckId::GlabInstalled, CheckId::GlabSignedIn],
    };
    let mut checks = ids
        .into_iter()
        .filter_map(|id| check(report, id))
        .peekable();
    checks.peek().is_some() && checks.all(|check| !check.relevant)
}

/// Whether `forge` is neither ready nor used: its CLI isn't installed and
/// signed in, and the daemon says no Project is on it.
pub(crate) fn forge_unused(forge: Forge, report: &SetupReport) -> bool {
    !forge_passes(report, forge) && forge_irrelevant(forge, report)
}

/// A forge's rows are quiet, folded behind one button, while the other forge
/// is ready or the daemon calls them irrelevant: either CLI is enough, and
/// an unused forge is never nagged about. A forge that is ready is never
/// quiet, whatever the daemon says of it: both are first-class, and both
/// show as ready when both are.
pub(crate) fn forge_quiet(forge: Forge, report: &SetupReport) -> bool {
    forge_optional(forge, report) || forge_unused(forge, report)
}

/// The forge step's rows, in order: git, then each forge's installed and
/// signed-in pair, the ready forge's ahead of the other's.
pub(crate) fn forge_checks(report: &SetupReport) -> Vec<CheckId> {
    let github = [CheckId::GhInstalled, CheckId::GhSignedIn];
    let gitlab = [CheckId::GlabInstalled, CheckId::GlabSignedIn];
    let mut ids = vec![CheckId::Git];
    if forge_passes(report, Forge::Gitlab) && !forge_passes(report, Forge::Github) {
        ids.extend(gitlab);
        ids.extend(github);
    } else {
        ids.extend(github);
        ids.extend(gitlab);
    }
    ids
}

/// Whether `step`'s gate passes: any Harness for Harness, git and either
/// forge's CLI for the forge step, an outright pass for Linear (a warning
/// there doesn't count).
pub(crate) fn gate(step: Step, report: &SetupReport) -> bool {
    match step {
        Step::Welcome | Step::Ready => true,
        Step::Harness => harness_checks(report)
            .iter()
            .any(|(_, check)| check.state.passes()),
        Step::Forge => passes(report, CheckId::Git) && forge_ready(report),
        Step::Linear => {
            check(report, CheckId::Linear).is_some_and(|check| check.state == CheckState::Passed)
        }
    }
}

/// A Harness card is optional, and dimmed, while another is ready.
pub(crate) fn optional(harness: HarnessId, report: &SetupReport) -> bool {
    let checks = harness_checks(report);
    let mine = checks
        .iter()
        .any(|(id, check)| *id == harness && check.state.passes());
    !mine && checks.iter().any(|(_, check)| check.state.passes())
}

/// The wizard, as far as the user got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Wizard {
    /// The step shown.
    pub(crate) step: Step,
    /// The start picked on Welcome; `None` to decide later.
    pub(crate) start: Option<Start>,
    /// The gated steps left for later.
    deferred: Vec<Step>,
    /// Shown again from Settings or Help: it undoes nothing.
    pub(crate) rerun: bool,
    /// The quiet forges the user opened on the forge step, to set one up on
    /// purpose.
    pub(crate) forges_opened: Vec<Forge>,
}

impl Wizard {
    /// From the start, `rerun` when shown again.
    pub(crate) fn new(rerun: bool) -> Self {
        Self {
            rerun,
            ..Self::default()
        }
    }

    /// Opens a quiet forge's rows on the forge step.
    pub(crate) fn open_forge(&mut self, forge: Forge) {
        if !self.forges_opened.contains(&forge) {
            self.forges_opened.push(forge);
        }
    }

    /// Continue is on: the gate passes, or the step was deferred. Linear
    /// is optional, so Continue always is.
    pub(crate) fn can_continue(&self, report: &SetupReport) -> bool {
        match self.step {
            Step::Linear | Step::Welcome | Step::Ready => true,
            step => gate(step, report) || self.deferred.contains(&step),
        }
    }

    /// Goes on, if it can.
    pub(crate) fn proceed(&mut self, report: &SetupReport) {
        if self.can_continue(report) {
            self.step = self.step.next();
        }
    }

    /// Do this later: the step is deferred and the wizard goes on.
    pub(crate) fn defer(&mut self) {
        if Step::GATED.contains(&self.step) && !self.deferred.contains(&self.step) {
            self.deferred.push(self.step);
        }
        self.step = self.step.next();
    }

    /// Back a step.
    pub(crate) fn back(&mut self) {
        self.step = self.step.back();
    }

    /// Picks a start on Welcome.
    pub(crate) fn pick(&mut self, start: Option<Start>) {
        self.start = start;
    }

    /// Where `step` stands.
    pub(crate) fn outcome(&self, step: Step, report: &SetupReport) -> Outcome {
        if gate(step, report) {
            Outcome::Resolved
        } else if self.deferred.contains(&step) || step < self.step {
            Outcome::Deferred
        } else {
            Outcome::Open
        }
    }

    /// What Ready says the user still lacks, step by step.
    pub(crate) fn consequences(report: &SetupReport) -> Vec<(Step, Consequence)> {
        Step::GATED
            .into_iter()
            .filter(|step| !gate(*step, report))
            .map(|step| {
                let consequence = match step {
                    Step::Harness => Consequence::Agents,
                    Step::Forge => Consequence::PullRequests,
                    _ => Consequence::Issues,
                };
                (step, consequence)
            })
            .collect()
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing {
    //! Setup reports for the wizard's tests and scenes.

    use std::path::PathBuf;

    use ensemblr_client::settings::{ConfigSnapshot, FileState};
    use ensemblr_core::HarnessId;
    use ensemblr_core::config::resolve::{Resolved, Source};
    use ensemblr_core::config::spec::SettingId;
    use ensemblr_core::root::{RootInfo, RootSource};
    use ensemblr_core::setup::{
        Check, CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem, Role, SetupReport,
    };
    use serde_json::Value;

    /// Where Codex is installed in the fixtures.
    const CODEX: &str = "/home/sam/.local/bin/codex";

    /// `config.json` as the daemon sends it, `completedAt` set to
    /// `completed_at` or unset.
    pub(crate) fn snapshot(completed_at: Option<&str>) -> ConfigSnapshot {
        ConfigSnapshot {
            revision: 1,
            path: PathBuf::from("/home/sam/.config/ensemblr/config.json"),
            file: FileState::Parsed,
            last_good_at_ms: Some(0),
            values: vec![Resolved {
                id: SettingId::OnboardingCompletedAt,
                value: completed_at.map_or(Value::Null, |at| Value::String(at.to_owned())),
                source: if completed_at.is_some() {
                    Source::Config
                } else {
                    Source::BuiltIn
                },
                locked: false,
            }],
            diagnostics: Vec::new(),
            root: RootInfo {
                path: PathBuf::from("/home/sam/Ensemblr"),
                source: RootSource::Default,
            },
        }
    }

    /// A check of `id` in `state`.
    pub(crate) fn check(id: CheckId, state: CheckState) -> Check {
        Check {
            id,
            state,
            role: Role::Needed,
            fixes: Vec::new(),
            facts: Vec::new(),
            checked_at_ms: Some(0),
            relevant: true,
        }
    }

    /// `harness` ready at `version`.
    pub(crate) fn ready(harness: HarnessId, version: &str, program: &str) -> Check {
        Check {
            role: Role::OneOf,
            facts: vec![
                Fact::Version(version.to_owned()),
                Fact::Program(PathBuf::from(program)),
            ],
            ..check(CheckId::Harness(harness), CheckState::Passed)
        }
    }

    /// `harness` failing with `problem`, its fix a command to copy.
    pub(crate) fn failing(harness: HarnessId, problem: HarnessProblem, fix: &str) -> Check {
        Check {
            role: Role::OneOf,
            fixes: vec![Fix::Copy {
                command: fix.to_owned(),
            }],
            ..check(
                CheckId::Harness(harness),
                CheckState::Failed(CheckProblem::Harness { problem }),
            )
        }
    }

    /// No Harness ready: Claude Code not installed, Codex signed out, Pi
    /// not installed; `gh` installed but signed out; Linear not connected.
    pub(crate) fn none_ready() -> SetupReport {
        SetupReport {
            ready: false,
            forge_ready: false,
            runs: Vec::new(),
            checks: vec![
                failing(
                    HarnessId::ClaudeCode,
                    HarnessProblem::NotInstalled,
                    "curl -fsSL https://claude.ai/install.sh | bash",
                ),
                Check {
                    facts: vec![
                        Fact::Version("0.130.0".to_owned()),
                        Fact::Program(PathBuf::from(CODEX)),
                    ],
                    ..failing(HarnessId::Codex, HarnessProblem::NotSignedIn, "codex login")
                },
                failing(
                    HarnessId::Pi,
                    HarnessProblem::NotInstalled,
                    "npm install -g @mariozechner/pi-coding-agent",
                ),
                check(CheckId::Git, CheckState::Passed),
                check(CheckId::GhInstalled, CheckState::Passed),
                Check {
                    fixes: vec![Fix::Copy {
                        command: "gh auth login".to_owned(),
                    }],
                    ..check(
                        CheckId::GhSignedIn,
                        CheckState::Failed(CheckProblem::GhSignedOut),
                    )
                },
                check(
                    CheckId::Linear,
                    CheckState::Failed(CheckProblem::LinearNotConnected),
                ),
            ],
        }
    }

    /// Only Codex is ready.
    pub(crate) fn codex_only() -> SetupReport {
        let mut report = none_ready();
        report.ready = true;
        if let Some(codex) = report
            .checks
            .iter_mut()
            .find(|check| check.id == CheckId::Harness(HarnessId::Codex))
        {
            *codex = ready(HarnessId::Codex, "0.130.0", CODEX);
        }
        report
    }

    /// Everything but Linear passes.
    pub(crate) fn all_but_linear() -> SetupReport {
        let mut report = codex_only();
        for check in &mut report.checks {
            if check.id == CheckId::GhSignedIn {
                check.state = CheckState::Passed;
                check.fixes.clear();
            }
        }
        report
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::forge::Forge;
    use ensemblr_core::setup::{CheckId, CheckProblem, CheckState};

    use super::testing::{self, all_but_linear, codex_only, none_ready};
    use super::{
        Consequence, Outcome, Start, Step, Wizard, forge_checks, forge_irrelevant, forge_optional,
        forge_quiet, forge_ready, forge_unused, gate, optional, ready_forge,
    };

    #[test]
    fn only_codex_ready_passes_the_harness_gate_and_dims_the_others() {
        let report = codex_only();
        assert!(gate(Step::Harness, &report));
        assert!(!gate(Step::Harness, &none_ready()));
        assert!(optional(HarnessId::ClaudeCode, &report));
        assert!(optional(HarnessId::Pi, &report));
        assert!(!optional(HarnessId::Codex, &report));
        assert!(!optional(HarnessId::Codex, &none_ready()));
    }

    #[test]
    fn a_linear_warning_does_not_pass_its_gate() {
        let mut report = all_but_linear();
        for check in &mut report.checks {
            if check.id == CheckId::Linear {
                check.state = CheckState::Warning(CheckProblem::LinearReconnect { count: 1 });
            }
        }
        assert!(!gate(Step::Linear, &report));
    }

    #[test]
    fn continue_waits_for_the_gate_or_do_this_later() {
        let report = none_ready();
        let mut wizard = Wizard::new(false);
        wizard.proceed(&report);
        assert_eq!(wizard.step, Step::Harness);
        assert!(!wizard.can_continue(&report));
        wizard.proceed(&report);
        assert_eq!(wizard.step, Step::Harness, "no Harness is ready");
        wizard.defer();
        assert_eq!(wizard.step, Step::Forge);
        assert_eq!(wizard.outcome(Step::Harness, &report), Outcome::Deferred);
        wizard.back();
        assert!(wizard.can_continue(&report), "a deferred step may continue");
    }

    #[test]
    fn linear_is_optional() {
        let report = none_ready();
        let mut wizard = Wizard::new(false);
        wizard.step = Step::Linear;
        assert!(wizard.can_continue(&report));
        wizard.proceed(&report);
        assert_eq!(wizard.step, Step::Ready);
    }

    #[test]
    fn ready_names_what_each_missing_step_costs() {
        assert_eq!(
            Wizard::consequences(&codex_only()),
            [
                (Step::Forge, Consequence::PullRequests),
                (Step::Linear, Consequence::Issues)
            ]
        );
        assert_eq!(Wizard::consequences(&none_ready()).len(), 3);
    }

    #[test]
    fn the_progress_line_counts_only_gated_steps() {
        assert_eq!(Step::Welcome.number(), None);
        assert_eq!(Step::Harness.number(), Some(1));
        assert_eq!(Step::Linear.number(), Some(3));
        assert_eq!(Step::Ready.number(), None);
    }

    #[test]
    fn the_pick_is_kept_until_ready() {
        let mut wizard = Wizard::new(false);
        wizard.pick(Some(Start::New));
        wizard.proceed(&codex_only());
        assert_eq!(wizard.start, Some(Start::New));
    }

    #[test]
    fn either_forge_alone_passes_the_forge_step() {
        let mut report = all_but_linear();
        assert!(gate(Step::Forge, &report));
        assert_eq!(ready_forge(&report), Some(Forge::Github));
        for check in &mut report.checks {
            if check.id == CheckId::GhSignedIn {
                check.state = CheckState::Pending;
            }
        }
        assert!(!gate(Step::Forge, &report));
        assert!(!forge_ready(&report));
        report.checks.extend(testing_glab(&CheckState::Passed));
        assert!(gate(Step::Forge, &report), "glab alone is enough");
        assert_eq!(ready_forge(&report), Some(Forge::Gitlab));
    }

    #[test]
    fn the_forge_not_ready_is_optional_while_the_other_is() {
        let mut report = all_but_linear();
        report.checks.extend(testing_glab(&CheckState::Pending));
        assert!(forge_optional(Forge::Gitlab, &report));
        assert!(!forge_optional(Forge::Github, &report));
        assert!(!forge_optional(Forge::Gitlab, &none_ready()));
        assert!(!forge_optional(Forge::Github, &none_ready()));
    }

    #[test]
    fn a_forge_the_daemon_calls_irrelevant_is_quiet_until_opened_even_when_nothing_is_ready() {
        let mut report = none_ready();
        report.checks.extend(testing_glab(&CheckState::Pending));
        assert!(!forge_quiet(Forge::Github, &report), "both are in use");
        for check in &mut report.checks {
            if matches!(check.id, CheckId::GhInstalled | CheckId::GhSignedIn) {
                check.relevant = false;
            }
        }
        assert!(forge_irrelevant(Forge::Github, &report));
        assert!(!forge_irrelevant(Forge::Gitlab, &report));
        assert!(forge_quiet(Forge::Github, &report));
        assert!(!forge_quiet(Forge::Gitlab, &report));
        let mut wizard = Wizard::default();
        wizard.open_forge(Forge::Github);
        wizard.open_forge(Forge::Github);
        assert_eq!(wizard.forges_opened, [Forge::Github]);
    }

    /// Marks the checks `ids` of `report` as no Project's: the daemon's
    /// word for a forge nothing uses.
    fn mark_unused(report: &mut ensemblr_core::setup::SetupReport, ids: [CheckId; 2]) {
        for check in &mut report.checks {
            if ids.contains(&check.id) {
                check.relevant = false;
            }
        }
    }

    #[test]
    fn a_ready_forge_is_never_quiet_even_when_marked_irrelevant() {
        let github = [CheckId::GhInstalled, CheckId::GhSignedIn];
        let mut report = all_but_linear();
        mark_unused(&mut report, github);
        assert!(!forge_quiet(Forge::Github, &report), "GitHub is ready");
        assert!(!forge_unused(Forge::Github, &report));

        report.checks.extend(testing_glab(&CheckState::Passed));
        mark_unused(&mut report, [CheckId::GlabInstalled, CheckId::GlabSignedIn]);
        assert!(
            !forge_quiet(Forge::Github, &report) && !forge_quiet(Forge::Gitlab, &report),
            "both ready: neither folds behind a button"
        );
        assert_eq!(ready_forge(&report), None, "words read both as ready");
    }

    #[test]
    fn only_the_forge_that_is_not_ready_folds_when_the_other_is() {
        let mut report = all_but_linear();
        report.checks.extend(testing_glab(&CheckState::Pending));
        assert!(forge_quiet(Forge::Gitlab, &report), "GitLab is not ready");
        assert!(!forge_quiet(Forge::Github, &report), "GitHub is ready");

        let mut report = none_ready();
        report.checks.extend(testing_glab(&CheckState::Passed));
        assert!(forge_quiet(Forge::Github, &report), "GitHub is not ready");
        assert!(!forge_quiet(Forge::Gitlab, &report), "GitLab is ready");
    }

    #[test]
    fn the_forge_rows_lead_with_git_and_the_ready_forge() {
        let mut report = all_but_linear();
        report.checks.extend(testing_glab(&CheckState::Pending));
        assert_eq!(forge_checks(&report).len(), 5);
        assert_eq!(forge_checks(&report)[1], CheckId::GhInstalled);
        for check in &mut report.checks {
            if check.id == CheckId::GhSignedIn {
                check.state = CheckState::Pending;
            }
            if check.id == CheckId::GlabInstalled || check.id == CheckId::GlabSignedIn {
                check.state = CheckState::Passed;
            }
        }
        assert_eq!(forge_checks(&report)[1], CheckId::GlabInstalled);
    }

    /// The two `glab` checks, both in `state`.
    fn testing_glab(state: &CheckState) -> Vec<ensemblr_core::setup::Check> {
        [CheckId::GlabInstalled, CheckId::GlabSignedIn]
            .into_iter()
            .map(|id| testing::check(id, state.clone()))
            .collect()
    }
}
