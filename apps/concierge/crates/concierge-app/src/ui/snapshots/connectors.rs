//! The Connectors a machine with a few plugins might have, for Settings'
//! Connectors section, and the lists a Task's header, a Project's dialog
//! and the Automation editor show of them.

use std::fs;
use std::path::Path;

use concierge_client::{
    ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorTool, ConnectorsReport,
    NamedConnectorSetting, TaskListEvent,
};
use concierge_core::{ConnectorKind, ConnectorSetting};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{
    automation_id, automations, headless_app, project_id, projects, runs, show_the_open_task,
    task_id, tasks,
};
use crate::model::automations::tabs::AutomationTab;
use crate::state::app::ListFeed;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::ui::connectors::show_project_connectors;
use crate::ui::main_window::MainWindow;

pub(super) mod ensemblr;

/// A tool: its name, what it does, whether it only reads and whether it
/// can delete.
fn tool(name: &str, description: &str, read_only: bool, destructive: bool) -> ConnectorTool {
    ConnectorTool {
        name: name.to_owned(),
        description: Some(description.to_owned()),
        read_only,
        destructive,
    }
}

/// `count` tools with nothing to say about them.
fn plain_tools(prefix: &str, count: usize) -> Vec<ConnectorTool> {
    (1..=count)
        .map(|n| ConnectorTool {
            name: format!("{prefix}_{n}"),
            description: None,
            read_only: false,
            destructive: false,
        })
        .collect()
}

fn connector(
    name: &str,
    kind: ConnectorKind,
    status: ConnectorStatus,
    location: Option<&str>,
    tools: Vec<ConnectorTool>,
    default: ConnectorSetting,
) -> ConnectorInfo {
    ConnectorInfo {
        name: name.to_owned(),
        kind,
        status,
        error: None,
        location: location.map(str::to_owned),
        tools,
        default,
        inherited: default,
        effective: default,
        seen: 1,
    }
}

/// The defaults: one Connector of each kind, one that didn't start, one
/// that needs signing in, and one turned off.
pub(super) fn report() -> ConnectorsReport {
    let filesystem = connector(
        "filesystem",
        ConnectorKind::ProgramOnThisComputer,
        ConnectorStatus::Connected,
        Some("npx -y @modelcontextprotocol/server-filesystem /home/me/Documents"),
        vec![
            tool(
                "read_text_file",
                "Read the complete contents of a file as text.",
                true,
                false,
            ),
            tool(
                "list_directory",
                "Get a detailed listing of all files and directories in a path.",
                true,
                false,
            ),
            tool(
                "write_file",
                "Create a new file or completely overwrite an existing file with new content.",
                false,
                true,
            ),
            tool(
                "move_file",
                "Move or rename files and directories.",
                false,
                false,
            ),
        ],
        ConnectorSetting::Allowed,
    );
    let n8n = ConnectorInfo {
        error: Some("Error POSTing to endpoint: 502 Bad Gateway".to_owned()),
        ..connector(
            "plugin:hm:n8n-mcp",
            ConnectorKind::OnlineService,
            ConnectorStatus::Failed,
            Some("https://n8n.example.com/mcp"),
            Vec::new(),
            ConnectorSetting::Allowed,
        )
    };
    ConnectorsReport {
        connectors: vec![
            filesystem,
            connector(
                "plugin:hm:mailspring",
                ConnectorKind::AppOnThisComputer,
                ConnectorStatus::Connected,
                Some("http://127.0.0.1:2587/mcp"),
                plain_tools("mail", 22),
                ConnectorSetting::AskFirst,
            ),
            n8n,
            connector(
                "plugin:hm:Paperless",
                ConnectorKind::OnlineService,
                ConnectorStatus::NeedsSignIn,
                Some("https://paperless.example.com/mcp"),
                Vec::new(),
                ConnectorSetting::Allowed,
            ),
            connector(
                "plugin:hm:rea",
                ConnectorKind::ProgramOnThisComputer,
                ConnectorStatus::Connected,
                Some("rea mcp"),
                plain_tools("rea", 140),
                ConnectorSetting::Off,
            ),
            connector(
                "claude.ai Slack",
                ConnectorKind::OnlineService,
                ConnectorStatus::Connected,
                None,
                plain_tools("slack", 12),
                ConnectorSetting::Allowed,
            ),
            connector(
                "Codex GitHub",
                ConnectorKind::OnlineService,
                ConnectorStatus::Connected,
                None,
                plain_tools("github", 91),
                ConnectorSetting::Allowed,
            ),
        ],
        named: Vec::new(),
        others: None,
        ensemblr: None,
    }
}

/// The defaults' report as a scope that says `named` and `others` sees it.
pub(super) fn scoped(
    named: &[(&str, ConnectorSetting)],
    others: Option<ConnectorSetting>,
) -> ConnectorsReport {
    let named: Vec<NamedConnectorSetting> = named
        .iter()
        .map(|(name, setting)| NamedConnectorSetting {
            name: (*name).to_owned(),
            setting: *setting,
        })
        .collect();
    let connectors = report()
        .connectors
        .into_iter()
        .map(|info| {
            let own = named
                .iter()
                .find(|n| n.name == info.name)
                .map(|n| n.setting);
            ConnectorInfo {
                effective: own.or(others).unwrap_or(info.default),
                ..info
            }
        })
        .collect();
    ConnectorsReport {
        connectors,
        named,
        others,
        ensemblr: None,
    }
}

/// What a Task shows.
#[derive(Clone, Copy)]
enum Scene {
    /// The Task header's panel, with mailspring off for this Task.
    Task,
    /// A Project's dialog, with Slack off for its Tasks.
    Project,
    /// The Automation's Connectors tab, limited to two Connectors.
    Automation,
}

impl Scene {
    const fn height(self) -> f32 {
        match self {
            Self::Task | Self::Project => 820.,
            Self::Automation => 1200.,
        }
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
            app.projects_loaded(projects(), cx);
            app.automations_loaded(automations(), cx);
            match scene {
                Scene::Task => app.select(Some(task_id(1)), cx),
                Scene::Automation => {
                    app.runs_loaded(automation_id(1), runs(1), cx);
                    app.show_automation_tab(automation_id(1), AutomationTab::Connectors, cx);
                    app.select_automation(automation_id(1), cx);
                }
                Scene::Project => {}
            }
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(scene.height())), |window, cx| {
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
    match scene {
        Scene::Task => {
            show_the_open_task(&main, &mut cx);
            cx.update(|cx| {
                let view = main.read(cx).task_view().cloned().unwrap();
                let model = view.read(cx).connectors().clone();
                model.update(cx, |model, cx| {
                    let report = scoped(
                        &[
                            ("claude.ai Slack", ConnectorSetting::AskFirst),
                            ("plugin:hm:mailspring", ConnectorSetting::Off),
                        ],
                        None,
                    );
                    model.loaded_report(report, cx);
                });
                view.update(cx, |view, cx| view.set_connectors_open(true, cx));
            });
        }
        Scene::Automation => cx.update(|cx| {
            let view = main.read(cx).automation_view().cloned().unwrap();
            let model = view.read(cx).model().read(cx).connectors().clone();
            model.update(cx, |model, cx| {
                let report = scoped(
                    &[
                        ("filesystem", ConnectorSetting::AskFirst),
                        ("plugin:hm:mailspring", ConnectorSetting::Allowed),
                    ],
                    Some(ConnectorSetting::Off),
                );
                model.loaded_report(report, cx);
            });
        }),
        Scene::Project => {
            let model = cx.update(|cx| {
                let target = Target::Scope(ConnectorScope::Project {
                    project: project_id(1),
                });
                let model = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
                model.update(cx, |model, cx| {
                    let report = scoped(&[("claude.ai Slack", ConnectorSetting::Off)], None);
                    model.loaded_report(report, cx);
                });
                model
            });
            cx.update_window(window.into(), |_, window, cx| {
                show_project_connectors(model, "Taxes 2026".into(), window, cx);
            })
            .unwrap();
        }
    }
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    // The panel lays out against the header it opens from, a frame later.
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_connectors() {
    let directory = super::directory();
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Task, "connectors-task"),
        (Scene::Project, "connectors-project"),
        (Scene::Automation, "connectors-automation"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
