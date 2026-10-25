//! A failed turn (the plan's §1.4): the triangle, one sentence in the
//! app's words, what happens next, and only the recoveries that failure
//! earns (`model::chat::failure`), announced as an alert. A rate limit
//! counts down to its reset, ticking once a second only while the row is
//! drawn. Continue, Retry and Edit prompt go to the composer as
//! `command::chat::Recover`; a tool refused in Read only opens the
//! Permission mode menu on the row itself. A stopped turn is a notice.

use ensemblr_core::WorkspaceId;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::TurnFailure;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};

use super::frame::{self, READ, SMALL};
use super::resolved;
use crate::command::chat::Recover;
use crate::model::chat::failure::{REFUSED, Recovery, recoveries};
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline as words;
use crate::strings::shell;

/// A failed turn's row.
pub(super) fn failure(
    entry: &EntryRow,
    failure: TurnFailure,
    timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    if failure == TurnFailure::Interrupted {
        return resolved::centred(words::YOU_STOPPED, cx);
    }
    let seq = entry.entry.seq;
    let agent = frame::agent(timeline, cx);
    let said = words::failure(failure, agent);
    let next = match failure {
        TurnFailure::RateLimit {
            resets_at: Some(resets_at),
        } => {
            let countdown = window.use_keyed_state(("countdown", seq.0), cx, |_, _| Countdown {
                resets_at,
                tick: None,
            });
            Some(countdown_line(countdown, cx))
        }
        failure => words::failure_next(failure, agent)
            .map(|(before, command, after)| next_line(before, command, after, cx)),
    };
    let turn = entry.entry.turn;
    let actions = recoveries(failure)
        .iter()
        .map(|recovery| recover_button(*recovery, turn, seq.0))
        .collect::<Vec<_>>();
    frame_row(seq.0, said, next, actions, cx)
}

/// The row of a tool the daemon refused because the Workspace is Read
/// only: the sentence and the Permission mode menu.
pub(super) fn refused(
    entry: &EntryRow,
    tool: &str,
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> AnyElement {
    let read = timeline.read(cx);
    let session = read.session();
    let workspace = read.summary().map(|summary| summary.workspace).or_else(|| {
        frame::app(cx).and_then(|app| {
            app.read(cx)
                .store()
                .sessions
                .get(&session)
                .map(|summary| summary.workspace)
        })
    });
    let mode = read.detail().map(|detail| detail.mode);
    let actions = REFUSED
        .iter()
        .map(|_| mode_menu(entry.entry.seq.0, workspace, mode))
        .collect();
    frame_row(entry.entry.seq.0, words::refused(tool), None, actions, cx)
}

/// The frame every failure shares.
fn frame_row(
    id: u64,
    said: String,
    next: Option<AnyElement>,
    actions: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    h_flex()
        .id(("failure", id))
        .role(gpui::Role::Alert)
        .aria_label(SharedString::from(said.clone()))
        .w_full()
        .items_start()
        .gap(px(10.))
        .px(px(frame::LINE_PAD))
        .py_0p5()
        .child(div().flex_none().mt(px(4.)).child(frame::failed_mark(cx)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_size(px(READ))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(said),
                )
                .children(next)
                .when(!actions.is_empty(), |body| {
                    body.child(h_flex().mt_1().gap_1p5().children(actions))
                }),
        )
        .into_any_element()
}

/// What happens next, a command in mono.
fn next_line(
    before: String,
    command: Option<&'static str>,
    after: &'static str,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    h_flex()
        .flex_wrap()
        .text_sm()
        .text_color(theme.muted_foreground)
        .child(before)
        .when_some(command, |line, command| {
            line.child(
                div()
                    .px_1()
                    .rounded_sm()
                    .bg(theme.muted)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(px(SMALL))
                    .text_color(theme.foreground)
                    .child(command),
            )
        })
        .child(after)
        .into_any_element()
}

/// Continue, Retry or Edit prompt: asks the composer through
/// `command::chat::Recover`.
fn recover_button(recovery: Recovery, turn: u32, id: u64) -> AnyElement {
    Button::new(SharedString::from(format!("recover-{id}-{recovery:?}")))
        .outline()
        .small()
        .label(words::recovery(recovery))
        .on_click(move |_, window, cx| {
            window.dispatch_action(Box::new(Recover { recovery, turn }), cx);
        })
        .into_any_element()
}

/// Change permission mode: a menu of the modes, the current one checked,
/// set through `AppState` for the Workspace.
fn mode_menu(id: u64, workspace: Option<WorkspaceId>, mode: Option<PermissionMode>) -> AnyElement {
    Button::new(("permission-mode", id))
        .outline()
        .small()
        .label(words::recovery(Recovery::ChangePermissionMode))
        .dropdown_caret(true)
        .disabled(workspace.is_none())
        .dropdown_menu(move |menu, _, _| {
            PermissionMode::ALL.into_iter().fold(menu, |menu, choice| {
                menu.item(
                    PopupMenuItem::new(shell::permission(choice))
                        .checked(mode == Some(choice))
                        .on_click(move |_, window, cx| {
                            if let Some(workspace) = workspace {
                                set_mode(workspace, choice, window, cx);
                            }
                        }),
                )
            })
        })
        .into_any_element()
}

/// Sets `workspace`'s Permission mode to `mode` through `AppState`; a
/// refusal is said in the window.
fn set_mode(workspace: WorkspaceId, mode: PermissionMode, window: &mut Window, cx: &mut App) {
    let Some(app) = frame::app(cx) else {
        return;
    };
    let window = window.window_handle();
    app.update(cx, |app, cx| {
        app.set_permission_mode(workspace, Some(mode), Some(window), cx)
            .detach();
    });
}

/// "It resets in 1:42:10.", from the countdown that ticks.
fn countdown_line(countdown: Entity<Countdown>, cx: &App) -> AnyElement {
    h_flex()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(countdown)
        .into_any_element()
}

/// A rate limit's countdown: draws the time left from the app's clock and,
/// while it is drawn and the clock runs, draws again a second later. A row
/// scrolled away isn't drawn, so its countdown stops.
pub(super) struct Countdown {
    resets_at: i64,
    tick: Option<Task<()>>,
}

impl Render for Countdown {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
        let left = words::countdown(self.resets_at, now);
        let frozen = matches!(
            cx.try_global::<ensemblr_ui::clock::Clock>(),
            Some(ensemblr_ui::clock::Clock::Frozen(_))
        );
        self.tick = (self.resets_at > now && !frozen).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(frame::TICK).await;
                let _gone = this.update(cx, |_, cx| cx.notify());
            })
        });
        let (before, after) = words::RESETS_IN;
        h_flex()
            .child(before)
            .child(
                frame::tabular(div())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground)
                    .child(left),
            )
            .child(after)
    }
}
