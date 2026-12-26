//! The masked field over a script waiting at a password prompt (Ensemblr
//! 0.2 ADR 0078; plan §5.5): the prompt repeated beside it, Enter or Send
//! answers, an empty field sends nothing. It never takes the keyboard by
//! itself, so a chat draft can't land in `sudo`. It is keyed by the
//! terminal and the prompt, cleared on each send, and dropped with its
//! value when the prompt goes. Only a live prompt is answered: when the
//! daemon says the prompt had closed, the field says nothing was sent.

use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::terminal::{Secret, TerminalId};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::pane::failed;
use super::{DockView, EDGE};
use crate::strings::terminals as words;
use crate::ui::status_mark::status_mark;
use crate::ui::terminal::palette::{ColourSet, hsla, palette};

/// The card's widest.
const WIDTH: f32 = 560.;

/// The field: which prompt it answers, its text, whether the last answer
/// came too late.
pub(super) struct Field {
    terminal: TerminalId,
    prompt: String,
    input: Entity<InputState>,
    /// Why the last answer didn't reach the script, if it didn't.
    failed: Option<ensemblr_lang::Msg>,
    _enter: Subscription,
}

impl Field {
    /// Its text field, for tests.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(super) const fn input(&self) -> &Entity<InputState> {
        &self.input
    }
}

/// Keeps `view`'s field on the prompt the shown script waits at: a new
/// prompt, or another terminal's, gets a fresh field; none drops it.
pub(super) fn follow(
    view: &mut DockView,
    waiting: Option<(TerminalId, String)>,
    window: &mut Window,
    cx: &mut Context<'_, DockView>,
) {
    let Some((terminal, prompt)) = waiting else {
        view.prompt = None;
        return;
    };
    let kept = view
        .prompt
        .as_ref()
        .is_some_and(|field| field.terminal == terminal && field.prompt == prompt);
    if kept {
        return;
    }
    let input = cx.new(|cx| {
        InputState::new(window, cx)
            .masked(true)
            .placeholder_following(window, cx, || words::PASSWORD)
    });
    let enter = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
        if matches!(event, InputEvent::PressEnter { .. }) {
            this.send(window, cx);
        }
    });
    view.prompt = Some(Field {
        terminal,
        prompt,
        input,
        failed: None,
        _enter: enter,
    });
}

impl DockView {
    /// Answers the prompt with the field's text, unless it is empty, and
    /// clears the field.
    fn send(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(field) = &self.prompt else {
            return;
        };
        let value = field.input.read(cx).value().to_string();
        if value.is_empty() {
            return;
        }
        field
            .input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let (terminal, prompt) = (field.terminal, field.prompt.clone());
        let Some(model) = self
            .state
            .read(cx)
            .shown()
            .filter(|model| model.read(cx).terminal() == terminal)
        else {
            return;
        };
        let answered = model.read(cx).answer(Secret::new(value));
        cx.spawn(async move |this, cx| {
            let failed = match answered.await {
                Some(true) => None,
                Some(false) => Some(words::PROMPT_CLOSED),
                None => Some(crate::strings::settings_rows::PROMPT_UNSENT),
            };
            let _gone = this.update(cx, |this, cx| {
                if let Some(field) = this
                    .prompt
                    .as_mut()
                    .filter(|field| field.terminal == terminal && field.prompt == prompt)
                {
                    field.failed = failed;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

/// Returns `field` drawn through `cx` over the top of the terminal, on a strip
/// of the terminal's own ground so no row peeks above it. Esc clears what was
/// typed and lets go of the keyboard: nothing is sent.
pub(super) fn field(field: &Field, cx: &Context<'_, DockView>) -> impl IntoElement {
    let theme = cx.theme();
    let needs = Mark::NeedsYou {
        why: NeedsYou::Password,
    };
    let send = Button::new("prompt-send")
        .primary()
        .dense()
        .label(words::SEND)
        .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)));
    let ground = hsla(palette(theme.is_dark(), ColourSet::default()).bg, 1.);
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .px(px(EDGE))
        .py(px(8.))
        .bg(ground)
        .child(
            v_flex()
                .max_w(px(WIDTH))
                .gap_1()
                .p_2()
                .rounded_xl()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .shadow_sm()
                .child(
                    h_flex()
                        .gap_2()
                        .child(status_mark(needs, cx))
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .font_family(theme.mono_font_family.clone())
                                .text_small()
                                .child(field.prompt.clone()),
                        )
                        .child({
                            let input = field.input.clone();
                            div()
                                .w(px(200.))
                                .flex_none()
                                .capture_action(move |_: &Escape, window, cx| {
                                    input.update(cx, |input, cx| input.set_value("", window, cx));
                                    window.blur(cx);
                                    cx.stop_propagation();
                                })
                                .child(Input::new(&field.input).dense())
                        })
                        .child(send),
                )
                .when_some(field.failed, |card, why| {
                    card.child(
                        div()
                            .pl(px(20.))
                            .text_small()
                            .text_color(failed(cx))
                            .child(why),
                    )
                }),
        )
}

#[cfg(test)]
mod tests {
    use ensemblr_core::terminal::TerminalKind;
    use gpui::{AppContext as _, TestAppContext};

    use super::DockView;
    use crate::model::dock::DockTab;
    use crate::model::dock::testing::{facts, terminal, terminal_id};
    use crate::model::terminal::fixtures;
    use crate::model::workspaces::testing::workspace_id;
    use crate::state::layout::Layout;
    use crate::ui::snapshots::fixtures::crowded;

    #[gpui::test]
    fn a_password_with_no_link_to_the_daemon_says_it_was_not_sent(cx: &mut TestAppContext) {
        cx.update(ensemblr_ui::theme::init);
        let app = cx.new(|_| crowded());
        let layout = cx.new(|_| Layout::in_memory());
        layout.update(cx, |layout, cx| {
            layout.update(
                |saved| {
                    saved.set_dock_open(workspace_id(1), true);
                    saved.dock_tabs.insert(workspace_id(1), DockTab::Setup);
                },
                cx,
            );
        });
        let (dock, window) =
            cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
        let mut setup = terminal(1, TerminalKind::Setup);
        setup.prompt = Some("[sudo] password for you:".to_owned());
        let state = window.update(|_, cx| dock.read(cx).state().clone());
        state.update(window, |state, cx| {
            state.show_offline(
                facts(workspace_id(1), vec![setup]),
                vec![(terminal_id(1), fixtures::password())],
                cx,
            );
        });
        window.run_until_parked();

        window.update(|window, cx| {
            let input = dock
                .read(cx)
                .prompt
                .as_ref()
                .map(|field| field.input().clone())
                .expect("a script at a prompt shows the field");
            input.update(cx, |input, cx| input.set_value("hunter2", window, cx));
            dock.update(cx, |dock, cx| dock.send(window, cx));
        });
        window.run_until_parked();

        let failed = window.update(|_, cx| dock.read(cx).prompt.as_ref().and_then(|f| f.failed));
        assert_eq!(failed, Some(crate::strings::settings_rows::PROMPT_UNSENT));
    }
}
