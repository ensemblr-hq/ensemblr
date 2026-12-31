//! The goal editor: a short form in the goal's popover, an objective and,
//! where the Harness takes one, an optional token budget.

use ensemblr_client::{GoalCapability, GoalChange};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::GOAL_WIDTH;
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::activity as words;
use crate::strings::chat::composer::{thousands, ungrouped};
use crate::ui::review::parts::neutral_primary;

/// The objective field's rows: it starts at the first and grows to the
/// second before it scrolls.
const OBJECTIVE_ROWS: (usize, usize) = (2, 4);

/// Why a form can't be saved yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Invalid {
    /// The objective is empty.
    Objective,
    /// The budget isn't a whole number.
    Budget,
}

/// The change the form's fields ask for.
///
/// # Errors
///
/// What is wrong with the fields: an empty objective, or a budget that is
/// not a whole number of tokens (commas, spaces and the language's digit
/// group mark are ignored).
/// `objective` and `budget` are the fields' text.
fn change_of(objective: &str, budget: Option<&str>) -> Result<GoalChange, Invalid> {
    let objective = objective.trim();
    if objective.is_empty() {
        return Err(Invalid::Objective);
    }
    let token_budget = match budget.map(ungrouped) {
        Some(text) if !text.is_empty() => Some(text.parse::<u64>().map_err(|_| Invalid::Budget)?),
        _ => None,
    };
    Ok(GoalChange::Set {
        objective: objective.to_owned(),
        token_budget,
    })
}

/// What a form field says is wrong.
fn message(invalid: Invalid) -> &'static str {
    match invalid {
        Invalid::Objective => words::OBJECTIVE_REQUIRED.get(),
        Invalid::Budget => words::BUDGET_INVALID.get(),
    }
}

/// The editor, one per opening: it starts from the goal as it stands.
pub(super) struct GoalEditor {
    timeline: Entity<SessionTimeline>,
    objective: Entity<TextareaState>,
    /// Only where the Harness takes a budget.
    budget: Option<Entity<InputState>>,
    invalid: Option<Invalid>,
    /// Save was pressed, the request started, and the answer hasn't
    /// settled it.
    submitted: Option<SharedString>,
    seen_pending: bool,
    _subscriptions: Vec<Subscription>,
}

impl GoalEditor {
    /// The editor of `timeline`'s goal, its fields holding the goal now,
    /// the objective focused.
    pub(super) fn new(
        timeline: Entity<SessionTimeline>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let (goal, takes_budget) = {
            let held = timeline.read(cx);
            let activity = held.activity();
            (activity.goal.clone(), activity.capabilities.goal_budget)
        };
        let objective = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder_following(window, cx, || words::EDITOR_OBJECTIVE_PLACEHOLDER)
                .auto_grow(OBJECTIVE_ROWS.0, OBJECTIVE_ROWS.1)
                .submit_on_enter(true)
                .default_value(
                    goal.as_ref()
                        .map_or_else(String::new, |g| g.objective.clone()),
                )
        });
        let budget = takes_budget.then(|| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder_following(window, cx, || words::BUDGET_PLACEHOLDER)
                    .default_value(
                        goal.as_ref()
                            .and_then(|g| g.token_budget)
                            .map_or_else(String::new, thousands),
                    )
            })
        });
        let mut subscriptions = vec![
            cx.subscribe_in(&objective, window, Self::on_objective),
            cx.observe(&timeline, Self::settled),
        ];
        if let Some(budget) = &budget {
            subscriptions.push(cx.subscribe_in(budget, window, Self::on_budget));
        }
        let focus = objective.clone();
        window.defer(cx, move |window, cx| {
            focus.update(cx, |input, cx| input.focus(window, cx));
        });
        Self {
            timeline,
            objective,
            budget,
            invalid: None,
            submitted: None,
            seen_pending: false,
            _subscriptions: subscriptions,
        }
    }

    /// Enter in the objective saves (Shift+Enter breaks the line); typing
    /// redraws the form so Save follows the text.
    fn on_objective(
        &mut self,
        _: &Entity<TextareaState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::PressEnter { shift: false, .. } => self.save(cx),
            InputEvent::Change => {
                self.invalid = None;
                cx.notify();
            }
            InputEvent::Focus | InputEvent::Blur => cx.notify(),
            InputEvent::PressEnter { .. } => {}
        }
    }

    /// Enter in the budget saves; leaving it groups its digits.
    /// `field` sends `event` in `window`; `cx` is the editor's.
    fn on_budget(
        &mut self,
        field: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            InputEvent::PressEnter { .. } => self.save(cx),
            InputEvent::Blur => {
                cx.notify();
                let text = ungrouped(&field.read(cx).value());
                if let Ok(tokens) = text.parse::<u64>() {
                    let regrouped = thousands(tokens);
                    if regrouped != field.read(cx).value().as_ref() {
                        field.update(cx, |input, cx| input.set_value(regrouped, window, cx));
                    }
                }
            }
            InputEvent::Change => {
                self.invalid = None;
                cx.notify();
            }
            InputEvent::Focus => cx.notify(),
        }
    }

    /// Why Save is off now, shared by the button, its tooltip and Enter:
    /// a change on its way, contact lost, a Harness with no goal to set,
    /// or an empty objective.
    fn why_off(&self, cx: &Context<'_, Self>) -> Option<&'static str> {
        let held = self.timeline.read(cx);
        let activity = held.activity();
        if held.activity_ui().goal_pending || self.submitted.is_some() {
            Some(words::GOAL_PENDING.get())
        } else if activity.stale {
            Some(words::STALE_OFF.get())
        } else if activity.capabilities.goal == GoalCapability::None {
            Some(words::NO_GOAL_SUPPORT.get())
        } else if self.objective.read(cx).value().trim().is_empty() {
            Some(words::OBJECTIVE_REQUIRED.get())
        } else {
            None
        }
    }

    /// Sends the goal the fields hold, or says what is wrong: what keeps
    /// Save off, or the field that fails. The form is submitted only once
    /// the request started.
    fn save(&mut self, cx: &mut Context<'_, Self>) {
        if self.why_off(cx).is_some() {
            cx.notify();
            return;
        }
        let objective = self.objective.read(cx).value();
        let budget = self.budget.as_ref().map(|input| input.read(cx).value());
        match change_of(&objective, budget.as_deref()) {
            Ok(change) => {
                self.invalid = None;
                let started = self
                    .timeline
                    .update(cx, |timeline, cx| timeline.change_goal(change, cx));
                if started {
                    self.submitted = Some(objective.trim().to_owned().into());
                    self.seen_pending = false;
                }
            }
            Err(invalid) => self.invalid = Some(invalid),
        }
        cx.notify();
    }

    /// Goes back to the goal, or closes where the Harness showed none (Claude
    /// reports no goal to a local host), once the request that saved it has
    /// settled without a failure; a failure stays under the fields. `timeline` is
    /// the Session's, `cx` the editor's.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "cx.observe hands the observed entity over by value"
    )]
    fn settled(&mut self, timeline: Entity<SessionTimeline>, cx: &mut Context<'_, Self>) {
        let Some(sent) = self.submitted.clone() else {
            cx.notify();
            return;
        };
        let (pending, failed, confirmed) = {
            let held = timeline.read(cx);
            let ui = held.activity_ui();
            (
                ui.goal_pending,
                ui.goal_failure.is_some(),
                held.activity()
                    .goal
                    .as_ref()
                    .is_some_and(|goal| goal.objective == sent.as_ref()),
            )
        };
        self.seen_pending |= pending;
        if !pending && (self.seen_pending || confirmed) {
            self.submitted = None;
            if !failed {
                self.cancel(cx);
            }
        }
        cx.notify();
    }

    /// Back to the goal's view, or closed when there is no goal.
    fn cancel(&self, cx: &mut Context<'_, Self>) {
        self.timeline.update(cx, |timeline, cx| {
            let back = timeline
                .activity()
                .goal
                .is_some()
                .then_some(ActivityPopover::Goal);
            timeline.set_activity_popover(back, cx);
        });
    }
}

/// `field` in a frame whose edge is the ink while it has the keyboard
/// focus (design language §4.2) and the control edge otherwise: the fields
/// draw no ring of their own, which is the accent.
fn framed(field: impl IntoElement, focused: bool, cx: &gpui::App) -> impl IntoElement {
    let edge = if focused {
        cx.theme().foreground
    } else {
        cx.theme().input
    };
    div()
        .w_full()
        .rounded_md()
        .border_1()
        .border_color(edge)
        .overflow_hidden()
        .child(field)
}

impl Render for GoalEditor {
    #[expect(
        clippy::too_many_lines,
        reason = "one editor: its fields and buttons belong together"
    )]
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let objective_focused = self.objective.focus_handle(cx).is_focused(window);
        let budget_focused = self
            .budget
            .as_ref()
            .is_some_and(|budget| budget.focus_handle(cx).is_focused(window));
        let muted = cx.theme().muted_foreground;
        let off = self.why_off(cx);
        let (has_goal, pending, failure) = {
            let held = self.timeline.read(cx);
            let ui = held.activity_ui();
            (
                held.activity().goal.is_some(),
                ui.goal_pending,
                self.submitted
                    .is_none()
                    .then(|| ui.goal_failure.as_ref().map(words::failure))
                    .flatten(),
            )
        };
        let problem = self
            .invalid
            .map(|invalid| message(invalid).to_owned())
            .or(failure);
        let label = |text: &'static str| {
            div()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(muted)
                .child(text)
        };
        let save = cx.entity();
        let cancel = cx.entity();
        let unit = div()
            .text_small()
            .text_color(muted)
            .child(words::TOKENS_UNIT);
        v_flex()
            .w(px(GOAL_WIDTH))
            .gap_3()
            .child(
                div()
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(if has_goal {
                        words::EDIT_TITLE
                    } else {
                        words::SET_GOAL
                    }),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(label(words::OBJECTIVE.get()))
                    .child(framed(
                        Textarea::new(&self.objective).bordered(false),
                        objective_focused,
                        cx,
                    )),
            )
            .when_some(self.budget.as_ref(), |form, budget| {
                form.child(
                    v_flex()
                        .gap_1()
                        .child(label(words::BUDGET.get()))
                        .child(framed(
                            Input::new(budget).dense().bordered(false).suffix(unit),
                            budget_focused,
                            cx,
                        )),
                )
            })
            .when_some(problem, |form, problem| {
                form.child(
                    div()
                        .text_small()
                        .text_color(cx.theme().danger)
                        .child(problem),
                )
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("activity-goal-cancel")
                            .dense()
                            .outline()
                            .label(words::CANCEL)
                            .on_click(move |_, _, cx| {
                                cancel.update(cx, |this, cx| this.cancel(cx));
                            }),
                    )
                    .child(
                        neutral_primary(
                            Button::new("activity-goal-save").dense().label(words::SAVE),
                            off.is_none(),
                            cx,
                        )
                        .loading(pending)
                        .tip(Tip::new(off.unwrap_or(words::SAVE_TIP.get())))
                        .on_click(move |_, _, cx| save.update(cx, Self::save)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn a_harness_with_a_goal_but_no_budget_shows_no_token_budget(cx: &mut gpui::TestAppContext) {
        use ensemblr_client::SessionDetail;

        cx.update(gpui_component::init);
        let mut detail = SessionDetail::default();
        detail.activity.capabilities.goal = GoalCapability::Native;
        let timeline = cx.new(|_| {
            let session = crate::ui::snapshots::chat::fixtures::session();
            SessionTimeline::with_rows(session, Vec::new(), Vec::new(), Some(detail))
        });
        let (editor, window) =
            cx.add_window_view(|window, cx| GoalEditor::new(timeline, window, cx));

        assert!(editor.read_with(window, |editor, _| editor.budget.is_none()));
    }

    #[gpui::test]
    fn shift_enter_in_the_objective_breaks_the_line_without_saving(cx: &mut gpui::TestAppContext) {
        use ensemblr_client::SessionDetail;

        cx.update(gpui_component::init);
        let mut detail = SessionDetail::default();
        detail.activity.capabilities.goal = GoalCapability::Native;
        detail.activity.capabilities.goal_budget = true;
        let timeline = cx.new(|_| {
            let session = crate::ui::snapshots::chat::fixtures::session();
            SessionTimeline::with_rows(session, Vec::new(), Vec::new(), Some(detail))
        });
        let (editor, window) =
            cx.add_window_view(|window, cx| GoalEditor::new(timeline, window, cx));
        window.run_until_parked();
        let (objective, budget) = editor.read_with(window, |editor, _| {
            (editor.objective.clone(), editor.budget.clone())
        });
        budget
            .expect("this Harness takes a budget")
            .update_in(window, |budget, window, cx| {
                budget.set_value("ten", window, cx);
            });

        window.simulate_input("Ship it");
        window.simulate_keystrokes("shift-enter");
        editor.read_with(window, |editor, _| assert_eq!(editor.invalid, None));
        window.simulate_input("today");
        objective.read_with(window, |field, _| {
            assert_eq!(field.value(), "Ship it\ntoday");
        });
        window.dispatch_action(gpui_component::input::Enter {
            secondary: false,
            shift: false,
        });
        editor.read_with(window, |editor, _| {
            assert_eq!(editor.invalid, Some(Invalid::Budget));
        });
    }

    #[test]
    fn an_empty_objective_cannot_be_saved() {
        assert_eq!(change_of("   ", None), Err(Invalid::Objective));
        assert_eq!(change_of("", Some("100")), Err(Invalid::Objective));
    }

    #[test]
    fn the_objective_is_trimmed_and_an_empty_budget_means_none() {
        assert_eq!(
            change_of("  Ship it ", Some("  ")),
            Ok(GoalChange::Set {
                objective: "Ship it".to_owned(),
                token_budget: None
            })
        );
        assert_eq!(
            change_of("Ship it", None),
            Ok(GoalChange::Set {
                objective: "Ship it".to_owned(),
                token_budget: None
            })
        );
    }

    #[test]
    fn a_budget_reads_whole_tokens_with_separators() {
        assert_eq!(
            change_of("Ship it", Some("10,000")),
            Ok(GoalChange::Set {
                objective: "Ship it".to_owned(),
                token_budget: Some(10_000)
            })
        );
    }

    #[test]
    fn a_budget_that_is_not_a_whole_number_is_refused() {
        for text in ["ten", "1.5", "-3"] {
            assert_eq!(change_of("Ship it", Some(text)), Err(Invalid::Budget));
        }
    }
}
