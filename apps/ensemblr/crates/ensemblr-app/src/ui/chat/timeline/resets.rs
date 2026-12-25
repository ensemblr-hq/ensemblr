//! What a failure row reads beyond its entry: the newest failure, the armed
//! Continue at reset and its refusal, and the Sign-in row under the newest
//! signed-out failure (phase 23).

use ensemblr_core::HarnessId;
use ensemblr_core::setup::CheckId;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use gpui::{AnyElement, App};

use super::row;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::lines::{ResetFacts, SignInFacts};
use crate::model::fix_row::{self, Plan};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::prefs::Prefs;
use crate::ui::fix_controls;

/// The seq of the newest failure entry of `timeline`, when it ended the
/// newest turn: a failure a later turn followed is recovered, and has no
/// live control. `None` while the window holds only older entries: the
/// summary doesn't carry the newest turn, so no row can claim it.
fn latest_failure(timeline: &SessionTimeline) -> Option<TimelineSeq> {
    if !timeline.holds_newest() {
        return None;
    }
    let newest = timeline.rows().iter().rev().find_map(|row| match row {
        Row::Entry(entry) => Some(entry.entry.turn),
        _ => None,
    })?;
    timeline.rows().iter().rev().find_map(|row| match row {
        Row::Entry(entry)
            if matches!(entry.entry.kind, EntryKind::Failure { .. })
                && entry.entry.turn == newest =>
        {
            Some(entry.entry.seq)
        }
        _ => None,
    })
}

/// The plan of `harness`'s Sign-in, as the start block offers it: the run
/// when one goes on, else the buttons. `None` for a Harness with no sign-in
/// of its own.
fn sign_in_plan(harness: HarnessId, cx: &App) -> Option<Plan> {
    let prefs = Prefs::get(cx)?;
    let report = prefs.onboarding.read(cx).report();
    fix_row::sign_in_again(harness, &report.runs)
}

/// Where `harness`'s Sign-in stands, when Setup can run one.
fn sign_in_facts(harness: HarnessId, cx: &App) -> Option<SignInFacts> {
    let plan = sign_in_plan(harness, cx)?;
    let report = Prefs::get(cx)?.onboarding.read(cx).report();
    Some(SignInFacts {
        running: matches!(&plan, Plan::Run { run, .. } if run.is_active()),
        signed_in: report
            .checks
            .iter()
            .find(|check| check.id == CheckId::Harness(harness))
            .is_some_and(|check| check.state.passes()),
    })
}

/// The name of the other Environment `timeline`'s Session runs on, when it
/// isn't this computer's.
fn environment_elsewhere(timeline: &SessionTimeline, cx: &App) -> Option<String> {
    row::workspace(timeline, cx)
        .and_then(|workspace| crate::ui::setup::environment_elsewhere(workspace, cx))
}

/// Whether `timeline`'s Session runs on another Environment, whose
/// sign-in this computer's Setup doesn't report.
fn on_another_environment(timeline: &SessionTimeline, cx: &App) -> bool {
    environment_elsewhere(timeline, cx).is_some()
}

/// What the rows of `timeline` read beyond their entries: the newest
/// failure, the armed Continue at reset and its refusal, the Session's
/// modes and its Harness's Sign-in.
pub(super) fn facts<'a>(timeline: &'a SessionTimeline, cx: &App) -> ResetFacts<'a> {
    ResetFacts {
        latest_failure: latest_failure(timeline),
        armed: timeline
            .summary()
            .map(|summary| summary.continue_at)
            .or_else(|| row::summary_of(timeline, cx, |summary| summary.continue_at))
            .flatten(),
        refused: timeline.continue_refused(),
        start_blocked: timeline
            .summary()
            .map(|summary| summary.problem.is_some())
            .or_else(|| row::summary_of(timeline, cx, |summary| summary.problem.is_some()))
            .unwrap_or(false),
        modes: timeline
            .summary()
            .map(|summary| summary.modes)
            .or_else(|| row::summary_of(timeline, cx, |summary| summary.modes)),
        sign_in: row::agent(timeline, cx).and_then(|harness| {
            if on_another_environment(timeline, cx) {
                remote_sign_in_facts(harness)
            } else {
                sign_in_facts(harness, cx)
            }
        }),
    }
}

/// The Sign-in facts of a Session on another Environment: its sign-in is the
/// command to run there, which this computer's Setup can't report, so the
/// row draws the slot (which shows that command) and never waits on it.
/// `None` for a Harness with no sign-in command.
fn remote_sign_in_facts(harness: HarnessId) -> Option<SignInFacts> {
    fix_row::sign_in_command(harness)?;
    Some(SignInFacts {
        running: false,
        signed_in: true,
    })
}

/// The Sign-in controls of `timeline`'s Harness, drawn in a signed-out
/// row's recovery line in place of its Sign in button: the buttons, or the
/// run in progress with its Stop. `key` keeps each row's controls apart.
pub(super) fn sign_in_controls(
    timeline: &SessionTimeline,
    key: &str,
    cx: &App,
) -> Option<AnyElement> {
    let harness = row::agent(timeline, cx)?;
    if let Some(environment) = environment_elsewhere(timeline, cx) {
        return crate::ui::setup::sign_in_on(harness, &environment, cx);
    }
    let plan = sign_in_plan(harness, cx)?;
    fix_controls::controls(&plan, &format!("{key}-{harness:?}"), cx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::chat::timeline::rows::EntryRow;
    use crate::state::chat::timeline::tests::session;
    use crate::ui::snapshots::chat::fixtures::entry;
    use ensemblr_core::timeline::TurnFailure;
    use gpui::{AppContext as _, TestAppContext};
    use std::sync::Arc;

    /// One failed-turn row (seq 7, turn 1), the newest entry of a window.
    ///
    /// Returns the rows a `SessionTimeline::with_rows` window holds.
    fn failure_rows() -> Vec<Row> {
        vec![Row::Entry(Arc::new(EntryRow {
            entry: entry(
                7,
                1,
                EntryKind::Failure {
                    failure: TurnFailure::Other,
                    detail: None,
                },
            ),
            followers: Vec::new(),
            steps: Vec::new(),
        }))]
    }

    #[gpui::test]
    fn a_window_holding_the_newest_entry_lets_its_failure_claim_the_switch(
        cx: &mut TestAppContext,
    ) {
        let timeline =
            cx.new(|_| SessionTimeline::with_rows(session(), failure_rows(), Vec::new(), None));
        timeline.read_with(cx, |timeline, _| {
            assert!(timeline.holds_newest());
            assert_eq!(latest_failure(timeline), Some(TimelineSeq(7)));
        });
    }

    #[gpui::test]
    fn a_timeline_without_the_newest_entry_gives_no_row_the_switch(cx: &mut TestAppContext) {
        let timeline = cx.new(|cx| SessionTimeline::offline(session(), cx));
        timeline.read_with(cx, |timeline, _| {
            assert_eq!(latest_failure(timeline), None);
        });
    }

    #[gpui::test]
    fn a_detached_window_with_a_rate_limit_row_gives_no_row_the_switch(cx: &mut TestAppContext) {
        let rows = vec![Row::Entry(Arc::new(EntryRow {
            entry: entry(
                7,
                1,
                EntryKind::Failure {
                    failure: TurnFailure::RateLimit { resets_at: Some(1) },
                    detail: None,
                },
            ),
            followers: Vec::new(),
            steps: Vec::new(),
        }))];
        let timeline = cx.new(|cx| {
            let mut timeline = SessionTimeline::offline(session(), cx);
            timeline.show_detached_rows(rows);
            timeline
        });
        timeline.read_with(cx, |timeline, _| {
            assert!(!timeline.holds_newest());
            assert_eq!(latest_failure(timeline), None);
        });
    }

    #[test]
    fn a_remote_sign_in_never_waits_and_needs_a_command() {
        let facts = remote_sign_in_facts(HarnessId::ClaudeCode).expect("claude has a command");
        assert!(!facts.running && facts.signed_in);
    }
}
