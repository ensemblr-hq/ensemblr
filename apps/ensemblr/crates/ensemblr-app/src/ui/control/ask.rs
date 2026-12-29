//! The question a Concierge Task's `create_workspace` puts to the user: a
//! dialog over the Main window, whichever screen is in front, for the
//! confirmations that name no Workspace (ADR 0304). It opens once no other
//! dialog is up, one at a time and oldest first, and closes by itself when
//! the daemon withdraws the question.

use ensemblr_client::PendingConfirmation;
use ensemblr_ui::dialog::{self, Dialog};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::control::global;
use crate::state::control::Confirmations;
use crate::strings::control::{self as words, Asker};

/// The room the facts' labels take, so that their values line up.
const LABEL_WIDTH: f32 = 144.;

/// What keeps the Main window's question in step with what waits.
struct Host {
    confirmations: Entity<Confirmations>,
    /// The question opened last, while it may still be up.
    open: Option<Entity<Question>>,
    /// A look is already booked for when the other dialogs close.
    waiting: bool,
}

/// Asks in `window` what waits with no Workspace, from now on and for what
/// waits already. Returns the subscription that keeps it going.
pub(crate) fn follow(window: &mut Window, cx: &mut App) -> Subscription {
    let confirmations = Confirmations::of(cx);
    let host = cx.new(|_| Host {
        confirmations: confirmations.clone(),
        open: None,
        waiting: false,
    });
    let first = host.clone();
    window.defer(cx, move |window, cx| {
        first.update(cx, |host, cx| host.look(window, cx));
    });
    window.observe(&confirmations, cx, move |_, window, cx| {
        host.update(cx, |host, cx| host.look(window, cx));
    })
}

impl Host {
    /// Closes the question that no longer waits and opens the next one in
    /// `window`, through `cx`. None opens while an answer is on its way: its
    /// own Deny couldn't be sent.
    fn look(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let pending = self.confirmations.read(cx).pending();
        if let Some(open) = self.open.as_ref() {
            let (id, left) = (open.read(cx).asked.id, open.read(cx).left);
            let waits = pending.iter().any(|held| held.id == id);
            if waits && !left {
                return;
            }
            let view = open.entity_id();
            self.open = None;
            dialog::finish(view, window, cx);
        }
        let held = self.confirmations.read(cx);
        let Some(next) = global(held.pending()).cloned() else {
            return;
        };
        if held.answering() {
            return;
        }
        if gpui_component::WindowExt::has_active_dialog(window, cx) {
            self.wait(window, cx);
            return;
        }
        let confirmations = self.confirmations.clone();
        let view = cx.new(|cx| Question::new(confirmations, next, cx));
        self.open = Some(view.clone());
        dialog::ask(&view, window, cx);
    }

    /// Looks again, in `window` with `cx`, once the other dialogs close.
    fn wait(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.waiting {
            return;
        }
        self.waiting = true;
        let host = cx.entity();
        dialog::when_clear(window, cx, move |window, cx| {
            host.update(cx, |host, cx| {
                host.waiting = false;
                host.look(window, cx);
            });
        });
    }
}

/// The question's dialog: what a Task wants to create.
struct Question {
    confirmations: Entity<Confirmations>,
    asked: PendingConfirmation,
    /// The user left the dialog, which denies.
    left: bool,
    _follows: Subscription,
}

impl Question {
    /// The question of `asked`, answered through `confirmations`; `cx` draws
    /// it again as the answer moves.
    fn new(
        confirmations: Entity<Confirmations>,
        asked: PendingConfirmation,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let follows = cx.observe(&confirmations, |_, _, cx| cx.notify());
        Self {
            confirmations,
            asked,
            left: false,
            _follows: follows,
        }
    }
}

impl Dialog for Question {
    fn title(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::title(Asker::UnknownTab, &self.asked.kind).into())
    }

    fn button(&self, _: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::APPROVE.into())
    }

    fn decline(&self, _: &Context<'_, Self>) -> SharedString {
        words::DECLINE.into()
    }

    /// Off while another card's answer is on its way; on for its own, so
    /// that Allow keeps its spinner.
    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        let held = self.confirmations.read(cx);
        !held.answering() || held.sending(self.asked.id)
    }

    /// Allows, and keeps the dialog up with its spinner until the daemon has
    /// the answer; a failed one leaves it open, saying so.
    fn submit(
        &mut self,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let id = self.asked.id;
        let settled = self.confirmations.update(cx, |confirmations, cx| {
            confirmations.answer(id, true, cx);
            confirmations.settled()
        });
        cx.background_spawn(async move { Ok(settled.await.unwrap_or(false)) })
    }

    /// Cancel and Escape deny.
    fn dismissed(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.left = true;
        let id = self.asked.id;
        self.confirmations.update(cx, |confirmations, cx| {
            confirmations.answer(id, false, cx);
        });
    }
}

impl Render for Question {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let failed = self.confirmations.read(cx).failed(self.asked.id);
        v_flex()
            .pt_2()
            .gap_3()
            .children(words::creation(&self.asked.kind).map(|facts| facts_block(facts, cx)))
            .children(failed.then(|| {
                div()
                    .debug_selector(|| "confirmation-failed".to_owned())
                    .child(ensemblr_ui::settings_parts::alert(
                        gpui_component::IconName::CircleX,
                        ensemblr_ui::theme::hues(cx).failed,
                        words::NOT_SENT,
                        cx,
                    ))
            }))
    }
}

/// The three `facts` as labels and values in two columns, a long value cut
/// at two lines with all of it in the tooltip; `cx` is the theme.
fn facts_block(facts: [(&'static str, String); 3], cx: &App) -> impl IntoElement {
    let ids = ["task", "project", "workspace"];
    let muted = cx.theme().muted_foreground;
    v_flex()
        .debug_selector(|| "confirmation-facts".to_owned())
        .gap_2()
        .px_3()
        .py_2()
        .rounded_lg()
        .bg(cx.theme().muted)
        .text_body()
        .children(ids.into_iter().zip(facts).map(|(id, (label, value))| {
            let value = SharedString::from(value);
            h_flex()
                .items_start()
                .gap_3()
                .child(
                    div()
                        .flex_none()
                        .w(px(LABEL_WIDTH))
                        .text_color(muted)
                        .child(label),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("confirmation-{id}")))
                        .flex_1()
                        .min_w_0()
                        .line_clamp(2)
                        .text_ellipsis()
                        .debug_selector(move || format!("confirmation-{id}"))
                        .aria_label(value.clone())
                        .tip(value.clone())
                        .child(value),
                )
        }))
}
