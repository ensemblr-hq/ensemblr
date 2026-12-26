//! Repository → Scripts' Issue pickup section (ADR 0275): the scope every
//! pickup of the repository shares, a row per `[automations.<name>]` pickup,
//! what the picked Workspace's file changes beside what the Base branch says,
//! the Add and Edit dialog and the latest run's record. Changes go to the
//! file; turning a pickup on and running it go to the daemon that runs it.

mod form;
mod record;
mod row;
mod scope;

use ensemblr_client::AutomationList;
use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::pickup::PickupSettings;
use ensemblr_ui::dialog::{self, Question};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, alert_of, group, note, section, section_with_action};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariant};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::{live_targets, workspace_branch};
use crate::model::pickup::{self, merged_blocks};
use crate::state::automations::Automations;
use crate::state::pickup_choices::PickupChoices;
use crate::state::repo_settings::RepoSettings;
use crate::strings::automations as automation_words;
use crate::strings::pickup as words;

#[cfg(test)]
mod tests;

/// The Workspace whose file the section's changes go to.
#[derive(Debug, Clone)]
struct Writes {
    name: String,
    branch: String,
}

/// What one frame of the section is drawn from.
struct Page<'a> {
    list: &'a AutomationList,
    view: Option<&'a RepoSettingsView>,
    /// Where changes go; `None` when the section can't write.
    writes: Option<Writes>,
    /// A write or a switch is on its way.
    pending: bool,
    /// The Project's pickups at work now.
    at_work: u32,
}

impl Page<'_> {
    /// The picked file's pickups and scope, when they can be changed.
    fn edited(&self) -> Option<&PickupSettings> {
        self.writes.as_ref().and(self.view).map(|view| &view.pickup)
    }
}

/// The section.
pub(super) struct PickupSection {
    settings: Entity<RepoSettings>,
    automations: Entity<Automations>,
    choices: Entity<PickupChoices>,
    /// Why no switch may be turned, said in each one's tooltip: what the
    /// Machine that runs automations lacks.
    held: Option<SharedString>,
    /// Why the last write was refused.
    refused: Option<SharedString>,
    /// The pickup whose latest run is open.
    open_run: Option<AutomationName>,
}

impl PickupSection {
    /// The section over `settings`, the picked file, and `automations`, what
    /// the daemon that runs them says.
    pub(super) fn new(
        settings: Entity<RepoSettings>,
        automations: Entity<Automations>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let (app, project) = {
            let settings = settings.read(cx);
            (settings.app().clone(), settings.project())
        };
        let choices = cx.new(|cx| PickupChoices::new(&app, project, cx));
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&automations, |_, _, cx| cx.notify()).detach();
        cx.observe(&choices, |_, _, cx| cx.notify()).detach();
        cx.observe(&app, |_, _, cx| cx.notify()).detach();
        Self {
            settings,
            automations,
            choices,
            held: None,
            refused: None,
            open_run: None,
        }
    }

    /// Holds every switch off with `why`, or lets them be turned (`None`).
    #[expect(dead_code, reason = "the Machine panes say what the runner lacks")]
    pub(super) fn hold(&mut self, why: Option<SharedString>, cx: &mut Context<'_, Self>) {
        self.held = why;
        cx.notify();
    }

    /// The Workspace changes go to: the one picked in Writes to, once its file
    /// was read and parses.
    fn writes(settings: &RepoSettings, cx: &App) -> Option<Writes> {
        let workspace = settings.workspace()?;
        let view = settings.view()?;
        if view.workspace != Some(workspace) || matches!(view.file, RepoFile::Unparseable { .. }) {
            return None;
        }
        let target = live_targets(settings, cx)
            .into_iter()
            .find(|target| target.id == workspace)?;
        Some(Writes {
            name: target.name,
            branch: workspace_branch(settings, Some(workspace), cx)?,
        })
    }

    /// Writes `next` over the picked file, keeping what a refusal says.
    fn write(&mut self, next: PickupSettings, cx: &mut Context<'_, Self>) {
        let Some(was) = self
            .settings
            .read(cx)
            .view()
            .map(|view| view.pickup.clone())
        else {
            return;
        };
        self.refused = None;
        let written = self
            .settings
            .update(cx, |settings, cx| settings.write_pickup(was, next, cx));
        cx.spawn(async move |this, cx| {
            let written = written.await;
            let _gone = this.update(cx, |this, cx| {
                this.refused = written.err();
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks before the block `name` is taken out of `workspace`'s file;
    /// `merged` says it runs until that branch is merged.
    fn ask_remove(
        name: AutomationName,
        workspace: &str,
        merged: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let this = cx.entity().downgrade();
        dialog::confirm(
            Question {
                title: words::remove_title(name.as_str()).into(),
                description: words::remove_body(workspace, merged).into(),
                ok: words::REMOVE_OK.get().into(),
                variant: ButtonVariant::Danger,
            },
            move |cx| {
                let _gone = this.update(cx, |this, cx| this.remove(name, cx));
            },
            window,
            cx,
        );
    }

    /// Takes the block `name` out of the picked file.
    fn remove(&mut self, name: AutomationName, cx: &mut Context<'_, Self>) {
        let next = self
            .settings
            .read(cx)
            .view()
            .map(|view| pickup::without_pickup(&view.pickup, name));
        if let Some(next) = next {
            self.write(next, cx);
        }
    }

    /// Puts the Base branch's block `name` back into the picked file.
    fn keep(&mut self, name: AutomationName, cx: &mut Context<'_, Self>) {
        let merged = self
            .automations
            .read(cx)
            .list()
            .map(merged_blocks)
            .and_then(|mut blocks| blocks.remove(&name));
        let next = self
            .settings
            .read(cx)
            .view()
            .zip(merged)
            .map(|(view, block)| pickup::with_pickup(&view.pickup, name, block));
        if let Some(next) = next {
            self.write(next, cx);
        }
    }

    /// Opens the Add dialog, or the Edit dialog of the block `editing`.
    fn open_form(
        &mut self,
        editing: Option<AutomationName>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(writes) = Self::writes(self.settings.read(cx), cx) else {
            return;
        };
        form::open(
            form::Target {
                settings: self.settings.clone(),
                automations: self.automations.clone(),
                choices: self.choices.clone(),
                workspace: writes.name,
                editing,
            },
            window,
            cx,
        );
    }

    /// The refusals and what the trackers skip, over the rows.
    fn alerts(&self, page: &Page<'_>, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let mut alerts = Vec::new();
        let automations = self.automations.read(cx);
        let changed = automations.changed().filter(|name| {
            page.list
                .automations
                .iter()
                .any(|view| view.name == *name && view.pickup.is_some())
        });
        if let Some(name) = changed {
            alerts.push(alert(
                IconName::TriangleAlert,
                cx.theme().warning,
                automation_words::command_changed_notice(name.as_str()),
                cx,
            ));
        }
        let refused = self.refused.clone().or_else(|| {
            automations
                .failure()
                .map(|failure| SharedString::from(failure.to_owned()))
        });
        if let Some(refused) = refused {
            alerts.push(alert(IconName::CircleX, cx.theme().danger, refused, cx));
        }
        alerts.extend(skipped_alert(page.list, cx));
        alerts
    }

    /// The blocks the parser skipped, under the rows: each path and why.
    fn skipped(page: &Page<'_>, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let lines: Vec<AnyElement> = page
            .view?
            .diagnostics
            .iter()
            .filter(|diagnostic| pickup::skipped_name(&diagnostic.path).is_some())
            .map(|diagnostic| {
                v_flex()
                    .child(
                        div()
                            .text_small()
                            .font_family(cx.theme().mono_font_family.clone())
                            .child(diagnostic.path.clone()),
                    )
                    .child(note(
                        crate::strings::config_diag::toml_text(&diagnostic.code),
                        cx,
                    ))
                    .into_any_element()
            })
            .collect();
        (!lines.is_empty()).then(|| v_flex().gap_2().px_4().children(lines).into_any_element())
    }

    /// The section's body: the intro, the alerts, the scope, the rows and the
    /// open run.
    fn body(&self, page: &Page<'_>, cx: &Context<'_, Self>) -> AnyElement {
        let settings = self.settings.read(cx);
        let intro = match &page.writes {
            Some(writes) => words::intro_writes(&writes.name),
            None if live_targets(settings, cx).is_empty() => {
                words::INTRO_NO_WORKSPACE.get().to_owned()
            }
            None => words::INTRO.get().to_owned(),
        };
        let merged = merged_blocks(page.list);
        let rows = pickup::rows(page.list, &merged, page.edited());
        let mut body = v_flex().gap_3().child(
            div()
                .px(gpui::px(ensemblr_ui::space::CARD))
                .child(note(intro, cx)),
        );
        body = body.children(self.alerts(page, cx));
        if rows.is_empty() {
            body = body.child(quiet_card(words::EMPTY.get(), cx));
        } else {
            body = body.children(self.scope(page, cx));
            let cards = rows
                .iter()
                .enumerate()
                .map(|(index, row)| self.row(index, row, page, cx))
                .collect();
            body = body.child(group(cards, cx));
        }
        body.children(Self::skipped(page, cx))
            .children(self.record(page, cx))
            .into_any_element()
    }
}

/// One alert listing what the trackers skip, from every merged pickup.
fn skipped_alert(list: &AutomationList, cx: &App) -> Option<AnyElement> {
    let mut lines: Vec<String> = Vec::new();
    let notices = list
        .automations
        .iter()
        .filter_map(|view| view.pickup.as_ref())
        .flat_map(|status| status.notices.iter());
    for line in notices.filter_map(words::skip) {
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    (!lines.is_empty()).then(|| {
        let body = v_flex()
            .gap_1()
            .children(lines.into_iter().map(|line| div().child(line)));
        alert_of(IconName::TriangleAlert, cx.theme().warning, body, cx)
    })
}

/// `text` as the one row of a card.
fn quiet_card(text: &'static str, cx: &App) -> AnyElement {
    let line = h_flex().px_4().py_2().child(note(text, cx));
    group(vec![line.into_any_element()], cx).into_any_element()
}

impl Render for PickupSection {
    /// The section, empty while no Project is picked.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let settings = self.settings.read(cx);
        if settings.project().is_none() {
            return div();
        }
        let automations = self.automations.read(cx);
        let view = settings.view().cloned();
        let pending = settings.pending() || automations.pending();
        let writes = Self::writes(settings, cx);
        let list = automations.list().cloned();
        let at_work = list.as_ref().map_or(0, |list| {
            pickup::at_work(settings.app().read(cx).store(), list.project)
        });
        let Some(list) = list else {
            let body = quiet_card(words::LOADING.get(), cx);
            return div()
                .child(section(words::TITLE.get(), None, body, cx))
                .probe("pickup-section");
        };
        let page = Page {
            list: &list,
            view: view.as_ref(),
            writes,
            pending,
            at_work,
        };
        let body = self.body(&page, cx);
        let section = if page.writes.is_some() {
            let add = Button::new("pickup-add")
                .probe("pickup-add")
                .dense()
                .outline()
                .icon(IconName::Plus)
                .label(words::ADD)
                .disabled(page.pending)
                .on_click(cx.listener(|this, _, window, cx| this.open_form(None, window, cx)));
            section_with_action(words::TITLE.get(), None, add.into_any_element(), body, cx)
        } else {
            section(words::TITLE.get(), None, body, cx)
        };
        div().child(section).probe("pickup-section")
    }
}
