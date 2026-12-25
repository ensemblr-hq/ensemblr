//! The shown timeline and its rows, approval and question views.

use ensemblr_ui::question::QuestionCard;
use gpui::{AppContext as _, Context, Entity, WeakEntity, Window};

use super::ChatTabsView;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::chat::approval::ApprovalCard;
use crate::ui::chat::timeline::TimelineView;

/// The open tab's timeline, its view and the two cards that can take its
/// composer's place.
pub(super) struct ShownTimeline {
    pub(super) timeline: Entity<SessionTimeline>,
    pub(super) view: Entity<TimelineView>,
    pub(super) approval: Entity<ApprovalCard>,
    pub(super) questions: Entity<QuestionCard>,
}

/// The views of `timeline`: its rows, which belong to `chat`, and the cards
/// for what it waits on, answering through `app`'s client.
pub(super) fn shown_timeline(
    app: &Entity<AppState>,
    chat: WeakEntity<ChatTabsView>,
    timeline: Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut Context<'_, ChatTabsView>,
) -> ShownTimeline {
    let view = cx.new(|cx| TimelineView::new(timeline.clone(), cx).in_chat(chat));
    let approval = {
        let (app, timeline) = (app.clone(), timeline.clone());
        cx.new(|cx| ApprovalCard::new(app, timeline, cx))
    };
    let questions = crate::ui::chat::questions::card(app, &timeline, window, cx);
    ShownTimeline {
        timeline,
        view,
        approval,
        questions,
    }
}

