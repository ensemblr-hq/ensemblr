//! The goal editor: a short form in the goal's popover, an objective and,
//! where the Harness takes one, an optional token budget.

use ensemblr_client::{GoalCapability, GoalChange};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, v_flex};

use super::GOAL_WIDTH;
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::activity as words;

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
/// not a whole number of tokens (commas and spaces are ignored).
fn change_of(objective: &str, budget: Option<&str>) -> Result<GoalChange, Invalid> {
    let objective = objective.trim();
    if objective.is_empty() {
        return Err(Invalid::Objective);
    }
    let token_budget = match budget.map(|text| text.replace([',', ' '], "")) {
        Some(text) if !text.is_empty() => Some(text.parse::<u64>().map_err(|_| Invalid::Budget)?),
        _ => None,
    };
    Ok(GoalChange::Set {
        objective: objective.to_owned(),
        token_budget,
    })
}

/// What a form field says is wrong.
const fn message(invalid: Invalid) -> &'static str {
    match invalid {
        Invalid::Objective => words::OBJECTIVE_REQUIRED,
        Invalid::Budget => words::BUDGET_INVALID,
    }
}

/// The editor, one per opening: it starts from the goal as it stands.
pub(super) struct GoalEditor {
    timeline: Entity<SessionTimeline>,
    objective: Entity<InputState>,
    /// Only where the Harness takes a budget.
    budget: Option<Entity<InputState>>,
    invalid: Option<Invalid>,
    /// Save was pressed, and the answer hasn't settled it.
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
        let (goal, native) = {
            let held = timeline.read(cx);
            let activity = held.activity();
            (
                activity.goal.clone(),
                activity.capabilities.goal == GoalCapability::Native,
            )
        };
        let objective = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(words::EDITOR_OBJECTIVE_PLACEHOLDER)
                .default_value(
                    goal.as_ref()
                        .map_or_else(String::new, |g| g.objective.clone()),
                )
        });
        let budget = native.then(|| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(words::BUDGET_PLACEHOLDER)
                    .default_value(
                        goal.as_ref()
                            .and_then(|g| g.token_budget)
                            .map_or_else(String::new, |tokens| tokens.to_string()),
                    )
            })
        });
        let mut subscriptions = vec![
            cx.subscribe_in(&objective, window, Self::on_input),
            cx.observe(&timeline, Self::settled),
        ];
        if let Some(budget) = &budget {
            subscriptions.push(cx.subscribe_in(budget, window, Self::on_input));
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

    /// Enter in a field saves.
    fn on_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.save(cx);
        }
    }

    /// Sends the goal the fields hold, or says what is wrong with them.
    fn save(&mut self, cx: &mut Context<'_, Self>) {
        if self.submitted.is_some() {
            return;
        }
        let objective = self.objective.read(cx).value();
        let budget = self.budget.as_ref().map(|input| input.read(cx).value());
        match change_of(&objective, budget.as_deref()) {
            Ok(change) => {
                self.invalid = None;
                self.submitted = Some(objective.trim().to_owned().into());
                self.seen_pending = false;
                self.timeline
                    .update(cx, |timeline, cx| timeline.change_goal(change, cx));
            }
            Err(invalid) => self.invalid = Some(invalid),
        }
        cx.notify();
    }

    /// Goes back to the goal, or closes where the Harness showed none (Claude
    /// reports no goal to a local host), once the request that saved it has
    /// settled without a failure; a failure stays under the fields.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "cx.observe hands the observed entity over by value"
    )]
    fn settled(&mut self, timeline: Entity<SessionTimeline>, cx: &mut Context<'_, Self>) {
        let Some(sent) = self.submitted.clone() else {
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
                timeline.update(cx, |timeline, cx| {
                    let back = timeline
                        .activity()
                        .goal
                        .is_some()
                        .then_some(ActivityPopover::Goal);
                    timeline.set_activity_popover(back, cx);
                });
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

impl Render for GoalEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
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
        v_flex()
            .w(px(GOAL_WIDTH))
            .gap_3()
            .child(
                div()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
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
                    .child(label(words::OBJECTIVE))
                    .child(Input::new(&self.objective).dense()),
            )
            .when_some(self.budget.as_ref(), |form, budget| {
                form.child(
                    v_flex()
                        .gap_1()
                        .child(label(words::BUDGET))
                        .child(Input::new(budget).dense()),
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
                gpui_component::h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("activity-goal-cancel")
                            .dense()
                            .outline()
                            .label(words::CANCEL)
                            .on_click(move |_, _, cx| {
                                cancel.update(cx, |this, cx| this.cancel(cx))
                            }),
                    )
                    .child(
                        Button::new("activity-goal-save")
                            .dense()
                            .primary()
                            .label(words::SAVE)
                            .loading(pending)
                            .disabled(pending)
                            .tip(ensemblr_ui::tooltip::Tip::new(words::SAVE_TIP))
                            .on_click(move |_, _, cx| save.update(cx, Self::save)),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
