//! Repository → Scripts' "Where automations run" (ADR 0276): which Machine
//! runs them, and one row for that Machine and every other that has the
//! repository, with its limit and what it lacks. It says the same from every
//! Machine of a Fleet; `model::automation_machines` decides every state.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::{EnvironmentId, ProjectId};
use ensemblr_ui::commands::command_chip;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::pill::{Tone, pill};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{PickRow, pick_button};
use ensemblr_ui::settings_parts::{alert_of, group, note};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Action as _, Anchor, AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::refused;
use crate::command::environments::FleetSettings;
use crate::model::automation_machines as model;
use crate::model::automation_machines::rows::{Lack, Limit, Row, State, rows, sign_in_command};
use crate::model::automation_machines::{Above, Machine};
use crate::model::fleet::Busy;
use crate::state::app::AppState;
use crate::state::automations::Automations;
use crate::strings::automation_machines as words;

/// The section.
pub(in super::super) struct MachinesSection {
    app: Entity<AppState>,
    automations: Entity<Automations>,
    /// The lists asked for, for rows of Machines that aren't the runner, each
    /// with how often that Environment's Store had resubscribed then. A
    /// Machine that stops answering is taken out, so it is asked again.
    asked: BTreeMap<(EnvironmentId, ProjectId), u64>,
    /// Why each Machine's last limit was refused.
    failures: BTreeMap<EnvironmentId, String>,
    /// The Machines a limit is being saved on.
    saving: BTreeSet<EnvironmentId>,
}

/// What one render shows.
struct Shown {
    pane: EnvironmentId,
    above: Option<Above>,
    rows: Vec<Row>,
}

impl MachinesSection {
    /// The section over the page's `automations`.
    pub(super) fn new(
        app: Entity<AppState>,
        automations: Entity<Automations>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        cx.observe(&app, |this, _, cx| {
            this.read_rows(cx);
            cx.notify();
        })
        .detach();
        cx.observe(&automations, |_, _, cx| cx.notify()).detach();
        let mut section = Self {
            app,
            automations,
            asked: BTreeMap::new(),
            failures: BTreeMap::new(),
            saving: BTreeSet::new(),
        };
        section.read_rows(cx);
        section
    }

    /// Asks each Machine outside the Fleet for its list, since its row says
    /// whether its automations are on: once while it keeps answering, and
    /// again once it came back or its subscription started over.
    fn read_rows(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.automations.read(cx).pane() else {
            return;
        };
        let app = self.app.read(cx);
        let machines = app.automation_machines(Some(project));
        if !model::joined(&machines) {
            return;
        }
        let answering: Vec<_> = machines
            .iter()
            .filter(|machine| machine.key.is_none() && !machine.own)
            .filter(|machine| machine.contact == crate::model::Connection::Ready)
            .filter_map(|machine| {
                let key = (machine.env, machine.checkout.as_ref()?.project);
                let count = app.store_for(machine.env)?.resubscriptions();
                Some((key, count, machine.list.is_none()))
            })
            .collect();
        self.asked
            .retain(|key, _| answering.iter().any(|(held, ..)| held == key));
        for ((env, project), count, unread) in answering {
            if unread && self.asked.get(&(env, project)) != Some(&count) {
                self.asked.insert((env, project), count);
                self.app
                    .update(cx, |app, cx| app.read_automation_list(env, project, cx))
                    .detach();
            }
        }
    }

    /// The section's content, or `None` while it isn't shown: outside a
    /// Fleet, only a repository that declares a pickup has it.
    fn content(&self, cx: &App) -> Option<Shown> {
        let automations = self.automations.read(cx);
        let project = automations.pane()?;
        let app = self.app.read(cx);
        let pane = app.project_key(project).env;
        let shared = app
            .store_for(pane)
            .and_then(|store| store.project(project))
            .is_some_and(|info| info.origin.is_some());
        let mut machines = app.automation_machines(Some(project));
        heard(&mut machines, automations, cx);
        let declares_pickup = automations.list().is_some_and(|list| {
            list.automations
                .iter()
                .any(|view| matches!(view.action, Action::Pickup { .. }))
        });
        (model::joined(&machines) || declares_pickup).then(|| Shown {
            pane,
            above: model::above(pane, &machines),
            rows: rows(pane, shared, &machines),
        })
    }

    /// Saves `limit` on `env`, saying under its row why it was refused.
    fn set_limit(
        &mut self,
        env: EnvironmentId,
        limit: Option<PickupLimit>,
        cx: &mut Context<'_, Self>,
    ) {
        self.failures.remove(&env);
        self.saving.insert(env);
        let asked = self
            .app
            .update(cx, |app, cx| app.set_automation_limit(env, limit, cx));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            let _gone = this.update(cx, |this, cx| {
                this.saving.remove(&env);
                if let Err(failure) = answer {
                    this.failures.insert(env, failure);
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// Puts the runner's list, which the page reads itself, on its Machine.
fn heard(machines: &mut [Machine], automations: &Automations, cx: &App) {
    let (Some(runner), Some(list)) = (automations.runner(), automations.list()) else {
        return;
    };
    if automations.of_runner(cx) {
        for machine in machines
            .iter_mut()
            .filter(|machine| machine.env == runner.env)
        {
            machine.list = Some(list.clone());
        }
    }
}

impl Render for MachinesSection {
    /// The line over the rows, the rows and what "At once" means.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(shown) = self.content(cx) else {
            return div().hidden();
        };
        let body = v_flex()
            .gap_3()
            .children(shown.above.as_ref().map(|above| Self::above(above, cx)))
            .children(self.outside_alert(&shown, cx));
        let rows = shown
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| self.row(index, row, shown.pane, cx))
            .collect();
        div()
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        div()
                            .px(gpui::px(ensemblr_ui::space::CARD))
                            .text_section()
                            .child(words::TITLE.get()),
                    )
                    .child(body)
                    .child(group(rows, cx))
                    .child(
                        div()
                            .px(gpui::px(ensemblr_ui::space::CARD))
                            .child(note(words::LIMIT_HINT.get(), cx)),
                    ),
            )
            .probe("automation-machines-section")
    }
}

impl MachinesSection {
    /// Which Machine runs them, with the way to the Fleet's picker.
    fn above(above: &Above, cx: &App) -> AnyElement {
        let open = |label: ensemblr_lang::Msg| {
            Button::new("automation-machines-change")
                .dense()
                .outline()
                .label(label.get())
                .on_click(|_, window, cx| {
                    window.dispatch_action(FleetSettings.boxed_clone(), cx);
                })
        };
        let (text, button) = match above {
            Above::Runs(machine) => (words::runs_on(machine), words::CHANGE),
            Above::Moving { to, stopping } => (words::moving(to, stopping), words::CHANGE),
            Above::NoneChosen => {
                let body = v_flex()
                    .gap_2()
                    .child(words::NONE_CHOSEN.get())
                    .child(h_flex().child(open(words::CHOOSE)));
                return alert_of(IconName::TriangleAlert, cx.theme().warning, body, cx);
            }
        };
        h_flex()
            .gap_4()
            .px(gpui::px(ensemblr_ui::space::CARD))
            .items_center()
            .child(div().flex_1().min_w_0().text_body().child(text))
            .child(open(button))
            .into_any_element()
    }

    /// The alert over a pane of a Machine outside the Fleet, with "Add to My
    /// Fleet".
    fn outside_alert(&self, shown: &Shown, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let row = shown
            .rows
            .iter()
            .find(|row| row.env == shown.pane && row.outside)?;
        let machines = self.app.read(cx).automation_machines(None);
        let selected = model::fleet_host(&machines)
            .and_then(|host| host.selected.as_ref())
            .map(|machine| machine.name.clone());
        let body = v_flex()
            .gap_2()
            .child(words::outside_alert(&row.name, selected.as_deref()))
            .child(h_flex().child(self.add_to_fleet(row.env, cx)));
        Some(alert_of(
            IconName::TriangleAlert,
            cx.theme().warning,
            body,
            cx,
        ))
    }

    /// "Add to My Fleet" for `env`.
    fn add_to_fleet(&self, env: EnvironmentId, cx: &Context<'_, Self>) -> Button {
        let adding = self.app.read(cx).fleet().busy.is_some();
        let app = self.app.clone();
        let busy = self.app.read(cx).fleet().busy == Some(Busy::Adding(env));
        Button::new(SharedString::from(format!("automation-machines-add-{env}")))
            .dense()
            .outline()
            .label(crate::strings::fleet::ADD_TO_FLEET.get())
            .loading(busy)
            .disabled(adding)
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| app.add_environment_to_fleet(env, cx));
            })
    }

    /// One Machine's row.
    fn row(
        &self,
        index: usize,
        row: &Row,
        pane: EnvironmentId,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let head = h_flex()
            .gap_3()
            .items_center()
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_body()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .truncate()
                            .child(row.name.clone()),
                    )
                    .children(
                        row.state
                            .map(|state| pill(tone(state), words::state(state), cx)),
                    ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_small()
                            .text_color(muted)
                            .child(words::AT_ONCE.get()),
                    )
                    .child(self.limit(index, row, cx)),
            );
        let outside = (row.outside && row.env != pane).then(|| {
            h_flex()
                .gap_4()
                .items_start()
                .child(note(words::OUTSIDE.get(), cx).flex_1().min_w_0())
                .child(self.add_to_fleet(row.env, cx))
        });
        v_flex()
            .gap_2()
            .px_4()
            .py_3()
            .child(head)
            .children(row.line.as_ref().map(|line| note(words::line(line), cx)))
            .children(
                row.lacks
                    .iter()
                    .enumerate()
                    .map(|(lack, held)| lacking((index, lack), held, cx)),
            )
            .children(outside)
            .children(
                self.failures
                    .get(&row.env)
                    .map(|failure| refused(failure, cx)),
            )
            .into_any_element()
    }

    /// The row's "At once" picker: `As set`, then 1 to 10.
    fn limit(&self, index: usize, row: &Row, cx: &Context<'_, Self>) -> AnyElement {
        let (limit, held) = match row.limit {
            Limit::Open(limit) => (limit, None),
            Limit::Held(limit, off) => (limit, Some(off)),
            Limit::Unknown => return note("—", cx).into_any_element(),
        };
        let off = held.is_some() || self.saving.contains(&row.env);
        let shown = limit.map_or_else(
            || words::AS_SET.get().to_owned(),
            |limit| limit.get().to_string(),
        );
        let choices: Vec<Option<PickupLimit>> = std::iter::once(None)
            .chain((PickupLimit::MIN..=PickupLimit::MAX).map(PickupLimit::new))
            .collect();
        let (env, this) = (row.env, cx.entity().downgrade());
        let button = Button::new(("automation-machines-limit", index))
            .dense()
            .outline();
        let picker = pick_button(
            button,
            shown,
            Anchor::TopRight,
            off,
            choices,
            move |_, choice: &Option<PickupLimit>, _| match choice {
                None => PickRow::new(
                    words::AS_SET.get(),
                    words::AS_SET_DETAIL.get(),
                    limit.is_none(),
                ),
                Some(one) => PickRow::plain(one.get().to_string(), limit == Some(*one)),
            },
            move |choice: &Option<PickupLimit>, _, cx| {
                let choice = *choice;
                let _gone = this.update(cx, |this, cx| this.set_limit(env, choice, cx));
            },
        );
        let tip = held.map(|held| words::off(held, &row.name));
        let wrapped = div()
            .id(("automation-machines-limit-tip", index))
            .child(picker);
        match tip {
            Some(tip) => wrapped.tip(tip).into_any_element(),
            None => wrapped.into_any_element(),
        }
    }
}

/// Something `row`'s Machine lacks, with the command that signs it in.
fn lacking((row, lack): (usize, usize), held: &Lack, cx: &App) -> AnyElement {
    match held {
        Lack::Tracker(tracker) => note(words::lacks_tracker(*tracker), cx).into_any_element(),
        Lack::Forge { source, host } => h_flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(note(words::lacks_forge(*source), cx))
            .child(command_chip(
                SharedString::from(format!("automation-machines-sign-in-{row}-{lack}")),
                sign_in_command(*source, host.as_deref()),
                cx,
            ))
            .into_any_element(),
    }
}

/// The pill's tone for `state`.
const fn tone(state: State) -> Tone {
    match state {
        State::Unreachable { stops: true } | State::Failing => Tone::Failed,
        State::NeedsUpdate | State::NoRepository | State::Waiting | State::Changed => Tone::Needs,
        State::On => Tone::Finished,
        State::Unreachable { stops: false }
        | State::Connecting
        | State::Stopping
        | State::Checking
        | State::Off => Tone::Neutral,
    }
}

#[cfg(test)]
mod tests;
