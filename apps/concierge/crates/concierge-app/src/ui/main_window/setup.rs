//! The Setup screen, in place of the sidebar and the open Task while Claude
//! Code isn't installed or isn't signed in: the brand, what Concierge
//! needs, a row for each check, and the one action that fixes the first
//! that fails. It moves on by itself once both pass (ADR 0050).

use concierge_client::SignInMethod;
use concierge_client::claude::sign_in_command;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::InteractiveElement as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, IntoElement, ParentElement as _, Styled as _, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::clipboard::Clipboard;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::MainWindow;
use crate::model::setup::{Action, Mark, Row, SETUP_GUIDE, Setup};
use crate::state::app::AppState;
use crate::ui::parts::{brand_mark, muted};

/// How wide the screen's column is.
const COLUMN_WIDTH: f32 = 460.;

/// The size of the brand mark over the title.
const MARK_SIZE: f32 = 44.;

/// The size of a row's mark.
const ROW_MARK_SIZE: f32 = 18.;

/// What the Setup screen says first when the last sign-in failed.
const SIGN_IN_FAILED: &str = "Sign-in didn't finish. Try again.";

impl MainWindow {
    pub(super) fn setup_screen(&self, setup: Setup, cx: &Context<'_, Self>) -> impl IntoElement {
        let [installed, signed_in] = setup.rows;
        v_flex()
            .size_full()
            .justify_center()
            .items_center()
            .p_8()
            .child(
                v_flex()
                    .w(px(COLUMN_WIDTH))
                    .gap_6()
                    .child(
                        v_flex()
                            .items_center()
                            .gap_4()
                            .child(brand_mark(px(MARK_SIZE)))
                            .child(
                                v_flex()
                                    .items_center()
                                    .gap_1()
                                    .child(div().text_title().child("Set up Claude Code"))
                                    .child(div().text_center().child(muted(
                                        "Concierge needs Claude Code installed on this computer \
                                         and signed in. Codex and Pi are optional: Concierge \
                                         uses them once it finds them.",
                                        cx,
                                    ))),
                            ),
                    )
                    .child(
                        v_flex()
                            .rounded_lg()
                            .border_1()
                            .border_color(cx.theme().border)
                            .child(status_row(&installed, cx))
                            .child(
                                div()
                                    .border_t_1()
                                    .border_color(cx.theme().border)
                                    .child(status_row(&signed_in, cx)),
                            ),
                    )
                    .child(self.action(setup.action, cx)),
            )
    }

    /// What fixes the first row that fails.
    fn action(&self, action: Action, cx: &Context<'_, Self>) -> AnyElement {
        match action {
            Action::Install => self.install(cx),
            Action::Restarting => v_flex()
                .items_center()
                .gap_3()
                .child(ensemblr_ui::status_mark::spinner(
                    16.,
                    cx.theme().muted_foreground,
                ))
                .child(div().text_center().child(muted(
                    "Found Claude Code. Concierge is restarting its background service to use it…",
                    cx,
                )))
                .into_any_element(),
            Action::SignIn { failed } => self.sign_in(failed, cx),
            Action::Waiting { method } => Self::waiting(method, cx),
        }
    }

    /// Linux runs no installer: there are too many ways to install it.
    fn install(&self, cx: &Context<'_, Self>) -> AnyElement {
        let checking = self.app.read(cx).is_checking_claude();
        v_flex()
            .items_center()
            .gap_4()
            .child(div().text_body().text_center().child(muted(
                "There are several ways to install it. Follow the guide, and Concierge carries \
                 on by itself once Claude Code is installed.",
                cx,
            )))
            .child(
                h_flex()
                    .justify_center()
                    .gap_2()
                    .child(
                        Button::new("setup-guide")
                            .primary()
                            .icon(IconName::ExternalLink)
                            .label("Open the setup guide")
                            .tip(SETUP_GUIDE)
                            .on_click(|_, _, cx| cx.open_url(SETUP_GUIDE)),
                    )
                    .child(
                        Button::new("setup-check-again")
                            .outline()
                            .label("Check again")
                            .loading(checking)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::check_claude);
                            })),
                    ),
            )
            .into_any_element()
    }

    /// Sign in with a subscription, or with the Console, under why the last
    /// sign-in failed.
    fn sign_in(&self, failed: Option<String>, cx: &Context<'_, Self>) -> AnyElement {
        let signing_in = self.app.read(cx).is_signing_in();
        v_flex()
            .items_center()
            .gap_4()
            .children(failed.map(|failed| {
                h_flex()
                    .items_start()
                    .gap_2()
                    .text_body()
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleAlert).small().mt_0p5())
                    // What to do first; what the sign-in said, raw, under it.
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(SIGN_IN_FAILED)
                            .child(
                                div()
                                    .text_small()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(failed),
                            ),
                    )
            }))
            .child(
                h_flex()
                    .justify_center()
                    .gap_2()
                    .child(
                        Button::new("setup-sign-in")
                            .primary()
                            .label("Sign in")
                            .loading(signing_in)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, |app, cx| {
                                    app.sign_in_claude(SignInMethod::Subscription, cx);
                                });
                            })),
                    )
                    .child(
                        Button::new("setup-sign-in-console")
                            .outline()
                            .label("Sign in with an Anthropic Console account")
                            .disabled(signing_in)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, |app, cx| {
                                    app.sign_in_claude(SignInMethod::Console, cx);
                                });
                            })),
                    ),
            )
            .into_any_element()
    }

    /// The browser is open: Cancel, and the command for a terminal in case
    /// it didn't open.
    fn waiting(method: SignInMethod, cx: &Context<'_, Self>) -> AnyElement {
        let command = sign_in_command(method);
        let muted_color = cx.theme().muted_foreground;
        v_flex()
            .items_center()
            .gap_4()
            .child(div().text_center().child(muted(
                "Finish signing in in your browser. Concierge carries on once Claude Code is \
                 signed in.",
                cx,
            )))
            .child(
                Button::new("setup-cancel-sign-in")
                    .outline()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.app.update(cx, AppState::cancel_sign_in);
                    })),
            )
            .child(
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_small()
                            .text_color(muted_color)
                            .child("Browser didn't open? Run this in a terminal instead:"),
                    )
                    .child(command_chip(command, cx)),
            )
            .into_any_element()
    }
}

/// A command set apart in the code font on a quiet chip, with a button
/// that copies it. Inside a sentence the code font's wide spaces and its
/// baseline read as a mistake.
fn command_chip(command: &'static str, cx: &App) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap_2()
        .pl_2()
        .pr_1()
        .py_1()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .child(
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(cx.theme().secondary_foreground)
                .child(command),
        )
        .child(
            div()
                .id("setup-copy-command-tip")
                .child(Clipboard::new("setup-copy-command").value(command))
                .tip("Copy the command"),
        )
}

/// One check: its mark, what it checks and what it found.
fn status_row(row: &Row, cx: &App) -> impl IntoElement {
    let waiting = row.mark == Mark::Waiting;
    let detail_color = match row.mark {
        Mark::Attention => cx.theme().warning,
        Mark::Done | Mark::Problem | Mark::Waiting => cx.theme().muted_foreground,
    };
    h_flex()
        .items_start()
        .gap_3()
        .px_4()
        .py_3()
        .child(div().pt_0p5().child(mark(row.mark, cx)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .when(waiting, |label| {
                            label.text_color(cx.theme().muted_foreground)
                        })
                        .child(row.label),
                )
                .child(
                    div()
                        .text_body()
                        .text_color(detail_color)
                        .child(row.detail.clone()),
                ),
        )
}

/// A row's mark: a check, a cross, or a hollow ring while it waits.
fn mark(mark: Mark, cx: &App) -> AnyElement {
    let icon = |name: IconName, color: Hsla| {
        Icon::new(name)
            .size(px(ROW_MARK_SIZE))
            .text_color(color)
            .into_any_element()
    };
    match mark {
        Mark::Done => icon(IconName::CircleCheck, cx.theme().success),
        Mark::Attention => icon(IconName::CircleCheck, cx.theme().warning),
        Mark::Problem => icon(IconName::CircleX, cx.theme().danger),
        Mark::Waiting => div()
            .size(px(ROW_MARK_SIZE))
            .p(px(1.5))
            .child(
                div()
                    .size_full()
                    .rounded_full()
                    .border_2()
                    .border_color(cx.theme().muted_foreground.opacity(0.5)),
            )
            .into_any_element(),
    }
}
