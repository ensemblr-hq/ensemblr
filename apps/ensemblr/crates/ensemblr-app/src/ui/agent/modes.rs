//! Plan Mode, AFK, the plan's review and the compute queue's panel (phase
//! 11, Builder A; DL §2.3, §4.1). AFK's look is a neutral tint, never blue:
//! blue means Needs you (ADR 0119; Q20). Every word through
//! `strings::agent::modes`.

use ensemblr_core::activity::Mark;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::plan::PlanDecision;
use gpui::{AnyElement, App, Context, Entity, Hsla, IntoElement, Render, Window, div};

use crate::command::agent::AgentCommand;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::chat::view::ChatTabsView;

/// The composer's Plan and AFK toggles, after the model picker: ghost
/// buttons, selected with the secondary fill, their state from the open
/// tab's `SessionSummary.modes` (a draft tab's from its draft), the
/// daemon deciding which may be on.
pub(crate) fn toggles(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let _ = (composer, cx);
    None
}

/// The composer's border while AFK is on, if it differs from the input's.
pub(crate) fn border(composer: &Entity<ComposerState>, cx: &App) -> Option<Hsla> {
    let _ = (composer, cx);
    None
}

/// The plan's review bar, the composer's header while the open tab's plan
/// waits ("Plan ready for review", Open plan, Approve, Refine, Hand off)
/// or is being refined.
pub(crate) fn plan_bar(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let _ = (composer, cx);
    None
}

/// The timeline's Plan card: the title, a path chip, the Markdown collapsed
/// near twelve lines with Show more, the revision.
pub(crate) fn plan_card(
    entry: &EntryRow,
    timeline: &Entity<SessionTimeline>,
    cx: &mut App,
) -> Option<AnyElement> {
    let _ = (entry, timeline, cx);
    None
}

/// The timeline's line for a decision on the plan.
pub(crate) fn plan_decided(decision: PlanDecision, cx: &App) -> Option<AnyElement> {
    let _ = (decision, cx);
    None
}

/// A chat tab's background while AFK is on: a neutral tint, about 5% ink.
pub(crate) fn tab_tint(modes: SessionModes, cx: &App) -> Option<Hsla> {
    let _ = (modes, cx);
    None
}

/// The mark an AFK tab shows in place of `mark`, once it settles: a
/// keyboard-off glyph instead of the idle ring; a working tab keeps its
/// Working mark.
pub(crate) fn afk_mark(mark: Mark, modes: SessionModes, cx: &App) -> Option<AnyElement> {
    let _ = (mark, modes, cx);
    None
}

/// Runs one of Builder A's commands on the open tab.
pub(crate) fn run(
    id: AgentCommand,
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = (app, chat, window, cx);
    tracing::info!(?id, "phase 11's Builder A brings this command");
}

/// The compute queue's panel, in the sidebar above its footer: absent
/// while the queue is empty; a row per job with its label, Workspace,
/// `Queued #n` or `Running m:ss`, Start now, Cancel and Open log.
pub(crate) struct QueuePanel {
    app: Entity<AppState>,
}

impl QueuePanel {
    /// The panel of `app`'s queue.
    pub(crate) const fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let _ = cx;
        Self { app }
    }

    /// Its app.
    #[expect(dead_code, reason = "phase 11 step 0: Builder A reads it")]
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }
}

impl Render for QueuePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
    }
}
