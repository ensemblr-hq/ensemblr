//! "Run automations on <Machine>?" (ADR 0276): every automation the Machine
//! can run, each with what it does in full, ticked or not. Confirming turns
//! the ticked ones on there and the unticked ones off, then selects the
//! Machine; a refusal selects nothing. That is ADR 0250's approval, given to
//! that Machine's daemon.

mod work;

use std::collections::HashSet;

use ensemblr_client::AutomationView;
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};
use ensemblr_ui::commands::command_chip;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::settings_parts::{alert, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Task, Window, div, px,
};
use gpui_component::checkbox::Checkbox;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use crate::model::automation_machines::card::card;
use crate::model::automation_machines::choice::{Offer, Offered, Plan};
use crate::state::app::AppState;
use crate::strings::automation_machines as words;

#[cfg(test)]
mod tests;

/// Where the reading of the Machine's automations stands.
#[derive(Debug, Clone)]
pub(crate) enum Loaded {
    /// On its way.
    Reading,
    /// It couldn't be read.
    Failed,
    /// What the Machine can run.
    Read(Plan),
}

/// The dialog.
pub(crate) struct ChooseMachine {
    app: Entity<AppState>,
    /// The Machine being chosen.
    env: EnvironmentId,
    loaded: Loaded,
    /// The Projects whose long list of Issue links is open.
    open_links: HashSet<ProjectId>,
    /// The automation of a Project that changed between showing it and
    /// turning it on.
    changed: Option<(ProjectId, AutomationName)>,
    /// How many reads of an Environment have answered, for a test to wait on
    /// before it moves the clock past the deadline.
    #[cfg(test)]
    answered: usize,
}

/// Opens the dialog for running automations on `env`.
pub(crate) fn open(
    app: &Entity<AppState>,
    env: EnvironmentId,
    window: &mut Window,
    cx: &mut App,
) -> Entity<ChooseMachine> {
    let app = app.clone();
    let view = cx.new(|cx| ChooseMachine::new(app, env, cx));
    dialog::open(Size::Medium, &view, window, cx);
    view
}

/// What one automation of an offer does, in words, and its command or prompt.
fn facts_of(view: &AutomationView) -> (String, String) {
    let every = crate::strings::automations::every(&view.every.to_string());
    match &view.action {
        Action::Command { command, .. } => (every, command.clone()),
        Action::Pickup {
            issues,
            prompt,
            batch,
            ..
        } => {
            let mut facts = vec![words::marked(issues), every];
            facts.extend(batch.then(|| crate::strings::pickup::BATCHED.get().to_owned()));
            (facts.join(" · "), prompt.clone())
        }
    }
}

impl ChooseMachine {
    /// The dialog for `env`, reading what it can run at once.
    fn new(app: Entity<AppState>, env: EnvironmentId, cx: &mut Context<'_, Self>) -> Self {
        let view = Self {
            app,
            env,
            loaded: Loaded::Reading,
            open_links: HashSet::new(),
            changed: None,
            #[cfg(test)]
            answered: 0,
        };
        view.read(None, cx);
        view
    }

    /// Shows `plan` in place of a read, for a snapshot, which has no daemon.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn shows(
        &mut self,
        loaded: Loaded,
        changed: Option<(ProjectId, AutomationName)>,
        cx: &mut Context<'_, Self>,
    ) {
        self.loaded = loaded;
        self.changed = changed;
        cx.notify();
    }

    /// The names of the chosen Machine and of the one selected now.
    fn names(&self, cx: &App) -> (String, Option<(EnvironmentId, String)>) {
        let shown = card(&self.app.read(cx).automation_machines(None));
        let name = shown
            .members
            .iter()
            .find(|member| member.env == self.env)
            .map(|member| member.name.clone())
            .unwrap_or_default();
        (name, shown.selected)
    }

    /// The box of one automation, what it does and how often.
    fn offered(
        index: (usize, usize),
        project: ProjectId,
        offered: &Offered,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let (name, ticked) = (offered.view.name, offered.ticked);
        let (facts, text) = facts_of(&offered.view);
        let (offer, at) = index;
        let box_ = Checkbox::new(SharedString::from(format!("choose-machine-{offer}-{at}")))
            .checked(ticked)
            .disabled(dialog::working(cx.entity_id()))
            .label(name.to_string())
            .on_click(cx.listener(move |this, ticked: &bool, _, cx| {
                if let Loaded::Read(plan) = &this.loaded {
                    this.loaded = Loaded::Read(plan.ticked(project, name, *ticked));
                    cx.notify();
                }
            }));
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .items_start()
                    .gap_3()
                    .child(div().flex_none().child(box_))
                    .child(note(facts, cx).flex_1().min_w_0()),
            )
            .child(div().pl_6().child(command_chip(
                SharedString::from(format!("choose-machine-text-{offer}-{at}")),
                text,
                cx,
            )))
            .into_any_element()
    }

    /// What the pickups of `offer` take issues from at the Machine, when any
    /// tracker is linked or a repository is read there.
    fn links(&self, offer: &Offer, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let project = offer.project;
        let toggle = cx.listener(move |this, _, _, cx| {
            if !this.open_links.remove(&project) {
                this.open_links.insert(project);
            }
            cx.notify();
        });
        let repository = offer
            .repository
            .as_ref()
            .and_then(|repository| crate::ui::issue_links::repository(repository, cx));
        let links = (!offer.links.is_empty()).then(|| {
            crate::ui::issue_links::list(
                format!("choose-machine-links-{project}"),
                &offer.links,
                self.open_links.contains(&project),
                toggle,
                cx,
            )
        });
        (links.is_some() || repository.is_some()).then(|| {
            v_flex()
                .gap_1()
                .child(note(crate::strings::pickup::SCOPE_TITLE.get(), cx))
                .children(links)
                .children(repository)
                .into_any_element()
        })
    }

    /// One repository's Issue links and automations.
    fn offer(&self, index: usize, offer: &Offer, cx: &Context<'_, Self>) -> AnyElement {
        v_flex()
            .gap_2()
            .child(
                div()
                    .text_small()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(offer.label.clone()),
            )
            .children(self.links(offer, cx))
            .children(
                offer
                    .automations
                    .iter()
                    .enumerate()
                    .map(|(at, offered)| Self::offered((index, at), offer.project, offered, cx)),
            )
            .into_any_element()
    }

    /// The read plan: each repository's automations, then what the Machine
    /// doesn't have.
    fn plan(&self, plan: &Plan, name: &str, cx: &Context<'_, Self>) -> AnyElement {
        let offers: Vec<AnyElement> = plan
            .offers
            .iter()
            .enumerate()
            .map(|(index, offer)| self.offer(index, offer, cx))
            .collect();
        v_flex()
            .gap(px(ensemblr_ui::space::CARD))
            .children(
                offers
                    .is_empty()
                    .then(|| note(words::nothing_declared(name), cx)),
            )
            .children((!offers.is_empty()).then(|| {
                v_flex()
                    .gap_3()
                    .child(note(words::MOVE_TURN_ON.get(), cx))
                    .children(offers)
            }))
            .children(
                (!plan.missing.is_empty()).then(|| note(words::not_on(name, &plan.missing), cx)),
            )
            .into_any_element()
    }
}

impl Render for ChooseMachine {
    /// What the choice does, what to turn on, and what changed meanwhile.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let (name, selected) = self.names(cx);
        let lead = match &selected {
            Some((env, from)) if *env != self.env => words::moves_from(from),
            _ => words::FIRST.get().to_owned(),
        };
        let body = match &self.loaded {
            Loaded::Reading => note(words::reading(&name), cx).into_any_element(),
            Loaded::Failed => alert(
                IconName::TriangleAlert,
                ensemblr_ui::theme::hues(cx).failed,
                words::read_failed(&name),
                cx,
            ),
            Loaded::Read(plan) => self.plan(plan, &name, cx),
        };
        let unread = matches!(&self.loaded, Loaded::Read(plan) if plan.unread);
        let unread = selected
            .filter(|_| unread)
            .map(|(_, from)| note(words::selected_unread(&from), cx));
        v_flex()
            .debug_selector(|| "choose-machine".to_owned())
            .gap(px(ensemblr_ui::space::CARD))
            .child(div().text_body().child(lead))
            .children(unread)
            .children(self.changed.map(|(_, changed)| {
                alert(
                    IconName::TriangleAlert,
                    cx.theme().warning,
                    words::changed_meanwhile(changed.as_str()),
                    cx,
                )
            }))
            .child(body)
    }
}

impl Dialog for ChooseMachine {
    /// The question, naming the Machine.
    fn title(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::choose_title(&self.names(cx).0).into())
    }

    /// "Run on" the Machine, or that the switches are being turned.
    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let label = if dialog::working(cx.entity_id()) {
            words::WORKING.get().to_owned()
        } else {
            words::run_on(&self.names(cx).0)
        };
        Some(label.into())
    }

    /// Only once what the Machine can run was read.
    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        matches!(self.loaded, Loaded::Read(_))
    }

    /// Turns the switches as ticked, then selects the Machine.
    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        self.confirm(cx)
    }
}
