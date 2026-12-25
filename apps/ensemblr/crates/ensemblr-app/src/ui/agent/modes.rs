//! Plan Mode, AFK, the plan's review and the compute queue's panel (phase
//! 11, Builder A; DL §2.3, §4.1). AFK's tab and border are a neutral tint,
//! never blue: blue means Needs you (ADR 0119; Q20); the toggles alone wear
//! the accent while on (the owner's call, 2026-11-06). Every word through
//! `strings::agent::modes`.
//!
//! - here: the two toggles, AFK's composer border, tab tint and mark, and
//!   the seven commands;
//! - `review`: the plan's review bar (the composer's header), the
//!   timeline's Plan card and the decision's line;
//! - `queue`: the compute queue's panel in the sidebar.

mod queue;
mod review;

use ensemblr_client::{FileRef, PlanAnswer};
use ensemblr_core::activity::Mark;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use gpui::base::Root;
use gpui::{
    AnyElement, AnyWindowHandle, App, Entity, Hsla, IntoElement, ParentElement as _, Styled as _,
    Window, canvas, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, h_flex};

use crate::command::agent::AgentCommand;
use crate::command::{CommandId, Keys, find};
use crate::model::View;
use crate::model::chat::TabKey;
use crate::model::status::Tone;
use crate::state::agent::modes::{self as state, ModesWatch, Queue, Reveal};
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerState;
use crate::state::review::Preview;
use crate::strings::agent::modes as words;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::main_window::MainWindow;
use crate::ui::status_mark;

pub(crate) use queue::QueuePanel;
pub(crate) use review::{plan_bar, plan_card, plan_decided};

/// Lucide's `keyboard-off` (ISC licence), which the icon bundle leaves out.
const KEYBOARD_OFF: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 4a2 2 0 0 1 2 2"/><path d="M22 6v10.41"/><path d="M7 16h9"/><path d="M9.69 4H20"/><path d="M14 8h.01"/><path d="M18 8h.01"/><path d="m2 2 20 20"/><path d="M20 20H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2"/><path d="M6 8h.01"/><path d="M8 12h.01"/></svg>"##;

/// How much ink an AFK tab's background takes (DL §2.1: sunken, about 5%).
const TINT: f32 = 0.05;

/// `id`'s chord, from the command table, as the keyboard names it.
fn chord(id: AgentCommand) -> Option<String> {
    match find(CommandId::Agent(id))?.keys {
        Keys::Context(_, keys) | Keys::Global(keys) => Some(crate::strings::commands::chord(keys)),
        _ => None,
    }
}

/// The composer's Plan and AFK toggles, in the attachments' group: icon
/// buttons like theirs, on in the accent on its soft fill (the owner's
/// call, 2026-11-06), their state from the open tab's
/// `SessionSummary.modes` (a draft tab's from its draft), the daemon
/// deciding which may be on.
#[expect(
    clippy::unnecessary_wraps,
    reason = "phase 11's seam answers an Option, which step 0's answered None"
)]
pub(crate) fn toggles(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let modes = state::facts(composer, cx).modes;
    let toggle = |command: AgentCommand, on: bool| {
        let plan = command == AgentCommand::TogglePlanMode;
        let (name, does, id) = if plan {
            (
                words::PLAN.get(),
                words::PLAN_DOES.get(),
                "composer-plan-mode",
            )
        } else {
            (words::AFK.get(), words::AFK_DOES.get(), "composer-afk")
        };
        let text = words::toggle_tip(name, on, does);
        let tooltip = chord(command).map_or_else(
            || Tip::new(text.clone()),
            |keys| Tip::new(text.clone()).shortcut(keys),
        );
        let icon = if plan {
            Icon::default().path("icons/list-checks.svg")
        } else {
            Icon::default().data(KEYBOARD_OFF)
        };
        let composer = composer.clone();
        let button = Button::new(id)
            .ghost()
            .icon(icon)
            .tip(tooltip)
            .probe(id)
            .on_click(move |_, window, cx| {
                let (app, tab) = {
                    let state = composer.read(cx);
                    (state.app().clone(), state.tab())
                };
                state::toggle(&app, tab, plan, window.window_handle(), cx);
            });
        ensemblr_ui::state::toggle(button, on, cx)
    };
    // The watch tells the composer when the modes or the plan change.
    let watch = {
        let composer = composer.clone();
        canvas(
            move |_, window, cx| {
                let _watch = window
                    .use_keyed_state("modes-watch", cx, |_, cx| ModesWatch::new(&composer, cx));
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_0()
    };
    Some(
        h_flex()
            .relative()
            .flex_none()
            .gap(px(ensemblr_ui::composer_frame::CONTROL_GAP))
            .child(toggle(AgentCommand::TogglePlanMode, modes.plan))
            .child(toggle(AgentCommand::ToggleAfkMode, modes.afk))
            .child(watch)
            .into_any_element(),
    )
}

/// The composer's border while AFK is on: the secondary grey, a step
/// stronger than the input's own, never the needs blue (Q20).
pub(crate) fn border(composer: &Entity<ComposerState>, cx: &App) -> Option<Hsla> {
    state::facts(composer, cx)
        .modes
        .afk
        .then(|| cx.theme().muted_foreground)
}

/// A chat tab's background while AFK is on: a neutral tint, about 5% ink.
pub(crate) fn tab_tint(modes: SessionModes, cx: &App) -> Option<Hsla> {
    modes.afk.then(|| cx.theme().foreground.opacity(TINT))
}

/// The icon an AFK tab shows in place of `mark`, once it settles: a
/// keyboard-off glyph instead of the chat icon, as large as the tab icons;
/// a working tab keeps its icon and spinner badge, and every other state its own glyph.
pub(crate) fn afk_mark(mark: Mark, modes: SessionModes, cx: &App) -> Option<AnyElement> {
    (modes.afk && mark == Mark::Idle).then(|| {
        gpui::div()
            .flex_none()
            .size(px(status_mark::TAB_ICON))
            .child(
                Icon::default()
                    .data(KEYBOARD_OFF)
                    .size(px(status_mark::TAB_ICON))
                    .text_color(status_mark::color(Tone::Idle, cx)),
            )
            .into_any_element()
    })
}

/// Runs one of Builder A's commands on the open tab.
pub(crate) fn run(
    id: AgentCommand,
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    window: &mut Window,
    cx: &mut App,
) {
    let _ = chat;
    let handle = window.window_handle();
    if id == AgentCommand::ShowComputeQueue {
        let queue = Queue::of(app, cx);
        if queue.read(cx).jobs().is_empty() {
            say(handle, words::QUEUE_EMPTY.get(), cx);
        } else {
            queue.update(cx, |_, cx| cx.emit(Reveal));
        }
        return;
    }
    let Some((_, tab)) = state::open_tab(app, cx) else {
        return;
    };
    let session = match tab {
        TabKey::Session(session) => Some(session),
        TabKey::Draft(_) => None,
    };
    match (id, session) {
        (AgentCommand::TogglePlanMode, _) => state::toggle(app, tab, true, handle, cx),
        (AgentCommand::ToggleAfkMode, _) => state::toggle(app, tab, false, handle, cx),
        (AgentCommand::ApprovePlan, Some(session)) => {
            state::answer(
                app,
                session,
                PlanAnswer::Approve { message: None },
                handle,
                cx,
            );
        }
        (AgentCommand::RefinePlan, Some(session)) => {
            state::answer(app, session, PlanAnswer::Refine, handle, cx);
        }
        // The menu's Hand Off keeps the model; the bar's menu picks one.
        (AgentCommand::HandOffPlan, Some(session)) => {
            state::answer(
                app,
                session,
                PlanAnswer::HandOff { model: None },
                handle,
                cx,
            );
        }
        (AgentCommand::OpenPlan, Some(_)) => {
            if let Some(composer) = state::composer_of(tab, cx) {
                open_plan(&composer, handle, cx);
            }
        }
        _ => tracing::debug!(?id, "no Session's plan waits in the open tab"),
    }
}

/// Opens `composer`'s plan: its file in a preview tab (phase 10's code
/// surface), else its card in the timeline.
fn open_plan(composer: &Entity<ComposerState>, window: AnyWindowHandle, cx: &mut App) {
    let state = composer.read(cx);
    let timeline = state.timeline().cloned();
    let TabKey::Session(session) = state.tab() else {
        return;
    };
    let app = state.app().clone();
    let plan = timeline
        .as_ref()
        .and_then(|timeline| timeline.read(cx).detail())
        .and_then(|detail| detail.plan.as_ref())
        .map(|plan| plan.path.clone());
    let workspace = app
        .read(cx)
        .store()
        .sessions
        .get(&session)
        .map(|summary| summary.workspace);
    match (plan, workspace) {
        (Some(path), Some(workspace)) => open_file(&app, workspace, &path, window, cx),
        _ => {
            if let Some(timeline) = timeline {
                state::reveal_plan(&timeline, cx);
            }
        }
    }
}

/// Selects `workspace` in `app` when it is off screen, then opens `path`
/// relative to its worktree in a preview tab. A toast names the path in
/// `window` if it is invalid or the window has no review state.
///
/// Deferring through `cx` lets the window become available after the click
/// and lets the chat tabs follow the selection before the preview is emitted.
fn open_file(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    path: &str,
    window: AnyWindowHandle,
    cx: &mut App,
) {
    let place = app
        .read(cx)
        .store()
        .workspaces
        .get(&workspace)
        .map(|workspace| workspace.name.to_string())
        .unwrap_or_default();
    let toast = words::file_at(path, &place);
    let Ok(path) = RepoPath::parse(path) else {
        say(window, &toast, cx);
        return;
    };
    let state = app.read(cx);
    if state.view() != View::Workspace || state.selected() != Some(workspace) {
        app.update(cx, |app, cx| app.select(workspace, cx));
    }
    cx.defer(move |cx| {
        let review = window.update(cx, |root, _, cx| {
            let main = root.downcast::<Root>().ok()?.read(cx).view().clone();
            Some(
                main.downcast::<MainWindow>()
                    .ok()?
                    .read(cx)
                    .review()
                    .clone(),
            )
        });
        match review {
            Ok(Some(review)) => review.update(cx, |review, cx| {
                let file = FileRef::Workspace { path };
                let preview = Preview::File {
                    workspace,
                    worktree: None,
                    file,
                };
                review.open(preview, cx);
            }),
            _ => say(window, &toast, cx),
        }
    });
}

/// Says `text` in `window`, as a toast.
fn say(window: AnyWindowHandle, text: &str, cx: &mut App) {
    crate::state::toast::info(window, text.to_owned(), cx);
}

/// A small icon button with its tooltip, the queue's.
fn icon_button(
    id: impl Into<gpui::ElementId>,
    icon: impl Into<Icon>,
    tooltip: &'static str,
) -> Button {
    let icon: Icon = icon.into();
    Button::new(id).ghost().dense().icon(icon).tip(tooltip)
}

#[cfg(test)]
mod tests;
