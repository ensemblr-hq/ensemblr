//! The setup checks as plain data (phase 15, Builder B): the rollup the
//! sidebar footer, Diagnostics and the wizard show, from the daemon's
//! report.

use std::time::Duration;

use ensemblr_client::TerminalInfo;
use ensemblr_core::setup::{Check, CheckId, CheckProblem, CheckState, Fact, Role, SetupReport};
use ensemblr_core::terminal::{TerminalId, TerminalState};

use crate::model::View;
use crate::model::settings::Pane;

/// The rollup in one phrase's terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Summary {
    /// No report yet, or a Harness is still being looked for.
    Checking,
    /// A Harness is ready; this many checks warn or fail.
    Ready {
        /// How many.
        to_look_at: usize,
    },
    /// No Harness is ready.
    NotReady {
        /// How many checks fail.
        to_fix: usize,
    },
}

/// Whether `check` is quiet: a Harness made optional by another that is
/// ready, or a forge's CLI no Project uses and the other forge covers.
/// Shown dimmed, never red.
pub(crate) fn dimmed(check: &Check) -> bool {
    (matches!(check.id, CheckId::Harness(_)) && check.role == Role::Optional)
        || (check.id.forge().is_some() && !check.relevant)
}

/// Returns whether `check` found a Harness newer than any version Ensemblr
/// was tested with (ADR 0228). Only a check that passed says so: one that
/// runs again keeps its last facts until it ends, and they may be another
/// program's.
pub(crate) fn newer(check: &Check) -> bool {
    check.state == CheckState::Passed
        && check
            .facts
            .iter()
            .any(|fact| matches!(fact, Fact::NewerVersion(_)))
}

/// Whether `state` is an optional service the user hasn't connected: a
/// choice, not a fault, so it reads neutral "Not connected", never red
/// (ADR 0139's quiet rule). A service that was connected and broke stays
/// red: it breaks a feature in use.
pub(crate) const fn not_connected(state: &CheckState) -> bool {
    matches!(
        state,
        CheckState::Failed(
            CheckProblem::LinearNotConnected | CheckProblem::KaneoNotConnected
        ) | CheckState::Warning(
            CheckProblem::LinearNotConnected | CheckProblem::KaneoNotConnected
        )
    )
}

/// Whether `check` asks for the user's eye: it failed or warns, and isn't
/// dimmed or an optional service left unconnected.
fn wants_a_look(check: &Check) -> bool {
    check.relevant
        && matches!(check.state, CheckState::Failed(_) | CheckState::Warning(_))
        && !dimmed(check)
        && !not_connected(&check.state)
}

/// The checks of `report` Setup shows: the ones the daemon marks relevant
/// (ADR 0242), and both forges' rows always, a forge no Project uses read
/// quiet (see [`dimmed`]): GitHub and GitLab are equals, so neither
/// disappears while the other is set up.
pub(crate) fn shown(report: &SetupReport) -> Vec<&Check> {
    report
        .checks
        .iter()
        .filter(|check| check.relevant || check.id.forge().is_some())
        .collect()
}

/// The checks that want a look, the needed failures first, then the
/// optional ones, then the warnings.
pub(crate) fn attention(report: &SetupReport) -> Vec<&Check> {
    let rank = |check: &Check| match (&check.state, check.role) {
        (CheckState::Failed(_), Role::Needed | Role::OneOf) => 0,
        (CheckState::Failed(_), Role::Optional) => 1,
        _ => 2,
    };
    let mut checks: Vec<&Check> = report
        .checks
        .iter()
        .filter(|check| wants_a_look(check))
        .collect();
    checks.sort_by_key(|check| rank(check));
    checks
}

/// The first failed check that breaks work and so warns in the footer
/// even while a Harness runs (ADR 0139): git, or a needed check. A forge's
/// CLI breaks work only while no forge is ready, and only if the daemon
/// marks it relevant: either forge alone is enough (ADR 0242). The
/// Harnesses answer through the footer's own lines; Linear, the keyring and
/// the other optional checks stay in the popover.
pub(crate) fn broken(report: Option<&SetupReport>) -> Option<CheckId> {
    let report = report?;
    report
        .checks
        .iter()
        .find(|check| {
            matches!(check.state, CheckState::Failed(_))
                && check.relevant
                && !matches!(check.id, CheckId::Harness(_))
                && if check.id.forge().is_some() {
                    !report.forge_ready
                } else {
                    check.role == Role::Needed || check.id == CheckId::Git
                }
        })
        .map(|check| check.id)
}

/// The rollup of `report`.
pub(crate) fn summary(report: Option<&SetupReport>) -> Summary {
    let Some(report) = report else {
        return Summary::Checking;
    };
    let looking = report.checks.iter().any(|check| {
        matches!(check.id, CheckId::Harness(_)) && matches!(check.state, CheckState::Running)
    });
    if !report.ready && looking {
        return Summary::Checking;
    }
    let count = attention(report).len();
    if report.ready {
        Summary::Ready { to_look_at: count }
    } else {
        Summary::NotReady { to_fix: count }
    }
}

/// How long a Check again spins when the daemon never answers: a minute is
/// longer than any probe takes.
pub(crate) const RECHECK_LIMIT: Duration = Duration::from_secs(60);

/// How often a sign-in terminal the app opened is looked at, to see whether
/// its command ended.
pub(crate) const TERMINAL_POLL: Duration = Duration::from_secs(2);

/// How many looks a sign-in terminal gets before the app stops waiting for
/// it: ten minutes.
pub(crate) const TERMINAL_LOOKS: u32 = 300;

/// Whether the terminal `id` has ended or is gone from `terminals`: its
/// sign-in is over, one way or the other, and the check runs again.
pub(crate) fn terminal_ended(terminals: &[TerminalInfo], id: TerminalId) -> bool {
    terminals
        .iter()
        .find(|terminal| terminal.id == id)
        .is_none_or(|terminal| !matches!(terminal.state, TerminalState::Running))
}

/// How often git's check runs again while something shows it and it fails.
pub(crate) const GIT_POLL: Duration = Duration::from_secs(3);

/// Whether git's check should run again by itself: the wizard is on its
/// GitHub step or Settings is on Diagnostics, and git isn't passing. With
/// no report yet, git hasn't said.
pub(crate) fn git_poll_wanted(
    view: &View,
    wizard_on_forge: bool,
    report: Option<&SetupReport>,
) -> bool {
    let shown = match view {
        View::Onboarding => wizard_on_forge,
        View::Settings(route) => route.pane == Pane::Diagnostics,
        _ => false,
    };
    shown
        && report.is_none_or(|report| {
            report
                .checks
                .iter()
                .any(|check| check.id == CheckId::Git && !check.state.passes())
        })
}

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing {
    use ensemblr_core::HarnessId;
    use ensemblr_core::setup::{
        Check, CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem, Role, SetupReport,
    };

    use crate::model::fix_row::testing::{codex_sign_in, gh_sign_in};

    /// `id` in `state`, as `role`, with `fixes`.
    pub(crate) fn check(id: CheckId, state: CheckState, role: Role, fixes: Vec<Fix>) -> Check {
        Check {
            id,
            state,
            role,
            fixes,
            facts: Vec::new(),
            checked_at_ms: Some(1_792_000_000_000),
            relevant: true,
        }
    }

    /// Returns a report with Claude Code ready, Codex signed out and Pi
    /// missing, `gh` installed but signed out, and the keyring warning.
    pub(crate) fn report() -> SetupReport {
        let failed = |problem| CheckState::Failed(CheckProblem::Harness { problem });
        let mut claude = check(
            CheckId::Harness(HarnessId::ClaudeCode),
            CheckState::Passed,
            Role::OneOf,
            Vec::new(),
        );
        claude.facts = vec![
            Fact::Version("2.1.4".to_owned()),
            Fact::Program("/home/you/.local/bin/claude".into()),
        ];
        let mut git = check(CheckId::Git, CheckState::Passed, Role::Needed, Vec::new());
        git.facts = vec![Fact::Version("2.47.1".to_owned())];
        SetupReport {
            ready: true,
            forge_ready: false,
            runs: Vec::new(),
            checks: vec![
                check(
                    CheckId::Config,
                    CheckState::Passed,
                    Role::Needed,
                    Vec::new(),
                ),
                check(CheckId::Store, CheckState::Passed, Role::Needed, Vec::new()),
                check(CheckId::Root, CheckState::Passed, Role::Needed, Vec::new()),
                check(
                    CheckId::Shell,
                    CheckState::Pending,
                    Role::Needed,
                    Vec::new(),
                ),
                check(
                    CheckId::Keyring,
                    CheckState::Warning(CheckProblem::KeyringFallback),
                    Role::Optional,
                    Vec::new(),
                ),
                git,
                check(
                    CheckId::GhInstalled,
                    CheckState::Passed,
                    Role::Optional,
                    Vec::new(),
                ),
                check(
                    CheckId::GhSignedIn,
                    CheckState::Failed(CheckProblem::GhSignedOut),
                    Role::Optional,
                    vec![gh_sign_in()],
                ),
                claude,
                check(
                    CheckId::Harness(HarnessId::Codex),
                    failed(HarnessProblem::NotSignedIn),
                    Role::Optional,
                    vec![codex_sign_in()],
                ),
                check(
                    CheckId::Harness(HarnessId::Pi),
                    failed(HarnessProblem::NotInstalled),
                    Role::Optional,
                    vec![Fix::ChooseExecutable {
                        harness: HarnessId::Pi,
                    }],
                ),
                check(
                    CheckId::Linear,
                    CheckState::Pending,
                    Role::Optional,
                    Vec::new(),
                ),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::setup::{CheckId, CheckProblem, CheckState, Fact, Role, SetupReport};

    use super::testing::{check, report};
    use super::{Summary, attention, broken, dimmed, newer, shown, summary};

    #[test]
    fn a_sign_in_terminal_that_ended_or_vanished_asks_for_the_check_again() {
        use ensemblr_core::terminal::{TerminalKind, TerminalState};

        use super::terminal_ended;
        use crate::model::dock::testing::{terminal, terminal_id};

        let mut running = terminal(1, TerminalKind::Shell { ordinal: 1 });
        assert!(!terminal_ended(
            std::slice::from_ref(&running),
            terminal_id(1)
        ));

        running.state = TerminalState::Exited {
            code: Some(0),
            signal: None,
        };
        assert!(terminal_ended(&[running], terminal_id(1)));
        assert!(
            terminal_ended(&[], terminal_id(1)),
            "a closed tab ended too"
        );
    }

    /// A report with `glab`'s two checks, `installed` in the state given.
    fn with_glab(installed: CheckState) -> SetupReport {
        let mut report = report();
        report.checks.push(check(
            CheckId::GlabInstalled,
            installed,
            Role::Optional,
            Vec::new(),
        ));
        report.checks.push(check(
            CheckId::GlabSignedIn,
            CheckState::Pending,
            Role::Optional,
            Vec::new(),
        ));
        report
    }

    /// Whether `report` shows `id`.
    fn shows(report: &SetupReport, id: CheckId) -> bool {
        shown(report).iter().any(|check| check.id == id)
    }

    #[test]
    fn a_forge_the_daemon_marks_irrelevant_still_shows_quiet_and_out_of_the_rollup() {
        let mut report = with_glab(CheckState::Failed(CheckProblem::GlabMissing));
        for check in &mut report.checks {
            if matches!(check.id, CheckId::GlabInstalled | CheckId::GlabSignedIn) {
                check.relevant = false;
            }
        }
        assert!(shows(&report, CheckId::GlabInstalled));
        assert!(shows(&report, CheckId::GlabSignedIn));
        for check in shown(&report) {
            if matches!(check.id, CheckId::GlabInstalled | CheckId::GlabSignedIn) {
                assert!(dimmed(check), "{:?}", check.id);
            }
        }
        let gh = shown(&report)
            .into_iter()
            .find(|check| check.id == CheckId::GhInstalled);
        assert!(gh.is_some_and(|check| !dimmed(check)));
        let ids: Vec<CheckId> = attention(&report).iter().map(|check| check.id).collect();
        assert!(!ids.contains(&CheckId::GlabInstalled));
    }

    #[test]
    fn other_irrelevant_rows_stay_hidden() {
        let mut report = report();
        for check in &mut report.checks {
            if check.id == CheckId::Keyring {
                check.relevant = false;
            }
        }
        assert!(!shows(&report, CheckId::Keyring));
    }

    #[test]
    fn a_newer_harness_loses_its_mark_while_it_is_checked_again() {
        let mut claude = check(
            CheckId::Harness(HarnessId::ClaudeCode),
            CheckState::Passed,
            Role::OneOf,
            Vec::new(),
        );
        claude.facts = vec![Fact::NewerVersion("9.0.0".to_owned())];
        assert!(newer(&claude));

        claude.state = CheckState::Running;
        assert!(!newer(&claude));
    }

    #[test]
    fn the_rollup_counts_what_wants_a_look_and_leaves_optional_harnesses_out() {
        let report = report();

        let ids: Vec<CheckId> = attention(&report).iter().map(|check| check.id).collect();

        assert_eq!(ids, [CheckId::GhSignedIn, CheckId::Keyring]);
        assert_eq!(summary(Some(&report)), Summary::Ready { to_look_at: 2 });
        assert_eq!(summary(None), Summary::Checking);
        let none = SetupReport {
            ready: false,
            ..SetupReport::default()
        };
        assert_eq!(summary(Some(&none)), Summary::NotReady { to_fix: 0 });
    }

    #[test]
    fn an_unconnected_linear_stays_quiet_and_a_broken_one_wants_a_look() {
        let mut report = report();
        let linear = |report: &mut SetupReport, state: CheckState| {
            for check in &mut report.checks {
                if check.id == CheckId::Linear {
                    check.state = state.clone();
                }
            }
        };
        linear(
            &mut report,
            CheckState::Warning(CheckProblem::LinearNotConnected),
        );
        let ids: Vec<CheckId> = attention(&report).iter().map(|check| check.id).collect();
        assert_eq!(ids, [CheckId::GhSignedIn, CheckId::Keyring]);
        linear(
            &mut report,
            CheckState::Warning(CheckProblem::LinearReconnect { count: 1 }),
        );
        let ids: Vec<CheckId> = attention(&report).iter().map(|check| check.id).collect();
        assert_eq!(
            ids,
            [CheckId::GhSignedIn, CheckId::Keyring, CheckId::Linear]
        );
    }

    #[test]
    fn an_unconnected_tracker_leaves_nothing_to_look_at() {
        let report = SetupReport {
            ready: true,
            checks: [
                (CheckId::Linear, CheckProblem::LinearNotConnected),
                (CheckId::Kaneo, CheckProblem::KaneoNotConnected),
            ]
            .map(|(id, problem)| {
                crate::model::setup::testing::check(id, CheckState::Warning(problem), Role::Optional, Vec::new())
            })
            .into(),
            ..SetupReport::default()
        };

        assert_eq!(summary(Some(&report)), Summary::Ready { to_look_at: 0 });
    }

    #[test]
    fn git_breaks_work_and_a_forge_does_only_while_none_is_ready() {
        let mut report = report();
        assert_eq!(
            broken(Some(&report)),
            Some(CheckId::GhSignedIn),
            "no forge is ready"
        );
        assert_eq!(broken(None), None);
        report.forge_ready = true;
        assert_eq!(broken(Some(&report)), None, "a forge is ready");
        report.forge_ready = false;
        for check in &mut report.checks {
            if check.id == CheckId::GhSignedIn {
                check.relevant = false;
            }
        }
        assert_eq!(broken(Some(&report)), None, "irrelevant to this user");
        for check in &mut report.checks {
            if check.id == CheckId::Git {
                check.state = CheckState::Failed(CheckProblem::GitMissing);
            }
        }
        assert_eq!(broken(Some(&report)), Some(CheckId::Git));
    }

    #[test]
    fn the_git_poll_runs_only_while_something_shows_git_failing() {
        use crate::model::View;
        use crate::model::settings::{Pane, Route};

        let mut report = report();
        let diagnostics = View::Settings(Route::to(Pane::Diagnostics));
        // Git passes: nothing to wait for, wherever the user is.
        assert!(!super::git_poll_wanted(&diagnostics, false, Some(&report)));
        for check in &mut report.checks {
            if check.id == CheckId::Git {
                check.state = CheckState::Failed(CheckProblem::GitMissing);
            }
        }

        assert!(super::git_poll_wanted(&diagnostics, false, Some(&report)));
        assert!(super::git_poll_wanted(
            &View::Onboarding,
            true,
            Some(&report)
        ));
        assert!(
            !super::git_poll_wanted(&View::Onboarding, false, Some(&report)),
            "the wizard is on another step"
        );
        assert!(!super::git_poll_wanted(
            &View::Workspace,
            true,
            Some(&report)
        ));
        assert!(
            !super::git_poll_wanted(
                &View::Settings(Route::to(Pane::General)),
                true,
                Some(&report)
            ),
            "Settings is on another pane"
        );
    }
}
