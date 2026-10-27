//! What the centre shows: the selected Workspace's chat tabs (phase 8),
//! the Board or History, each a cached region, and, before there is
//! anything to show, the empty, loading and error states (the design
//! language, §4.1): the frame stays, and one sentence says what is going
//! on, with the one thing to do next.

use ensemblr_core::activity::Mark;
use ensemblr_core::timeline::TurnFailure;
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};

use super::{MainWindow, region};
use crate::command::{self, CommandId, Ctx};
use crate::model::layout::TIMELINE_MAX;
use crate::model::{Connection, View};
use crate::strings::shell;
use crate::ui::chat::tabs::STRIP_HEIGHT;
use crate::ui::status_mark::status_mark;

impl MainWindow {
    /// The centre, for where the connection stands and what the user
    /// chose.
    pub(super) fn centre(&self, ctx: &Ctx, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        match app.connection() {
            Connection::Connecting => skeleton(cx).into_any_element(),
            Connection::Unreachable => {
                failure(shell::UNREACHABLE, shell::UNREACHABLE_NEXT, ctx, cx).into_any_element()
            }
            Connection::Incompatible => {
                failure(shell::INCOMPATIBLE, shell::INCOMPATIBLE_NEXT, ctx, cx).into_any_element()
            }
            Connection::Ready => match app.view() {
                View::Board => region(self.board.clone()),
                View::History => region(self.history.clone()),
                View::Linear => region(self.linear.clone()),
                View::Workspace if app.store().projects().next().is_none() => {
                    no_projects(ctx, cx).into_any_element()
                }
                View::Workspace if app.selected().is_none() => middle()
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(cx.theme().muted_foreground)
                            .child(shell::NOTHING_SELECTED),
                    )
                    .into_any_element(),
                View::Workspace => region(self.chat.clone()),
                // Full-window views cover the body, centre and all.
                View::Cutover | View::Settings(_) | View::Onboarding => {
                    gpui::Empty.into_any_element()
                }
            },
        }
    }
}

/// Space for one sentence and its action, centred in the centre.
fn middle() -> gpui::Div {
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap_3()
        .p_6()
}

/// No Projects yet: the first thing to do is open one.
fn no_projects(ctx: &Ctx, cx: &App) -> impl IntoElement {
    let live = command::availability(CommandId::OpenProject, ctx).is_live();
    middle()
        .child(
            div()
                .text_size(px(14.))
                .text_color(cx.theme().muted_foreground)
                .child(shell::NO_PROJECTS),
        )
        .child(
            Button::new("open-first-project")
                .primary()
                .label(shell::OPEN_PROJECT)
                .disabled(!live)
                .on_click(|_, window, cx| {
                    window.dispatch_action(command::action(CommandId::OpenProject), cx);
                }),
        )
}

/// The daemon can't serve the window: what failed, in the block it failed
/// in, what happens next, and Retry (the design language, §4.1: never a
/// banner across the window).
fn failure(what: &'static str, next: &'static str, ctx: &Ctx, cx: &App) -> impl IntoElement {
    let live = command::availability(CommandId::Retry, ctx).is_live();
    middle().child(
        h_flex()
            .items_start()
            .gap_2p5()
            .max_w(px(440.))
            .child(div().flex_none().mt(px(4.)).child(status_mark(
                Mark::Failed {
                    failure: TurnFailure::Disconnected,
                },
                cx,
            )))
            .child(
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(what),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(next),
                    )
                    .child(
                        h_flex().pt_1().child(
                            Button::new("retry-connecting")
                                .small()
                                .text()
                                .label(shell::RETRY)
                                .disabled(!live)
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(command::action(CommandId::Retry), cx);
                                }),
                        ),
                    ),
            ),
    )
}

/// The centre while the app connects: the chat tabs' frame, a strip with
/// flat bars for two tabs and the composer's box with bars for its line
/// and toolbar, so nothing moves when the Workspace's chat lands (the
/// design language, §4.1: no shimmer).
fn skeleton(cx: &App) -> impl IntoElement {
    let bar = |width: f32, height: f32| {
        div()
            .flex_none()
            .w(px(width))
            .h(px(height))
            .rounded_md()
            .bg(cx.theme().skeleton)
    };
    let tab = |width: f32| {
        h_flex()
            .h_full()
            .px_3()
            .gap_2()
            .child(bar(12., 12.))
            .child(bar(width, 11.))
    };
    v_flex()
        .size_full()
        .child(
            h_flex()
                .h(px(STRIP_HEIGHT))
                .flex_none()
                .px_2()
                .gap_0p5()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(tab(120.))
                .child(tab(96.)),
        )
        .child(div().flex_1())
        .child(
            div()
                .w_full()
                .max_w(px(TIMELINE_MAX + 48.))
                .mx_auto()
                .px_6()
                .pb_4()
                .child(
                    v_flex()
                        .w_full()
                        .gap_3()
                        .px_2p5()
                        .pt_3()
                        .pb_2p5()
                        .rounded_xl()
                        .border_1()
                        .border_color(cx.theme().input)
                        .bg(cx.theme().background)
                        .child(bar(260., 13.))
                        .child(h_flex().gap_2().child(bar(16., 16.)).child(bar(96., 11.))),
                ),
        )
}
