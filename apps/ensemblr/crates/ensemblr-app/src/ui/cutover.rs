//! The first-launch and manual review of an Ensemblr 0.2 installation.

mod ledger;
#[cfg(test)]
pub(crate) mod tests;

use ensemblr_core::product::Product;
use ensemblr_ui::chrome;
use ensemblr_ui::commands::command_chip;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, v_flex};

use crate::model::cutover::{CutoverModel, CutoverStage, HeldBack};
use crate::state::{app::AppState, cutover};
use crate::strings::cutover as words;

const COLUMN: f32 = 920.;

/// The review owns keyboard focus and one vertical scroll region.
pub(crate) struct CutoverView {
    app: Entity<AppState>,
    scroll: ScrollHandle,
    focus: gpui::FocusHandle,
    position: Option<(u64, CutoverStage, bool)>,
    _subscription: Subscription,
}

impl CutoverView {
    /// Builds a review of `app` in `window`, taking focus and observing its state.
    pub(crate) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        let focus = cx.focus_handle();
        if !dialog_open(window, cx) {
            window.focus(&focus, cx);
        }
        Self {
            app,
            scroll: ScrollHandle::new(),
            focus,
            position: None,
            _subscription: subscription,
        }
    }

    /// The focus handle scoped to this review, for Main window shortcuts.
    pub(super) const fn focus(&self) -> &gpui::FocusHandle {
        &self.focus
    }

    /// Acknowledges the pending offer after the frame drawn in `window`.
    fn acknowledge(&self, window: &Window, cx: &App) {
        if let Some(token) = self.app.read(cx).cutover_acknowledgement() {
            let app = self.app.clone();
            let token = token.to_owned();
            window.on_next_frame(move |_, cx| cutover::acknowledge(&app, token, cx));
        }
    }

    /// Returns the scrollable content for the review or its decline confirmation.
    fn body(model: &CutoverModel, cx: &App) -> AnyElement {
        if model.confirming_decline() {
            return v_flex()
                .gap_3()
                .child(div().text_heading().child(words::DECLINE_TITLE))
                .child(div().child(words::DECLINE_DETAIL))
                .children(model.decline_failure().map(|line| error_line(line, cx)))
                .into_any_element();
        }
        let (title, detail) = presentation(model);
        v_flex()
            .gap_3()
            .w_full()
            .child(div().text_heading().child(title))
            .children(detail.map(|detail| div().child(detail)))
            .children(model.failure().map(|line| error_line(line, cx)))
            .when(model.interrupted(), |body| {
                body.child(if model.stage() == CutoverStage::ChooseRoot {
                    words::ROOT_INTERRUPTED
                } else {
                    words::REVIEW_AGAIN
                })
            })
            .when(
                model.stage() == CutoverStage::ChooseRoot
                    || (model.stage() == CutoverStage::Failed && !model.has_confirmed_root()),
                |body| body.children(Self::proposed_root(model, cx)),
            )
            .when(
                !model.interrupted()
                    && matches!(
                        model.stage(),
                        CutoverStage::ChooseRoot | CutoverStage::Ready
                    ),
                |body| body.child(words::BEFORE_APPLY),
            )
            .when(model.stage() == CutoverStage::Ready, |body| {
                body.child(words::ROOT_AFTER_APPLY)
            })
            .when_some(
                model.plan().and_then(|_| model.root()),
                |body, (root, _)| {
                    body.child(
                        div()
                            .text_small()
                            .child(crate::strings::settings_rows::ROOT),
                    )
                    .child(command_chip(
                        "cutover-reviewed-root",
                        root.display().to_string(),
                        cx,
                    ))
                },
            )
            .children(model.plan().map(|plan| ledger::plan(model, plan, cx)))
            .into_any_element()
    }

    /// The folder to confirm or recover, with the source when it is known.
    fn proposed_root(model: &CutoverModel, cx: &App) -> Option<gpui::Div> {
        let (root, fixed) = model.root()?;
        let confirming = model.stage() == CutoverStage::ChooseRoot;
        Some(
            v_flex()
                .gap_2()
                .when(confirming && !fixed, |body| body.child(words::ROOT_DETAIL))
                .child(
                    div()
                        .debug_selector(|| "cutover-root-path".to_owned())
                        .child(command_chip(
                            "cutover-root-path",
                            root.display().to_string(),
                            cx,
                        )),
                )
                .when(confirming && fixed, |body| {
                    body.child(words::ENVIRONMENT_ROOT)
                }),
        )
    }

    /// Returns the fixed footer, wrapping the actions together at narrow widths.
    fn footer(&self, model: &CutoverModel, cx: &App) -> AnyElement {
        let (product, connected) = self.app.read(cx).cutover_controls();
        let held = model.held_back(product, connected);
        let token = self
            .app
            .read(cx)
            .cutover_acknowledgement()
            .map(str::to_owned);
        let app = self.app.clone();
        let not_now = Button::new("cutover-close")
            .outline()
            .dense()
            .label(if model.ran() {
                words::DONE
            } else {
                words::CLOSE
            })
            .on_click(move |_, _, cx| {
                if let Some(token) = token.clone() {
                    cutover::acknowledge(&app, token, cx);
                }
                cutover::close(&app, cx);
            })
            .disabled(model.stage() == CutoverStage::Applying);
        v_flex()
            .gap_2()
            .children(held.map(|why| {
                div().text_small().child(match why {
                    HeldBack::NotRelease => words::ONLY_RELEASE,
                    HeldBack::NotConnected => words::NOT_CONNECTED,
                })
            }))
            .child(if model.confirming_decline() {
                self.decline_actions(model, connected)
            } else {
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .flex_wrap()
                    .gap_2()
                    .child(self.extras(model))
                    .child(
                        h_flex()
                            .debug_selector(|| "cutover-actions".to_owned())
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .debug_selector(|| "cutover-close".to_owned())
                                    .child(not_now),
                            )
                            .children(self.primary(model, product, connected)),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }

    /// Returns optional copy and decline actions for the current review state.
    fn extras(&self, model: &CutoverModel) -> gpui::Div {
        let busy = matches!(
            model.stage(),
            CutoverStage::Idle | CutoverStage::Scanning | CutoverStage::Applying
        );
        let report_app = self.app.clone();
        h_flex()
            .flex_wrap()
            .gap_2()
            .when(model.plan().is_some(), |actions| {
                actions.child(
                    Button::new("cutover-copy")
                        .outline()
                        .dense()
                        .label(words::COPY_REPORT)
                        .on_click(move |_, window, cx| {
                            if let Some(report) = report_app.read(cx).cutover().report() {
                                crate::state::toast::copy(window.window_handle(), report, cx);
                            }
                        }),
                )
            })
            .when(!model.ran() && !busy, |actions| {
                let app = self.app.clone();
                actions.child(
                    div().debug_selector(|| "cutover-decline".to_owned()).child(
                        Button::new("cutover-decline")
                            .ghost()
                            .dense()
                            .label(words::DECLINE)
                            .on_click(move |_, _, cx| cutover::confirm_decline(&app, true, cx)),
                    ),
                )
            })
    }

    /// Returns the action appropriate to the currently displayed stage.
    fn primary(&self, model: &CutoverModel, product: Product, connected: bool) -> Vec<AnyElement> {
        match model.stage() {
            CutoverStage::ChooseRoot => self.root_actions(model, connected),
            CutoverStage::Ready | CutoverStage::Applying => {
                self.apply_actions(model, product, connected)
            }
            CutoverStage::BlockedRunning | CutoverStage::Failed => {
                self.retry_actions(model, connected)
            }
            _ => Vec::new(),
        }
    }

    /// Returns a retry for the confirmed folder, plus a separate picker where permitted.
    fn retry_actions(&self, model: &CutoverModel, connected: bool) -> Vec<AnyElement> {
        let retry = if model.has_confirmed_root() {
            cutover::review
        } else {
            cutover::load_root
        };
        self.choose_folder(model)
            .into_iter()
            .chain([div()
                .debug_selector(|| "cutover-check-again".to_owned())
                .child(
                    self.action("cutover-check-again", words::TRY_AGAIN, retry)
                        .primary()
                        .disabled(!connected),
                )
                .into_any_element()])
            .collect()
    }

    /// Returns the folder picker while `model` has an editable root.
    fn choose_folder(&self, model: &CutoverModel) -> Option<AnyElement> {
        model.root().is_some_and(|(_, fixed)| !fixed).then(|| {
            div()
                .debug_selector(|| "cutover-change-root".to_owned())
                .child(self.action("cutover-change-root", words::CHANGE_ROOT, cutover::pick))
                .into_any_element()
        })
    }

    /// Returns the confirm control and the picker if the folder can be changed.
    fn root_actions(&self, model: &CutoverModel, connected: bool) -> Vec<AnyElement> {
        let confirm = self
            .action("cutover-confirm-root", words::CONFIRM_ROOT, cutover::review)
            .primary()
            .disabled(!connected);
        self.choose_folder(model)
            .into_iter()
            .chain([div()
                .debug_selector(|| "cutover-confirm-root".to_owned())
                .child(confirm)
                .into_any_element()])
            .collect()
    }

    /// Returns the actions for a reviewed plan, locked while Apply is pending.
    fn apply_actions(
        &self,
        model: &CutoverModel,
        product: Product,
        connected: bool,
    ) -> Vec<AnyElement> {
        let applying = model.stage() == CutoverStage::Applying;
        let apply = self
            .action("cutover-run", words::RUN, cutover::apply)
            .primary()
            .loading(applying)
            .disabled(!model.can_apply(product, connected));
        let mut actions = Vec::new();
        if !applying && model.root().is_some_and(|(_, fixed)| !fixed) {
            actions.push(
                self.action("cutover-review-root", words::REVIEW_ROOT, cutover::pick)
                    .into_any_element(),
            );
        }
        actions.push(
            div()
                .debug_selector(|| "cutover-run".to_owned())
                .child(apply)
                .into_any_element(),
        );
        actions
    }

    /// Returns the cancel and permanent decline controls.
    fn decline_actions(&self, model: &CutoverModel, connected: bool) -> AnyElement {
        h_flex()
            .debug_selector(|| "cutover-actions".to_owned())
            .justify_end()
            .flex_wrap()
            .gap_2()
            .child(
                self.action("cutover-keep-offers", words::CANCEL, cutover::close)
                    .disabled(model.declining()),
            )
            .child(
                div()
                    .debug_selector(|| "cutover-confirm-decline".to_owned())
                    .child(
                        self.action(
                            "cutover-confirm-decline",
                            words::DECLINE_CONFIRM,
                            cutover::decline,
                        )
                        .danger()
                        .loading(model.declining())
                        .disabled(!connected || model.declining()),
                    ),
            )
            .into_any_element()
    }

    /// Creates a button bound to a review action on this app.
    fn action(
        &self,
        id: &'static str,
        label: ensemblr_lang::Msg,
        run: fn(&Entity<AppState>, &mut App),
    ) -> Button {
        let app = self.app.clone();
        Button::new(id)
            .outline()
            .dense()
            .label(label)
            .on_click(move |_, _, cx| run(&app, cx))
    }

    /// Scrolls the review ledger when the focused user presses a navigation key.
    fn scroll_by_key(
        &mut self,
        event: &gpui::KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let page = self.scroll.bounds().size.height * 0.9;
        let offset = self.scroll.offset().y;
        let end = -self.scroll.max_offset().y;
        let next = match event.keystroke.key.as_str() {
            "pageup" => offset + page,
            "pagedown" => offset - page,
            "home" => px(0.),
            "end" => end,
            _ => return,
        };
        self.scroll
            .set_offset(gpui::point(px(0.), next.max(end).min(px(0.))));
        cx.stop_propagation();
        cx.notify();
    }

    /// Wraps the review content of `model`, drawn with `cx`, in the window's
    /// independently scrolling region.
    fn scrolling_body(&self, model: &CutoverModel, cx: &App) -> gpui::Div {
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("cutover-ledger-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        h_flex()
                            .w_full()
                            .justify_center()
                            .items_start()
                            .child(column().py_6().child(Self::body(model, cx))),
                    ),
            )
            .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
    }
}

impl Render for CutoverView {
    /// Draws the review in `window` with one scrolling body and an
    /// always-visible footer.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.acknowledge(window, cx);
        let model = self.app.read(cx).cutover();
        let position = (model.request(), model.stage(), model.confirming_decline());
        let previous = self.position.replace(position);
        if previous != Some(position) {
            self.scroll.set_offset(gpui::point(px(0.), px(0.)));
        }
        if previous.is_some_and(|old| (old.1, old.2) != (position.1, position.2))
            && (window.focused(cx).is_none() || self.focus.contains_focused(window, cx))
            && !dialog_open(window, cx)
        {
            window.focus(&self.focus, cx);
        }
        let model = self.app.read(cx).cutover();
        let leave = self.app.clone();
        let panel = v_flex()
            .size_full()
            .min_h_0()
            .child(
                h_flex()
                    .justify_center()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        column()
                            .py_3()
                            .child(div().text_title().child(words::TITLE)),
                    ),
            )
            .child(self.scrolling_body(model, cx))
            .child(
                h_flex()
                    .debug_selector(|| "cutover-footer".to_owned())
                    .justify_center()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(column().py_3().child(self.footer(model, cx))),
            );
        h_flex()
            .debug_selector(|| "cutover-root".to_owned())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::scroll_by_key))
            .on_action(move |_: &crate::command::Dismiss, window, cx| {
                if dialog_open(window, cx) {
                    ensemblr_ui::dialog::dismiss(window, cx);
                } else {
                    cutover::close(&leave, cx);
                }
                cx.stop_propagation();
            })
            .flex_1()
            .min_h_0()
            .size_full()
            .child(chrome::panel(true, panel.into_any_element(), cx))
            .into_any_element()
    }
}

/// Whether a component dialog owns the window, including in fixtures without a Root.
pub(super) fn dialog_open(window: &mut Window, cx: &mut App) -> bool {
    window.root::<gpui::base::Root>().flatten().is_some() && window.has_active_dialog(cx)
}

/// The review's shared content width and horizontal insets.
fn column() -> gpui::Div {
    div().w_full().min_w_0().max_w(px(COLUMN)).px_6()
}

/// The title and supporting copy for `model`'s current stage.
fn presentation(model: &CutoverModel) -> (ensemblr_lang::Msg, Option<String>) {
    let (title, detail) = match model.stage() {
        CutoverStage::Idle | CutoverStage::Scanning => (words::SCANNING, None),
        CutoverStage::ChooseRoot => (words::ROOT_TITLE, None),
        CutoverStage::Applying => (words::APPLYING, None),
        CutoverStage::BlockedRunning => (words::BLOCKED, Some(words::BLOCKED_DETAIL)),
        CutoverStage::Failed => (words::FAILED, None),
        CutoverStage::Applied => {
            return (
                words::APPLIED,
                model.applied().map(|(projects, workspaces, sessions)| {
                    words::applied(projects, workspaces, sessions)
                }),
            );
        }
        CutoverStage::Repeated => (words::APPLIED, Some(words::REPEATED)),
        CutoverStage::Ready if model.empty() => (words::EMPTY, Some(words::EMPTY_DETAIL)),
        CutoverStage::Ready => (words::READY, Some(words::READY_DETAIL)),
    };
    (title, detail.map(|text| text.get().to_owned()))
}

/// A failure explanation in the theme's error color.
fn error_line(line: &str, cx: &App) -> gpui::Div {
    div().text_color(cx.theme().danger).child(line.to_owned())
}
