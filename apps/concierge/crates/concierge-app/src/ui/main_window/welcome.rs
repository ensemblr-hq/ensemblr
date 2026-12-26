//! What the content pane shows while nothing is open: the brand, a line, and
//! the buttons that start a Chat or a Cowork task.

use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, IconName, h_flex, v_flex};

use super::MainWindow;
use crate::model::grants::HELD_BACK;
use crate::model::harness::welcome_question;
use crate::model::status::Connection;
use crate::state::app::AppState;
use crate::ui::parts::{brand_mark, muted};
use crate::words::tr;

/// How wide the welcome line runs before it wraps, centred.
const WELCOME_TEXT_WIDTH: f32 = 420.;

impl MainWindow {
    /// Returns the pane shown while nothing is open: the welcome, or, with no
    /// daemon to answer, what is wrong and the way back instead of buttons
    /// that can't start anything. `cx` reads the app and wires the buttons.
    pub(super) fn welcome(&self, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        if matches!(
            app.connection(),
            Connection::Unreachable { .. } | Connection::Unanswered { .. }
        ) {
            return offline(cx);
        }
        let connected = *app.connection() == Connection::Ready;
        let blocked = !connected || app.start_blocked();
        let held_back = app.new_work_held_back();
        pane(
            welcome_question(app.new_task_harness().chosen()),
            "main-window-welcome-hint",
            cx,
        )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("welcome-new-chat")
                            .primary_action(!blocked, cx)
                            .icon(IconName::Plus)
                            .label(tr("main-window-welcome-new-chat"))
                            .loading(app.is_creating())
                            .when(held_back, |button| button.tip(HELD_BACK))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::new_chat);
                            })),
                    )
                    .child(
                        Button::new("welcome-new-cowork-task")
                            .outline()
                            .icon(IconName::FolderOpen)
                            .label(tr("main-window-welcome-new-cowork"))
                            .disabled(blocked)
                            .when(held_back, |button| button.tip(HELD_BACK))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::new_cowork_task);
                            })),
                    ),
            )
            .into_any_element()
    }
}

/// Returns the centred column both panes start from: the brand mark, `title`,
/// and the muted line the catalogue holds under `detail`. `cx` colours it.
fn pane(title: impl IntoElement, detail: &'static str, cx: &Context<'_, MainWindow>) -> Div {
    v_flex()
        .size_full()
        .justify_center()
        .items_center()
        .gap_6()
        .p_8()
        .child(brand_mark(px(44.)))
        .child(
            v_flex()
                .items_center()
                .gap_1()
                .child(div().text_title().child(title))
                .child(
                    div()
                        .max_w(px(WELCOME_TEXT_WIDTH))
                        .text_center()
                        .child(muted(tr(detail), cx)),
                ),
        )
}

/// Returns the pane while nothing answers for the daemon: what is wrong, that
/// nothing is lost, and Try again, which `cx` wires.
fn offline(cx: &Context<'_, MainWindow>) -> AnyElement {
    pane(
        tr("main-window-offline-title"),
        "main-window-offline-detail",
        cx,
    )
        .child(
            // This pane gives way to the connecting one as the click lands,
            // so its arrows have nothing to wait for here.
            Refresh::new("welcome-reconnect", false)
                .map(|button| button.primary().label(tr("main-window-offline-try-again")))
                .on_click(cx.listener(|this, _, _, cx| this.app.update(cx, AppState::connect))),
        )
        .into_any_element()
}
