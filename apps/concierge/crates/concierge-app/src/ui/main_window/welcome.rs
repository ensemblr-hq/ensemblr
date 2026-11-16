//! What the content pane shows while nothing is open: the brand, a line, and
//! the buttons that start a Chat or a Cowork task.

use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, IconName, h_flex, v_flex};

use super::MainWindow;
use crate::model::grants::HELD_BACK;
use crate::model::harness::welcome_question;
use crate::model::status::Connection;
use crate::state::app::AppState;
use crate::ui::parts::{brand_mark, muted};

/// How wide the welcome line runs before it wraps, centred.
const WELCOME_TEXT_WIDTH: f32 = 420.;

impl MainWindow {
    pub(super) fn welcome(&self, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        // With no daemon to answer, the pane says so and offers the way
        // back, instead of buttons that can't start anything.
        if matches!(
            app.connection(),
            Connection::Unreachable { .. } | Connection::Unanswered { .. }
        ) {
            return offline(cx);
        }
        let connected = *app.connection() == Connection::Ready;
        let blocked = !connected || app.start_blocked();
        let held_back = app.new_work_held_back();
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
                    .child(
                        div()
                            .text_title()
                            .child(welcome_question(app.new_task_harness().chosen())),
                    )
                    .child(
                        div()
                            .max_w(px(WELCOME_TEXT_WIDTH))
                            .text_center()
                            .child(muted(
                                "Start a Chat, work in one of your Folders, or pick up a Task \
                         from the sidebar.",
                                cx,
                            )),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("welcome-new-chat")
                            .primary_action(!blocked, cx)
                            .icon(IconName::Plus)
                            .label("New Chat")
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
                            .label("New Cowork task")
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

/// The pane while nothing answers for the daemon: what is wrong, that
/// nothing is lost, and Try again.
fn offline(cx: &Context<'_, MainWindow>) -> AnyElement {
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
                .child(
                    div()
                        .text_title()
                        .child("Concierge can't connect to its background service"),
                )
                .child(
                    div()
                        .max_w(px(WELCOME_TEXT_WIDTH))
                        .text_center()
                        .child(muted(
                            "Your Chats, Tasks and Automations come back as soon as it answers. \
                     Concierge keeps trying.",
                            cx,
                        )),
                ),
        )
        .child(
            // This pane gives way to the connecting one as the click lands,
            // so its arrows have nothing to wait for here.
            Refresh::new("welcome-reconnect", false)
                .map(|button| button.primary().label("Try again"))
                .on_click(cx.listener(|this, _, _, cx| this.app.update(cx, AppState::connect))),
        )
        .into_any_element()
}
