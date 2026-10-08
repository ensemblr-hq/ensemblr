//! Renders the Main window in its main states to PNG files, offscreen on
//! the GPU, for a person to look at. Ignored by default because it needs a
//! GPU; `just ui-snapshots` runs it and writes `target/ui-snapshots/`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_client::{
    Author, ClientError, Entry, EntryId, EntryKind, PermissionPrompt, ProjectInfo, TaskInfo,
    TaskListEvent, TaskState, TaskStatus, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, MachineId, OutputChange, ProjectId, TaskId};
use gpui::{AppContext as _, Entity, HeadlessAppContext, px, size};
use gpui_component::{Theme, ThemeMode};

use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Connected, no Task open.
    Welcome,
    /// A Task mid-turn, waiting for the user to allow a write.
    Task,
    /// The daemon isn't running.
    NoDaemon,
}

fn task_id(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn project_id(n: u8) -> ProjectId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000001{n:02}")
        .parse()
        .unwrap()
}

fn projects() -> Vec<ProjectInfo> {
    vec![
        ProjectInfo {
            id: project_id(1),
            name: "Taxes 2026".to_owned(),
            folders: vec!["/home/me/Documents/Invoices".into()],
        },
        ProjectInfo {
            id: project_id(2),
            name: "Home".to_owned(),
            folders: vec!["/home/me/Documents/Home".into()],
        },
    ]
}

fn task(n: u8, title: &str, status: TaskStatus, last_activity: u64) -> TaskInfo {
    TaskInfo {
        id: task_id(n),
        title: Some(title.to_owned()),
        archived: false,
        project: None,
        folders: Vec::new(),
        access: AccessLevel::FullAccess,
        approval_mode: ApprovalMode::Ask,
        status,
        created: 0,
        last_activity,
    }
}

fn tasks() -> Vec<TaskInfo> {
    vec![
        TaskInfo {
            project: Some(project_id(1)),
            folders: vec!["/home/me/Downloads/Bank statements".into()],
            ..task(
                1,
                "Sort the March invoices",
                TaskStatus::AwaitingApproval,
                50,
            )
        },
        task(2, "Plan the Lisbon trip", TaskStatus::Working, 40),
        task(3, "Summarise the board deck", TaskStatus::Idle, 30),
        TaskInfo {
            project: Some(project_id(1)),
            ..task(6, "Compare the Q1 receipts", TaskStatus::Idle, 25)
        },
        task(4, "Draft the newsletter", TaskStatus::Idle, 20),
        TaskInfo {
            project: Some(project_id(2)),
            ..task(
                5,
                "Rename the photo archive",
                TaskStatus::Failed {
                    message: "claude exited".to_owned(),
                },
                10,
            )
        },
    ]
}

fn entry(sequence: u64, kind: EntryKind) -> Entry {
    Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        at: sequence,
        kind,
    }
}

fn history() -> Vec<Entry> {
    let tool = |sequence, call: &str, tool: &str, input: &str| {
        entry(
            sequence,
            EntryKind::ToolCall {
                call: call.to_owned(),
                tool: tool.to_owned(),
                input: input.to_owned(),
            },
        )
    };
    let result = |sequence, call: &str, output: &str| {
        entry(
            sequence,
            EntryKind::ToolResult {
                call: call.to_owned(),
                output: output.to_owned(),
                failed: false,
            },
        )
    };
    vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: "Sort the March invoices into one summary I can send to my accountant."
                    .to_owned(),
            },
        ),
        tool(2, "c1", "Bash", r#"{"command": "ls ~/Documents/Invoices/2026-03"}"#),
        result(3, "c1", "acme.pdf\nfigma.pdf\nhetzner.pdf\nlinear.pdf"),
        tool(4, "c2", "Read", r#"{"file_path": "/home/me/Documents/Invoices/2026-03/acme.pdf"}"#),
        result(5, "c2", "Invoice 2026-031 · ACME GmbH · EUR 1,240.00"),
        entry(
            6,
            EntryKind::Message {
                author: Author::Claude,
                text: "I found **four invoices** for March:\n\n| Vendor | Amount |\n| --- | ---: |\n| ACME GmbH | €1,240.00 |\n| Figma | €45.00 |\n| Hetzner | €38.12 |\n| Linear | €96.00 |\n\nI'll put them in `march-summary.md` next to the PDFs."
                    .to_owned(),
            },
        ),
        entry(
            7,
            EntryKind::Output {
                path: "/home/me/Documents/Invoices/2026-03/totals.csv".into(),
                change: OutputChange::Created,
            },
        ),
        tool(
            8,
            "c3",
            "Write",
            r#"{"file_path": "/home/me/Documents/Invoices/2026-03/march-summary.md"}"#,
        ),
    ]
}

fn prompt() -> PermissionPrompt {
    PermissionPrompt {
        request: "perm-1".to_owned(),
        tool: "Write".to_owned(),
        display_name: Some("Write".to_owned()),
        description: Some("Create march-summary.md in Invoices/2026-03".to_owned()),
        input: "{\n  \"file_path\": \"/home/me/Documents/Invoices/2026-03/march-summary.md\",\n  \"content\": \"# March invoices\\n\\nTotal: €1,419.12\"\n}".to_owned(),
        reason: None,
        blocked_path: None,
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let text_system = gpui::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(gpui::assets::Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(gpui_component::init);
    let app: Entity<AppState> = cx.update(|cx| cx.new(|_| AppState::new(io)));
    cx.update(|cx| {
        app.update(cx, |app, cx| match scene {
            Scene::NoDaemon => app.receive(
                ListFeed::Failed(ClientError::Unreachable {
                    socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
                    source: io::Error::from(io::ErrorKind::ConnectionRefused),
                }),
                cx,
            ),
            Scene::Welcome | Scene::Task => {
                app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
                app.projects_loaded(projects(), cx);
                if matches!(scene, Scene::Task) {
                    app.select(Some(task_id(1)), cx);
                }
            }
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(820.)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main = main.unwrap();
    cx.update(|cx| Theme::change(mode, None, cx));
    if matches!(scene, Scene::Task) {
        cx.update(|cx| {
            let model = main
                .read(cx)
                .task_view()
                .map(|view| view.read(cx).model().clone())
                .unwrap();
            model.update(cx, |model, cx| {
                model.receive(
                    TaskFeed::Attached {
                        history: history(),
                        state: Box::new(TaskState {
                            task: tasks().remove(0),
                            last_entry: None,
                            partial: None,
                            prompts: vec![prompt()],
                        }),
                    },
                    cx,
                );
                model.receive(
                    TaskFeed::Update(Update::Text {
                        delta: "While you look at that, I'll check the".to_owned(),
                    }),
                    cx,
                );
            });
        });
    }
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_main_window() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Welcome, "welcome"),
        (Scene::Task, "task"),
        (Scene::NoDaemon, "no-daemon"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
