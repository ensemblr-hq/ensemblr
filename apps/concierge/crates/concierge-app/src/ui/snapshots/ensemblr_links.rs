//! The Ensemblr Projects a Project or a Task links through the Ensemblr
//! Bridge: the Project screen's section while Ensemblr runs, with a link
//! this computer lacks; the same while Ensemblr isn't running; the section
//! while Ensemblr has no Projects; and the composer's Ensemblr Bridge menu
//! with the Task's Project's link locked beside its own, with no link at
//! all, over a long list with its search and with one both link; and the
//! line above the Composer while Ensemblr waits for the user to confirm.

use super::open_main_window;
use std::path::Path;

use concierge_client::{
    ConnectorInfo, ConnectorStatus, ConnectorsReport, EnsemblrBridge, EnsemblrProjectInfo,
    EnsemblrState, ProjectInfo, TaskInfo, TaskListEvent,
};
use concierge_core::{ConnectorKind, ConnectorSetting, ENSEMBLR_CONNECTOR, TaskId};
use gpui::{AnyWindowHandle, App, Entity, HeadlessAppContext, Keystroke, px, size};
use gpui_component::ThemeMode;

use super::connectors::report;
use super::{automations, headless_app, project_id, projects, show_the_open_task, task_id, tasks};
use crate::model::projects::screen::ProjectTab;
use crate::state::app::ListFeed;
use crate::state::connectors::ConnectorsModel;
use crate::state::ensemblr_links::EnsemblrLinksModel;
use crate::ui::composer::bridge::BridgeButton;

/// As tall as the Main window's other scenes.
const HEIGHT: f32 = 820.;

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// The Project's section: Website and Old docs linked, Old docs gone
    /// from this computer, API and Mobile app to pick.
    Project,
    /// The same links while Ensemblr isn't running.
    ProjectNotRunning,
    /// Ensemblr runs and has no Projects; nothing is linked.
    ProjectEmpty,
    /// The composer's Ensemblr Bridge menu: its Project links Website, the
    /// Task API, and the e is lit.
    Task,
    /// The menu with nothing linked anywhere, the e dim.
    TaskUnlinked,
    /// The menu over a long list of Ensemblr Projects, with its search.
    TaskMany,
    /// The menu where the Project and the Task both link one long-named
    /// Ensemblr Project, at the window's least size.
    TaskBothNarrow,
    /// The same in a wide window.
    TaskBothWide,
    /// Both link one this computer lacks.
    TaskBothMissing,
    /// A missing, long named, doubly linked Project in the smallest window.
    TaskBothMissingNarrow,
    /// The doubly linked chip's remove button, focused from the keyboard.
    TaskBothFocused,
    /// The same once the Task's own link is removed.
    TaskBothRemoved,
    /// The menu shut while Ensemblr waits for the user to confirm.
    TaskConfirming,
    /// The same Task with nothing waiting, to compare against.
    TaskClosed,
}

/// Tab presses that reach the doubly linked chip's remove button.
const TABS_TO_REMOVE: usize = 3;

impl Scene {
    const fn is_task(self) -> bool {
        !matches!(
            self,
            Self::Project | Self::ProjectNotRunning | Self::ProjectEmpty
        )
    }

    /// Returns whether the Bridge menu is open in this scene.
    const fn opens_menu(self) -> bool {
        self.is_task() && !matches!(self, Self::TaskConfirming | Self::TaskClosed)
    }

    /// Returns the window's size in this scene.
    fn window(self) -> (f32, f32) {
        match self {
            Self::TaskBothNarrow | Self::TaskBothMissingNarrow => crate::app::MIN_SIZE,
            Self::TaskBothWide => (1920., 1080.),
            _ => (1280., HEIGHT),
        }
    }

    fn state(self) -> EnsemblrState {
        match self {
            Self::ProjectNotRunning => EnsemblrState::NotRunning,
            _ => EnsemblrState::Running,
        }
    }

    /// The Project's links, then the Task's.
    fn links(self) -> (Vec<EnsemblrProjectInfo>, Vec<EnsemblrProjectInfo>) {
        match self {
            Self::Project | Self::ProjectNotRunning => (vec![website(), old_docs()], Vec::new()),
            Self::Task | Self::TaskMany | Self::TaskConfirming | Self::TaskClosed => {
                (vec![website()], vec![api()])
            }
            Self::TaskBothNarrow | Self::TaskBothWide | Self::TaskBothFocused => {
                (vec![long_named()], vec![long_named(), api()])
            }
            Self::TaskBothMissing => (vec![old_docs()], vec![old_docs()]),
            Self::TaskBothMissingNarrow => (vec![long_named()], vec![long_named()]),
            Self::TaskBothRemoved => (vec![long_named()], vec![api()]),
            Self::ProjectEmpty | Self::TaskUnlinked => (Vec::new(), Vec::new()),
        }
    }

    /// What Ensemblr lists on this computer, once read.
    fn listed(self) -> Option<Vec<EnsemblrProjectInfo>> {
        match self {
            Self::ProjectNotRunning => None,
            Self::ProjectEmpty => Some(Vec::new()),
            Self::Project
            | Self::Task
            | Self::TaskUnlinked
            | Self::TaskBothMissing
            | Self::TaskBothMissingNarrow
            | Self::TaskConfirming
            | Self::TaskClosed => Some(vec![website(), api(), mobile()]),
            Self::TaskBothNarrow
            | Self::TaskBothWide
            | Self::TaskBothFocused
            | Self::TaskBothRemoved => Some(vec![long_named(), api(), mobile()]),
            Self::TaskMany => Some(many()),
        }
    }
}
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn info(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: None,
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

fn website() -> EnsemblrProjectInfo {
    info("0190f0e2-6c1e-7b1a-9f00-00000000e001", "Website")
}

fn api() -> EnsemblrProjectInfo {
    info("0190f0e2-6c1e-7b1a-9f00-00000000e002", "API")
}

/// An Ensemblr Project whose name doesn't fit its chip.
///
/// Returns the fixture.
fn long_named() -> EnsemblrProjectInfo {
    info(
        "0190f0e2-6c1e-7b1a-9f00-00000000e005",
        "Customer portal and billing website redesign for the spring launch",
    )
}

fn mobile() -> EnsemblrProjectInfo {
    info("0190f0e2-6c1e-7b1a-9f00-00000000e003", "Mobile app")
}

/// Website and API, then a dozen more: enough for the menu's search.
fn many() -> Vec<EnsemblrProjectInfo> {
    let more = [
        "Billing",
        "Brand site",
        "CLI",
        "Data pipeline",
        "Design system",
        "Docs",
        "Infra",
        "iOS app",
        "Marketing",
        "Mobile app",
        "Search",
        "Status page",
    ];
    let more = more.iter().enumerate().map(|(index, name)| {
        info(
            &format!("0190f0e2-6c1e-7b1a-9f00-00000000f{index:03}"),
            name,
        )
    });
    [website(), api()].into_iter().chain(more).collect()
}

fn old_docs() -> EnsemblrProjectInfo {
    info("0190f0e2-6c1e-7b1a-9f00-00000000e004", "Old docs")
}

/// The Ensemblr Bridge's row, allowed by the Project, as `state` has it.
fn bridge_row(state: &EnsemblrState) -> ConnectorInfo {
    ConnectorInfo {
        name: ENSEMBLR_CONNECTOR.to_owned(),
        kind: ConnectorKind::AppOnThisComputer,
        status: if *state == EnsemblrState::Running {
            ConnectorStatus::Connected
        } else {
            ConnectorStatus::Failed
        },
        error: None,
        location: None,
        tools: Vec::new(),
        default: ConnectorSetting::Off,
        inherited: ConnectorSetting::Allowed,
        effective: ConnectorSetting::Allowed,
        seen: 1,
    }
}

/// The scope's Connectors: the Bridge's row and two of the sample ones,
/// short enough that what follows shows.
fn scope_report(state: &EnsemblrState) -> ConnectorsReport {
    let sample = report();
    let kept = sample
        .connectors
        .into_iter()
        .filter(|info| info.name == "claude.ai Slack" || info.name == "filesystem");
    ConnectorsReport {
        connectors: std::iter::once(bridge_row(state)).chain(kept).collect(),
        named: Vec::new(),
        others: None,
        ensemblr: None,
    }
}

/// The defaults' report, which says how the Bridge is: Ensemblr in `state`, the
/// `confirming` Tasks waiting for the user to confirm.
fn bridge_report(state: EnsemblrState, confirming: Vec<TaskId>) -> ConnectorsReport {
    ConnectorsReport {
        connectors: Vec::new(),
        named: Vec::new(),
        others: None,
        ensemblr: Some(EnsemblrBridge {
            state,
            task: None,
            task_off: false,
            confirming_tasks: confirming,
        }),
    }
}

/// `all`, its first item changed by `change`.
fn with_first<T>(mut all: Vec<T>, change: impl FnOnce(&mut T)) -> Vec<T> {
    if let Some(first) = all.first_mut() {
        change(first);
    }
    all
}

/// The sample Projects, the first linking `links`.
fn linked_projects(links: Vec<EnsemblrProjectInfo>) -> Vec<ProjectInfo> {
    with_first(projects(), |first| first.ensemblr_projects = links)
}

/// The sample Tasks, the first, in the first Project, linking `links`.
fn linked_tasks(links: Vec<EnsemblrProjectInfo>) -> Vec<TaskInfo> {
    with_first(tasks(), |first| first.ensemblr_projects = links)
}

/// Fills `links` and the scope's `connectors` as `scene` has them.
fn fill(
    scene: Scene,
    connectors: &Entity<ConnectorsModel>,
    links: &Entity<EnsemblrLinksModel>,
    cx: &mut App,
) {
    connectors.update(cx, |model, cx| {
        model.loaded_report(scope_report(&scene.state()), cx);
    });
    let bridge = links.read(cx).bridge().clone();
    bridge.update(cx, |model, cx| {
        let confirming = match scene {
            Scene::TaskConfirming => vec![task_id(1)],
            _ => Vec::new(),
        };
        model.loaded_report(bridge_report(scene.state(), confirming), cx);
    });
    if let Some(listed) = scene.listed() {
        links.update(cx, |model, cx| model.listed_loaded(listed, cx));
    }
}

/// Writes `scene`'s window in `mode`'s theme to `path`. The Task's panel draws
/// a frame later than it opens: it lays out against the header it opens from.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let (project_links, task_links) = scene.links();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(linked_tasks(task_links))),
                cx,
            );
            app.projects_loaded(linked_projects(project_links), cx);
            app.automations_loaded(automations(), cx);
            if scene.is_task() {
                app.select(Some(task_id(1)), cx);
            } else {
                app.show_project_tab(project_id(1), ProjectTab::Ensemblr);
                app.select_project(project_id(1), cx);
            }
        });
    });
    let (width, height) = scene.window();
    let (main, window) = open_main_window(&mut cx, &app, size(px(width), px(height)), mode);
    if scene.is_task() {
        show_the_open_task(&main, &mut cx);
        cx.update(|cx| {
            let view = main.read(cx).task_view().cloned().unwrap();
            let connectors = view.read(cx).connectors().clone();
            let bridge = view.read(cx).composer().read(cx).bridge().clone();
            let links = bridge.read(cx).links().clone();
            fill(scene, &connectors, &links, cx);
            if scene.opens_menu() {
                bridge.update(cx, BridgeButton::show_menu);
            }
        });
    } else {
        cx.update(|cx| {
            let view = main.read(cx).project_view().cloned().unwrap();
            let connectors = view.read(cx).model().read(cx).connectors().clone();
            let links = view.read(cx).ensemblr_links().clone();
            fill(scene, &connectors, &links, cx);
        });
    }
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    if matches!(scene, Scene::TaskBothFocused) {
        focus_the_remove_button(window, &mut cx);
    }
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// Walks the keyboard in `window` to the doubly linked chip's remove button
/// through `cx`, as the user would.
fn focus_the_remove_button(window: AnyWindowHandle, cx: &mut HeadlessAppContext) {
    cx.update(crate::ui::keyboard::bind_keys);
    cx.run_until_parked();
    for _ in 0..TABS_TO_REMOVE {
        cx.update_window(window, |_, window, cx| {
            if window.focused(cx).is_none() {
                window.focus_next(cx);
            }
            window.dispatch_keystroke(Keystroke::parse("tab").unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_ensemblr_links() {
    super::render_scenes(
        &[
            (Scene::Project, "ensemblr-links-project"),
            (
                Scene::ProjectNotRunning,
                "ensemblr-links-project-not-running",
            ),
            (Scene::ProjectEmpty, "ensemblr-links-project-empty"),
            (Scene::Task, "ensemblr-links-task"),
            (Scene::TaskUnlinked, "ensemblr-links-task-unlinked"),
            (Scene::TaskMany, "ensemblr-links-task-many"),
            (Scene::TaskBothNarrow, "ensemblr-links-task-both-narrow"),
            (Scene::TaskBothWide, "ensemblr-links-task-both-wide"),
            (Scene::TaskBothMissing, "ensemblr-links-task-both-missing"),
            (
                Scene::TaskBothMissingNarrow,
                "ensemblr-links-task-both-missing-narrow",
            ),
            (Scene::TaskBothFocused, "ensemblr-links-task-both-focused"),
            (Scene::TaskBothRemoved, "ensemblr-links-task-both-removed"),
            (Scene::TaskConfirming, "ensemblr-links-task-confirming"),
            (Scene::TaskClosed, "ensemblr-links-task-closed"),
        ],
        render,
    );
}
