//! The Project screen of "Taxes 2026" in the Main window, one scene per
//! tab: its Tasks, the Outputs they made, its Folders, its Automations,
//! and its Instructions with Memory and Connectors.

use std::path::Path;

use concierge_client::{
    InstructionsPreview, MemoryFile, ProjectMemory, ProjectOutput, TaskInfo, TaskListEvent,
    TaskStatus,
};
use concierge_core::{ConnectorSetting, OutputChange};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::connectors::scoped;
use super::{HOUR, automations, headless_app, project_id, projects, task, task_id, tasks};
use crate::model::projects::screen::ProjectTab;
use crate::state::app::ListFeed;
use crate::state::now_ms;
use crate::ui::main_window::MainWindow;

/// As tall as the Main window's other scenes.
const HEIGHT: f32 = 820.;

/// What the Instructions say, in the preview.
const INSTRUCTIONS: &str = "# Taxes 2026\n\nThis Project is for my 2026 tax return in \
Switzerland, canton of Zurich.\n\n- Keep amounts in CHF, with two decimals.\n- Name files \
`YYYY-MM vendor.pdf`.\n- Never delete a receipt: move doubtful ones to `Unsorted`.\n\nAsk \
before filling in anything on the tax portal.";

/// The Project's Tasks: the sidebar's two, and one more, archived, each
/// last active a while ago, so the list reads its times sensibly.
fn project_tasks() -> Vec<TaskInfo> {
    let now = now_ms();
    let mut all: Vec<TaskInfo> = tasks()
        .into_iter()
        .map(|task| TaskInfo {
            last_activity: now - task.last_activity * 60 * 1000,
            ..task
        })
        .collect();
    all.push(TaskInfo {
        project: Some(project_id(1)),
        archived: true,
        ..task(
            7,
            "Collect the 2025 donation receipts",
            TaskStatus::Idle,
            now - 9 * 24 * HOUR,
        )
    });
    all
}

fn outputs() -> Vec<ProjectOutput> {
    let now = now_ms();
    let output = |task: u8, path: &str, change, ago: u64| ProjectOutput {
        task: task_id(task),
        path: path.into(),
        change,
        modified: Some(now - ago),
        elsewhere: None,
    };
    vec![
        output(
            1,
            "/home/me/Documents/Invoices/2026-03/totals.csv",
            OutputChange::Created,
            12 * 60 * 1000,
        ),
        output(
            1,
            "/home/me/Documents/Invoices/2026-03/summary.pdf",
            OutputChange::Created,
            HOUR,
        ),
        output(
            6,
            "/home/me/Documents/Invoices/receipts-q1.xlsx",
            OutputChange::Changed,
            26 * HOUR,
        ),
        output(
            6,
            "/home/me/Documents/Invoices/Unsorted/notes.md",
            OutputChange::Created,
            3 * 24 * HOUR,
        ),
    ]
}

fn memory() -> ProjectMemory {
    let directory = "/home/me/.claude/projects/-home-me--local-share-concierge-projects-p/memory";
    let file = |name: &str, description: Option<&str>| MemoryFile {
        path: format!("{directory}/{name}").into(),
        description: description.map(str::to_owned),
        modified: None,
    };
    ProjectMemory {
        directory: directory.into(),
        files: vec![
            file("MEMORY.md", None),
            file(
                "canton-deductions.md",
                Some("Which deductions Zurich allows and the 2026 limits"),
            ),
            file(
                "receipt_naming.md",
                Some("How receipts are named and where doubtful ones go"),
            ),
        ],
    }
}

fn render(tab: ProjectTab, mode: ThemeMode, path: &Path) {
    open(tab, mode).shoot(path);
}

/// The Taxes Project open on `tab`, with its Outputs, Instructions, Memory
/// and Connectors in.
pub(super) fn open(tab: ProjectTab, mode: ThemeMode) -> super::surfaces::Opened {
    let (mut cx, app, runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(project_tasks())),
                cx,
            );
            app.projects_loaded(projects(), cx);
            app.automations_loaded(automations(), cx);
            app.select_project(project_id(1), cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(HEIGHT)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    cx.update(|cx| {
        let view = main.read(cx).project_view().cloned().unwrap();
        let model = view.read(cx).model().clone();
        model.update(cx, |model, cx| {
            model.loaded(
                outputs(),
                InstructionsPreview {
                    text: INSTRUCTIONS.to_owned(),
                    truncated: false,
                },
                memory(),
                cx,
            );
            model.set_show_archived(tab == ProjectTab::Tasks, cx);
            let connectors = model.connectors().clone();
            connectors.update(cx, |connectors, cx| {
                connectors.loaded_report(
                    scoped(&[("claude.ai Slack", ConnectorSetting::Off)], None),
                    cx,
                );
            });
        });
        view.update(cx, |view, cx| view.show_tab(tab, cx));
    });
    super::surfaces::Opened::new(cx, app, main, window.into(), runtime)
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_project_screen() {
    // The Ensemblr tab needs Ensemblr to have run; `ensemblr_links` shoots it.
    let names: Vec<(ProjectTab, String)> = ProjectTab::ALL
        .into_iter()
        .filter(|tab| *tab != ProjectTab::Ensemblr)
        .map(|tab| (tab, format!("project-{}", tab.label().to_lowercase())))
        .collect();
    let scenes: Vec<(ProjectTab, &str)> = names
        .iter()
        .map(|(tab, name)| (*tab, name.as_str()))
        .collect();
    super::render_scenes(&scenes, render);
}
