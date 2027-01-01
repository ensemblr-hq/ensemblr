//! What a failed turn's row and a failed agent's opened card show, as the Task
//! and the app stand now (`model::failure`).

use concierge_core::Harness;
use ensemblr_ui::timeline::Failure;
use gpui::{App, Entity};

use crate::model::failure::{self, Around};
use crate::model::rows::Fold;
use crate::model::timeline::{FailedTurn, ToolCall, ToolResult};
use crate::ui::task_view::TaskView;

/// The row of the turn `failed`, the history's item `item`, in `view`.
pub(super) fn turn(view: &Entity<TaskView>, item: usize, failed: &FailedTurn, cx: &App) -> Failure {
    let harness = view.read(cx).model.read(cx).harness();
    failure::turn(
        failed,
        around(view, (harness, item), &Fold::Message(item), cx),
    )
}

/// What the opened card at `item` shows of its agent, which the call `call`
/// set to work and which failed with `result`.
pub(super) fn agent(
    view: &Entity<TaskView>,
    item: usize,
    (call, result): (&ToolCall, &ToolResult),
    cx: &App,
) -> Failure {
    let harness = call.agent.as_ref().map_or_else(
        || view.read(cx).model.read(cx).harness(),
        |agent| agent.harness,
    );
    let details = Fold::Details(call.call.as_str().into());
    failure::agent(result, around(view, (harness, item), &details, cx))
}

/// What the row of a failure on `harness` at the history's item `item` depends
/// on in `view`, its Details folded as `details`.
fn around(
    view: &Entity<TaskView>,
    (harness, item): (Harness, usize),
    details: &Fold<'_>,
    cx: &App,
) -> Around {
    let this = view.read(cx);
    let model = this.model.read(cx);
    let timeline = model.timeline();
    Around {
        harness,
        sign_in: model
            .app()
            .read(cx)
            .sign_in_after(harness, timeline.stamp(item)),
        details: this.history.is_open(details),
        picked_up: timeline.user_wrote_after(item),
        writes: model.can_write(),
    }
}
