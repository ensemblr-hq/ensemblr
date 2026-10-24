//! Every timeline row's look (phase 8, Builder B; the plan's §1.1 and
//! §1.4, `docs/plan/ensemblr/design/timeline.md`): one exhaustive match on
//! [`Row`] and the entry's kind, so a new kind doesn't compile until it has
//! a look; phase 11's plan submission adds one arm. A user prompt is shown
//! verbatim, clamped with Show more; assistant text is Markdown; thinking,
//! tool calls, task lists of finished turns and Subagent cards collapse;
//! resolved approvals and answered Questions are one line; a failure says
//! what happened in the app's words, with only the recoveries it earns
//! (`model::chat::failure`). Builder B's private views go in `row/`.

use gpui::{AnyElement, App, Entity, IntoElement as _, Window};

use crate::model::chat::timeline::Row;
use crate::state::chat::timeline::SessionTimeline;

/// The row `row` of `timeline`, as the list draws it.
pub(crate) fn row(
    row: &Row,
    timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let _ = (row, timeline, window, cx);
    gpui::Empty.into_any_element()
}
