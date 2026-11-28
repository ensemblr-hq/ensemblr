//! What a failure row reads beyond its entry: the newest failure, the armed
//! Continue at reset and its refusal, and the Sign-in row under the newest
//! signed-out failure (phase 23).

use ensemblr_core::HarnessId;
use ensemblr_core::setup::CheckId;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use gpui::{
    AnyElement, App, IntoElement as _, ParentElement as _, SharedString, Styled as _, div, px,
};

use super::row;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::lines::ResetFacts;
use crate::model::fix_row::{self, Plan};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::prefs::Prefs;
use crate::strings::chat::timeline::sign_in;
use crate::ui::fix_controls;

/// How far the Sign-in row sits in, under the failed mark's text.
const SIGN_IN_INDENT: f32 = 24.;

/// The seq of the newest failure entry of `timeline`.
fn latest_failure(timeline: &SessionTimeline) -> Option<TimelineSeq> {
    timeline.rows().iter().rev().find_map(|row| match row {
        Row::Entry(entry) if matches!(entry.entry.kind, EntryKind::Failure { .. }) => {
            Some(entry.entry.seq)
        }
        _ => None,
    })
}

/// The plan of `harness`'s Sign-in under a failure row: the controls the
/// Setup report offers for this computer, `None` while it offers none.
fn sign_in_plan(harness: HarnessId, cx: &App) -> Option<(Plan, String)> {
    let prefs = Prefs::get(cx)?;
    let report = prefs.onboarding.read(cx).report();
    let check = report
        .checks
        .iter()
        .find(|check| check.id == CheckId::Harness(harness))?;
    let plan = fix_row::plan(check, &report.runs, true);
    fix_controls::replaces_buttons(&plan).then(|| (plan, format!("failure-{harness:?}")))
}

/// What the rows of `timeline` read about Continue at reset.
pub(super) fn facts<'a>(timeline: &'a SessionTimeline, cx: &App) -> ResetFacts<'a> {
    ResetFacts {
        latest_failure: latest_failure(timeline),
        armed: timeline
            .summary()
            .map(|summary| summary.continue_at)
            .or_else(|| row::summary_of(timeline, cx, |summary| summary.continue_at))
            .flatten(),
        refused: timeline.continue_refused(),
    }
}

/// The Sign-in row under `timeline`'s newest signed-out failure: the
/// Harness's Sign-in controls (its buttons, or the run in progress), or
/// the command to run by hand while Setup offers none.
pub(super) fn sign_in_row(timeline: &SessionTimeline, cx: &App) -> Option<AnyElement> {
    let harness = row::agent(timeline, cx)?;
    let controls = sign_in_plan(harness, cx)
        .and_then(|(plan, key)| fix_controls::controls(&plan, &key, cx))
        .or_else(|| {
            let command = SharedString::from(sign_in(harness)?);
            Some(ensemblr_ui::parts::command_chip(
                "failure-sign-in-command",
                command,
                cx,
            ))
        })?;
    Some(
        div()
            .pl(px(SIGN_IN_INDENT))
            .child(controls)
            .into_any_element(),
    )
}
