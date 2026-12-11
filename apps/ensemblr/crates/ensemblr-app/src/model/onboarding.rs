//! The first-run wizard as plain data (phase 15, Builder C): its steps
//! (Welcome, Harness, GitHub, Linear, Ready), each one's gate over the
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
    /// `gh`, installed and signed in.
    Github,
    /// Linear, connected; optional.
    Linear,
    /// What is set and what isn't, and the start picked.
    Ready,
}

impl Step {
    /// The steps with a gate, which the progress line counts.
    pub(crate) const GATED: [Self; 3] = [Self::Harness, Self::Github, Self::Linear];

    /// The step after this one.
    pub(crate) const fn next(self) -> Self {
        match self {
            Self::Welcome => Self::Harness,
            Self::Harness => Self::Github,
            Self::Github => Self::Linear,
            Self::Linear | Self::Ready => Self::Ready,
        }
    }

    /// The step before this one.
    pub(crate) const fn back(self) -> Self {
        match self {
            Self::Welcome | Self::Harness => Self::Welcome,
            Self::Github => Self::Harness,
            Self::Linear => Self::Github,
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

/// The forge the user sets up on the forge step: GitHub, GitLab or both.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum Forges {
    /// `gh`, signed in to GitHub.
    #[default]
    Github,
    /// `glab`, signed in to GitLab.
    Gitlab,
    /// Both of them.
    Both,
}

impl Forges {
    /// Every choice, in the order the step offers them.
    pub(crate) const ALL: [Self; 3] = [Self::Github, Self::Gitlab, Self::Both];

    /// The one forge a message names, or `None` when both are set up, which
    /// words read as the neutral "other".
    pub(crate) const fn forge(self) -> Option<Forge> {
        match self {
            Self::Github => Some(Forge::Github),
            Self::Gitlab => Some(Forge::Gitlab),
            Self::Both => None,
        }
    }

    /// The checks the forge step shows for this choice: git first, then
    /// `glab`'s rows ahead of `gh`'s whenever GitLab is chosen.
    pub(crate) fn checks(self) -> Vec<CheckId> {
        let github = [CheckId::GhInstalled, CheckId::GhSignedIn];
        let gitlab = [CheckId::GlabInstalled, CheckId::GlabSignedIn];
        let mut ids = vec![CheckId::Git];
        match self {
            Self::Github => ids.extend(github),
            Self::Gitlab => ids.extend(gitlab),
            Self::Both => {
                ids.extend(gitlab);
                ids.extend(github);
            }
        }
        ids
    }
}

/// How the user wants to start, picked on Welcome and done on Ready.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Start {
    /// Open GitHub project: clone one of their repositories.
    Github,
    /// Open project: a checkout already on this computer, used where it is.
    Folder,
    /// Quick start: a new private repository.
    New,
}

impl Start {
    /// Every start, in the order Setup's Welcome and the main screen's
    /// welcome both offer them: what is already here first.
    pub(crate) const ALL: [Self; 3] = [Self::Folder, Self::Github, Self::New];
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
    /// A chosen forge's CLI isn't signed in: no clones of private repositories, no pull
    /// requests.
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

/// Whether `step`'s gate passes with GitHub as the forge: see [`gate_for`].
pub(crate) fn gate(step: Step, report: &SetupReport) -> bool {
    gate_for(step, report, Forges::Github)
}

/// Whether `step`'s gate passes: any Harness for Harness, git and the
/// installed and signed-in checks of every chosen forge for the forge step,
/// an outright pass for Linear (a warning there doesn't count).
pub(crate) fn gate_for(step: Step, report: &SetupReport, forges: Forges) -> bool {
    match step {
        Step::Welcome | Step::Ready => true,
        Step::Harness => harness_checks(report)
            .iter()
            .any(|(_, check)| check.state.passes()),
        Step::Github => forges.checks().into_iter().all(|id| passes(report, id)),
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
    /// The forge the forge step sets up.
    pub(crate) forges: Forges,
    /// The gated steps left for later.
    deferred: Vec<Step>,
    /// Shown again from Settings or Help: it undoes nothing.
    pub(crate) rerun: bool,
}

impl Wizard {
    /// From the start, `rerun` when shown again.
    pub(crate) fn new(rerun: bool) -> Self {
        Self {
            rerun,
            ..Self::default()
        }
    }

    /// Continue is on: the gate passes, or the step was deferred. Linear
    /// is optional, so Continue always is.
    pub(crate) fn can_continue(&self, report: &SetupReport) -> bool {
        match self.step {
            Step::Linear | Step::Welcome | Step::Ready => true,
            step => gate_for(step, report, self.forges) || self.deferred.contains(&step),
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

    /// Picks the forge the forge step sets up.
    pub(crate) fn pick_forges(&mut self, forges: Forges) {
        self.forges = forges;
    }

    /// Where `step` stands.
    pub(crate) fn outcome(&self, step: Step, report: &SetupReport) -> Outcome {
        if gate_for(step, report, self.forges) {
            Outcome::Resolved
        } else if self.deferred.contains(&step) || step < self.step {
            Outcome::Deferred
        } else {
            Outcome::Open
        }
    }

    /// What Ready says the user still lacks, step by step.
    pub(crate) fn consequences(report: &SetupReport, forges: Forges) -> Vec<(Step, Consequence)> {
        Step::GATED
            .into_iter()
            .filter(|step| !gate_for(*step, report, forges))
            .map(|step| {
                let consequence = match step {
                    Step::Harness => Consequence::Agents,
                    Step::Github => Consequence::PullRequests,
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
    use super::{Consequence, Forges, Outcome, Start, Step, Wizard, gate, gate_for, optional};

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
        assert_eq!(wizard.step, Step::Github);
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
            Wizard::consequences(&codex_only(), Forges::Github),
            [
                (Step::Github, Consequence::PullRequests),
                (Step::Linear, Consequence::Issues)
            ]
        );
        assert_eq!(Wizard::consequences(&none_ready(), Forges::Github).len(), 3);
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
    fn the_forge_step_gates_on_the_chosen_forges_checks() {
        let mut report = all_but_linear();
        assert!(gate_for(Step::Github, &report, Forges::Github));
        assert!(!gate_for(Step::Github, &report, Forges::Gitlab));
        report.checks.extend(testing_glab(&CheckState::Passed));
        assert!(gate_for(Step::Github, &report, Forges::Gitlab));
        assert!(gate_for(Step::Github, &report, Forges::Both));
    }

    #[test]
    fn gitlab_alone_leaves_gh_out_and_both_lists_every_check() {
        assert_eq!(
            Forges::Gitlab.checks(),
            [CheckId::Git, CheckId::GlabInstalled, CheckId::GlabSignedIn]
        );
        assert_eq!(Forges::Both.checks().len(), 5);
        assert_eq!(Forges::Both.forge(), None);
        assert_eq!(Forges::Gitlab.forge(), Some(Forge::Gitlab));
    }

    #[test]
    fn a_picked_forge_decides_whether_continue_is_on() {
        let report = all_but_linear();
        let mut wizard = Wizard::new(false);
        wizard.step = Step::Github;
        assert!(wizard.can_continue(&report));
        wizard.pick_forges(Forges::Gitlab);
        assert!(!wizard.can_continue(&report));
        assert_eq!(wizard.outcome(Step::Github, &report), Outcome::Open);
    }

    /// The two `glab` checks, both in `state`.
    fn testing_glab(state: &CheckState) -> Vec<ensemblr_core::setup::Check> {
        [CheckId::GlabInstalled, CheckId::GlabSignedIn]
            .into_iter()
            .map(|id| testing::check(id, state.clone()))
            .collect()
    }
}
