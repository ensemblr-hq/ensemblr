//! What the content pane shows while nothing is open: the brand, a line, and
//! the buttons that start a Chat or a Cowork task.

use gpui::prelude::FluentBuilder as _;
use gpui::{Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};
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
    pub(super) fn welcome(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let connected = *app.connection() == Connection::Ready;
        let blocked = !connected || app.start_blocked();
        let held_back = app.new_work_held_back();
        v_flex()
            .size_full()
            .justify_center()
            .items_center()
            .gap_5()
            .p_8()
            .child(brand_mark(px(44.)))
            .child(
                v_flex()
                    .items_center()
                    .gap_1p5()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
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
                            .primary()
                            .icon(IconName::Plus)
                            .label("New Chat")
                            .disabled(blocked)
                            .loading(app.is_creating())
                            .when(held_back, |button| button.tooltip(HELD_BACK))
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
                            .when(held_back, |button| button.tooltip(HELD_BACK))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::new_cowork_task);
                            })),
                    ),
            )
    }
}
