//! Repository → Automations: where this repository's automations run, its
//! Issue pickups and scheduled commands, one row each with one status line and
//! one visible button (ADR 0315). The page reads the daemon's list, the file
//! of the Workspace written to and the runner; `model::automations` decides
//! what a row says.

mod form;
mod row;
mod runs;
mod runs_on;
mod start;

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::AutomationList;
use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_core::automation::declaration::{Action, Automation};
use ensemblr_core::{AutomationName, ProjectId};
use ensemblr_ui::menu::{Menu, Row as MenuRow};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, alert_of, group, note, with_code};
use gpui::{
    Anchor, AnyElement, AnyWindowHandle, AppContext as _, AsyncApp, Context, Entity, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, WeakEntity, Window,
};
use gpui_component::button::Button;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::{live_targets, refused};
use crate::model::View;
use crate::model::automation_machines::card::Waited;
use crate::model::automation_machines::page::{PageLine, RunsOn, runs_on as line_under, waiting};
use crate::model::automation_machines::{Machine, Runner, find};
use crate::model::automations::draft::{Change, Kind};
use crate::model::automations::rows::{Row, rows};
use crate::model::settings::Pane;
use crate::model::settings::repo::Target;
use crate::model::trackers::seed_message;
use crate::state::app::AppState;
use crate::state::automation_overview::follow_automations;
use crate::state::automations::Automations;
use crate::state::pickup_choices::PickupChoices;
use crate::state::repo_settings::{RepoSettings, SaveIn};
use crate::state::toast;
use crate::strings::automations as automation_words;
use crate::strings::automations_page as words;
use crate::strings::repo_settings as file_words;
use crate::ui::settings::nav::project_of;

#[cfg(test)]
mod tests;

/// What "Set up the factory" types into the new chat, unsent.
const ADOPT: &str = "/factory:adopt";

/// The start of a prompt the factory wrote.
const FACTORY_PREFIX: &str = "/factory:";

/// The page of one repository's automations.
pub(super) struct AutomationsPane {
    settings: Entity<RepoSettings>,
    automations: Entity<Automations>,
    choices: Entity<PickupChoices>,
    /// Why a removal or the factory's Workspace was refused.
    refused: Option<SharedString>,
    /// Why the last "Stop waiting" was refused.
    give_up_failed: Option<SharedString>,
    /// The automations whose long prompt or command is shown whole.
    whole: BTreeSet<AutomationName>,
    _following: (Subscription, Task<()>),
}

/// What one render works from.
struct Seen {
    /// The list the rows come from.
    list: Option<AutomationList>,
    view: Option<RepoSettingsView>,
    /// The Workspace whose file the rows read; `None` when it can't be read.
    workspace: Option<Target>,
    runner: Runner,
    /// The list is the runner's.
    known: bool,
    /// The Machines the runner waits for, as the repository's word lists them.
    waiting: Vec<Waited>,
    under: RunsOn,
    /// The repository's `origin`, normalised; `None` without a git remote.
    repository: Option<String>,
    /// The line that names the repository taking the same issues.
    same_issues: Option<String>,
    /// That repository's name and its Project, while a connected Machine has it.
    other: Option<(String, ProjectId)>,
    at_work: u32,
    pending: bool,
    forge_host: Option<String>,
    /// The runner is this computer, the one whose CLIs Settings → Git installs.
    runner_here: bool,
}

impl Seen {
    /// The automations of the Workspace's file.
    fn file(&self) -> Option<&BTreeMap<AutomationName, Automation>> {
        self.workspace
            .as_ref()
            .and(self.view.as_ref())
            .map(|view| &view.automations)
    }

    /// The rows the page lists.
    fn rows(&self) -> Vec<Row<'_>> {
        self.list
            .as_ref()
            .map_or_else(Vec::new, |list| rows(list, self.file()))
    }
}

/// The live Workspace whose file the rows read: the one `settings` read, while
/// that file can be parsed.
fn read_target(settings: &RepoSettings, cx: &gpui::App) -> Option<Target> {
    let view = settings.view()?;
    let picked = settings.workspace().filter(|picked| {
        view.workspace == Some(*picked) && !matches!(view.file, RepoFile::Unparseable { .. })
    })?;
    live_targets(settings, cx)
        .into_iter()
        .find(|target| target.id == picked)
}

/// Whether the factory already set up the repository whose rows `list` and the
/// Workspace's `file` give, so the Add menu doesn't offer it again.
fn adopted(list: &AutomationList, file: Option<&BTreeMap<AutomationName, Automation>>) -> bool {
    rows(list, file).iter().any(|row| {
        matches!(&row.shown.action, Action::Pickup { prompt, .. }
            if prompt.starts_with(FACTORY_PREFIX))
    })
}

impl AutomationsPane {
    /// A page for the Project the Settings show.
    pub(super) fn new(
        app: &Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let settings = cx.new(|cx| RepoSettings::new(app.clone(), project, cx));
        let automations = cx.new(|cx| Automations::new(app.clone(), project, cx));
        let choices = cx.new(|cx| PickupChoices::new(app, &automations, cx));
        cx.observe(&settings, |this, _, cx| this.read_first(cx))
            .detach();
        cx.observe(&automations, |_, _, cx| cx.notify()).detach();
        cx.observe(&choices, |_, _, cx| cx.notify()).detach();
        let following = follow_automations(app, Self::read_first, cx);
        let mut pane = Self {
            settings,
            automations,
            choices,
            refused: None,
            give_up_failed: None,
            whole: BTreeSet::new(),
            _following: following,
        };
        pane.read_first(cx);
        pane
    }

    /// Reads the file of the first live Workspace until another is written to,
    /// and redraws.
    fn read_first(&mut self, cx: &mut Context<'_, Self>) {
        let state = self.settings.read(cx);
        let targets = live_targets(state, cx);
        let kept = state
            .workspace()
            .is_some_and(|picked| targets.iter().any(|target| target.id == picked));
        if let Some(first) = targets.first().filter(|_| !kept).map(|target| target.id) {
            self.settings
                .update(cx, |state, cx| state.read_from(Some(first), cx));
        }
        cx.notify();
    }

    /// Everything a render needs.
    fn seen(&self, project: ProjectId, cx: &gpui::App) -> Seen {
        let settings = self.settings.read(cx);
        let automations = self.automations.read(cx);
        let app = settings.app().read(cx);
        let view = settings.view().cloned();
        let target = read_target(settings, cx);
        let machines: Vec<Machine> = app.automation_machines(Some(project));
        let pane_env = app.project_key(project).env;
        let runner = automations
            .runner(cx)
            .unwrap_or_else(|| app.automation_runner(project));
        let repository = app.automation_repository(project);
        let under = line_under(pane_env, &machines, &runner, repository.as_deref());
        let (same_issues, other) = match (&under.line, &repository) {
            (PageLine::SameIssues { other, machine }, Some(key)) => (
                Some(words::line_same_issues(
                    &app.repository_name(key),
                    &app.repository_name(other),
                    machine,
                )),
                app.repository_project(other),
            ),
            _ => (None, None),
        };
        let list = automations.list().cloned();
        let known = automations.of_runner(cx);
        let there = find(runner.env, &machines);
        let runner_here = there.is_some_and(|machine| machine.own);
        let forge_host = there
            .and_then(|machine| machine.checkout.as_ref())
            .and_then(|checkout| checkout.forge_host.clone());
        Seen {
            list,
            view,
            workspace: target,
            runner,
            known,
            waiting: waiting(pane_env, &machines, repository.as_deref()),
            under,
            repository,
            same_issues,
            other,
            at_work: u32::try_from(automations.active_pickups()).unwrap_or(u32::MAX),
            pending: settings.pending() || automations.pending(),
            forge_host,
            runner_here,
        }
    }

    /// Where a removal or a kept block is written.
    fn save_in(seen: &Seen) -> SaveIn {
        seen.workspace
            .as_ref()
            .map_or(SaveIn::New, |target| SaveIn::Workspace(target.id))
    }

    /// Whether the Settings show this page now, and not another one while this
    /// is kept for the visit.
    fn on_screen(&self, cx: &gpui::App) -> bool {
        let settings = self.settings.read(cx);
        let app = settings.app().read(cx);
        matches!(app.view(), View::Settings(route)
            if route.pane == Pane::RepoAutomations
                && project_of(route, app) == settings.project())
    }

    /// Keeps the refusal `why` on the page `pane` to draw; a page that isn't on
    /// screen by then tells it on `window` instead.
    ///
    /// # Arguments
    ///
    /// * `pane` - The page that asked.
    /// * `why` - What was refused, in words; `None` when it went through.
    /// * `window` - The window the page was in.
    /// * `cx` - The context of the task that waited.
    fn refuse(
        pane: &WeakEntity<Self>,
        why: Option<SharedString>,
        window: AnyWindowHandle,
        cx: &mut AsyncApp,
    ) {
        let shown = pane.update(cx, |pane, cx| {
            let shown = pane.on_screen(cx);
            if shown {
                pane.refused.clone_from(&why);
                cx.notify();
            }
            shown
        });
        if !shown.unwrap_or(false)
            && let Some(why) = why
        {
            cx.update(|cx| toast::error(window, why, cx));
        }
    }

    /// Writes `change`, and says why when it is refused.
    ///
    /// # Arguments
    ///
    /// * `change` - The block added, replaced or removed.
    /// * `into` - The Workspace written to.
    /// * `window` - The page's window.
    /// * `cx` - The page's context.
    fn change(
        &mut self,
        change: Change,
        into: SaveIn,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.refused = None;
        let handle = window.window_handle();
        let written = self.settings.update(cx, |settings, cx| {
            settings.save_automation(into, change, Some(handle), cx)
        });
        cx.spawn(async move |this, cx| {
            let why = written.await.err().map(|failed| failed.why);
            Self::refuse(&this, why, handle, cx);
        })
        .detach();
    }

    /// Opens the Add dialog of a `kind`, or the Edit dialog of `editing`.
    fn open_form(
        &mut self,
        kind: Kind,
        editing: Option<AutomationName>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.refused = None;
        cx.notify();
        form::open(
            form::Opened {
                settings: self.settings.clone(),
                automations: self.automations.clone(),
                choices: self.choices.clone(),
                kind,
                editing,
            },
            window,
            cx,
        );
    }

    /// Makes a Workspace with `/factory:adopt` typed in its chat, unsent.
    fn set_up_factory(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let settings = self.settings.read(cx);
        let Some(project) = settings.project() else {
            return;
        };
        let app = settings.app().clone();
        self.refused = None;
        let handle = window.window_handle();
        let message = seed_message(ADOPT, &[]);
        let made = app.update(cx, |app, cx| {
            app.create_workspace_with_draft(project, message, Some(handle), cx)
        });
        cx.spawn(async move |this, cx| {
            let why = made.await.err().map(SharedString::from);
            Self::refuse(&this, why, handle, cx);
        })
        .detach();
        cx.notify();
    }

    /// The Add menu, which sits on the page title's line.
    pub(super) fn add_button(pane: &Entity<Self>, cx: &gpui::App) -> AnyElement {
        let this = pane.downgrade();
        let shown = pane.read(cx);
        let settings = shown.settings.read(cx);
        let automations = shown.automations.read(cx);
        let list = automations.list().filter(|_| settings.project().is_some());
        let file = read_target(settings, cx)
            .and(settings.view())
            .map(|view| &view.automations);
        let adopted = list.is_some_and(|list| adopted(list, file));
        let off = list.is_none() || settings.pending() || automations.pending();
        Button::new("automations-add")
            .probe("automations-add")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label(words::ADD.get())
            .dropdown_caret(true)
            .disabled(off)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let pick =
                    |label: &'static str,
                     run: fn(&mut Self, &mut Window, &mut Context<'_, Self>)| {
                        let this = this.clone();
                        MenuRow::new(label).on_click(move |_, window, cx| {
                            let this = this.clone();
                            window.defer(cx, move |window, cx| {
                                let _gone = this.update(cx, |this, cx| run(this, window, cx));
                            });
                        })
                    };
                let mut items = Menu::new()
                    .row(pick(words::ADD_PICKUP.get(), |this, window, cx| {
                        this.open_form(Kind::Pickup, None, window, cx);
                    }))
                    .row(pick(words::ADD_COMMAND.get(), |this, window, cx| {
                        this.open_form(Kind::Command, None, window, cx);
                    }));
                if !adopted {
                    items = items.row(pick(words::ADD_FACTORY.get(), Self::set_up_factory));
                }
                items.build(menu, window, cx)
            })
            .into_any_element()
    }

    /// The refusals, the notices and the file that can't be read.
    fn alerts(&self, seen: &Seen, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let automations = self.automations.read(cx);
        let mut alerts: Vec<AnyElement> = Vec::new();
        let failures = self
            .refused
            .iter()
            .chain(self.give_up_failed.iter())
            .cloned()
            .chain(
                automations
                    .failure()
                    .map(|failure| failure.to_owned().into()),
            )
            .chain(
                self.settings
                    .read(cx)
                    .failure()
                    .map(|failure| failure.to_owned().into()),
            );
        for failure in failures {
            alerts.push(refused(&failure, cx));
        }
        alerts.extend(automations.changed().map(|changed| {
            alert(
                IconName::TriangleAlert,
                cx.theme().warning,
                automation_words::command_changed_notice(changed.as_str()),
                cx,
            )
        }));
        if let Some(reason) = seen
            .list
            .as_ref()
            .and_then(|list| list.fetch_error.as_deref())
        {
            alerts.push(alert(
                IconName::TriangleAlert,
                cx.theme().warning,
                automation_words::fetch_error(reason),
                cx,
            ));
        }
        alerts.extend(self.unreadable(seen, cx));
        alerts
    }

    /// The file of the Workspace that can't be read, with the button that
    /// opens it.
    fn unreadable(&self, seen: &Seen, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let settings = self.settings.read(cx);
        let view = seen.view.as_ref()?;
        let RepoFile::Unparseable { line, column } = view.file else {
            return None;
        };
        let id = settings.workspace()?;
        let target = live_targets(settings, cx)
            .into_iter()
            .find(|target| target.id == id)?;
        let app = settings.app().clone();
        let open = Button::new("automations-open-unreadable")
            .dense()
            .outline()
            .label(SharedString::from(words::open(&target.name)))
            .on_click(move |_, _, cx| app.update(cx, |app, cx| app.select(id, cx)));
        let said = file_words::unparseable(line, column);
        let body = v_flex()
            .gap_2()
            .child(with_code(&said, cx.theme().foreground, cx))
            .child(h_flex().child(open));
        Some(alert_of(
            IconName::TriangleAlert,
            cx.theme().warning,
            body,
            cx,
        ))
    }

    /// The pickups and commands, or the empty card, or the line that says the
    /// list is being read.
    fn lists(&self, seen: &Seen, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        if seen.list.is_none() {
            let line = h_flex()
                .px_4()
                .py_2()
                .child(note(automation_words::LOADING.get(), cx));
            return vec![group(vec![line.into_any_element()], cx).into_any_element()];
        }
        let rows = seen.rows();
        if rows.is_empty() {
            return vec![self.start(seen, cx)];
        }
        [(true, words::PICKUPS), (false, words::COMMANDS)]
            .into_iter()
            .filter_map(|(pickup, title)| self.section(seen, &rows, pickup, title.get(), cx))
            .collect()
    }
}

impl Render for AutomationsPane {
    /// The page: where it runs, then the pickups and the commands.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(project) = self.settings.read(cx).project() else {
            return v_flex().child(super::empty(file_words::NO_PROJECT.get(), cx));
        };
        let seen = self.seen(project, cx);
        v_flex()
            .gap_6()
            .child(
                v_flex()
                    .gap_3()
                    .children(self.alerts(&seen, cx))
                    .child(Self::runs_on(&seen, cx)),
            )
            .children(self.lists(&seen, cx))
    }
}
