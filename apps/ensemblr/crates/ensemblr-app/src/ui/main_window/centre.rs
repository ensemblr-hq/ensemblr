//! What the centre shows: the selected Workspace's landing card, the Board
//! or History, and, before there is anything to show, the empty, loading
//! and error states (the design language, §4.1): the frame stays, and one
//! sentence says what is going on, with the one thing to do next.

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use super::MainWindow;
use crate::command::{self, CommandId, Ctx};
use crate::model::{Connection, View};
use crate::strings::{commands, shell};
use crate::ui::landing;

impl MainWindow {
    /// The centre, for where the connection stands and what the user
    /// chose.
    pub(super) fn centre(&self, ctx: &Ctx, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        match app.connection() {
            Connection::Connecting => landing::skeleton(cx).into_any_element(),
            Connection::Unreachable => {
                failure(shell::UNREACHABLE, shell::UNREACHABLE_NEXT, cx).into_any_element()
            }
            Connection::Incompatible => {
                failure(shell::INCOMPATIBLE, shell::INCOMPATIBLE_NEXT, cx).into_any_element()
            }
            Connection::Ready => match app.view() {
                View::Board => self.board.clone().into_any_element(),
                View::History => self.history.clone().into_any_element(),
                View::Workspace if app.store().projects().next().is_none() => {
                    no_projects(ctx, cx).into_any_element()
                }
                View::Workspace => self.landing.clone().into_any_element(),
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
                .label(commands::label(CommandId::OpenProject))
                .disabled(!live)
                .on_click(|_, window, cx| {
                    window.dispatch_action(command::action(CommandId::OpenProject), cx);
                }),
        )
}

/// The daemon can't serve the window: what failed, in the block it failed
/// in, and what happens next (the design language, §4.1: never a banner
/// across the window).
fn failure(what: &'static str, next: &'static str, cx: &App) -> impl IntoElement {
    middle().child(
        h_flex()
            .items_start()
            .gap_2p5()
            .max_w(px(440.))
            .child(
                Icon::new(IconName::TriangleAlert)
                    .size(px(16.))
                    .mt(px(2.))
                    .text_color(cx.theme().danger),
            )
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
                    ),
            ),
    )
}
