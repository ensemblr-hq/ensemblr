//! Renders the Main window (with its Automation list and an Automation's
//! Prompt, Settings and Runs tabs, the composer's popups and dictation, and Claude's Questions),
//! the Quick panel, the Share picker, the Access level and Grant menus,
//! Computer use's consent prompt and overlay, Settings on each of its
//! sections, the Connectors a Task, a Project and an Automation get, the
//! open Task in narrow windows, and the Setup screen in their main states to PNG files,
//! offscreen on the GPU, for a person to look at. Ignored by default because
//! it needs a GPU; `just ui-snapshots` runs it and writes
//! `target/ui-snapshots/`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_client::{
    Author, AutomationInfo, AutomationSpec, ClientError, ComputerUseState, ConsentRequest, Entry,
    EntryId, EntryKind, GrantAvailability, GrantStatus, OverlayInfo, PermissionPrompt, ProjectInfo,
    RunCause, RunInfo, RunOutcome, RunState, TaskInfo, TaskListEvent, TaskState, TaskStatus,
    TriggerSpec, Update, WebhookInfo,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, Grant, MachineId, OutputChange, ProjectId, TaskId,
};
use gpui::{
    AppContext as _, Context, Entity, HeadlessAppContext, IntoElement, Render, Window, px, size,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{Theme, ThemeMode};

use crate::model::automations::tabs::AutomationTab;
use crate::model::grants::{
    ACCESS_CHANGE_NOTE, GRANT_CHANGE_NOTE, GrantStatuses, access_items, grant_items,
    hold_back_grants, hold_back_levels,
};
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::computer_use::{ComputerUseHost, HostFeed};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::access::{access_menu, grant_menu, preview};
use crate::ui::computer_use::{
    ComputerUseOverlay, ConsentPrompt, OVERLAY_HEIGHT, OVERLAY_WIDTH, PROMPT_HEIGHT, PROMPT_WIDTH,
};
use crate::ui::main_window::{MainWindow, confirm_delete_task};
use crate::ui::parts::now_ms;
use crate::ui::quick_panel::{
    ATTACHMENTS_HEIGHT, COMPACT_HEIGHT, EXPANDED_HEIGHT, QuickPanel, WIDTH,
};

mod automation;
mod composer;
mod connectors;
mod files;
mod hotkeys;
mod narrow;
mod project;
mod questions;
mod settings;
mod setup;
mod share;
mod storage;
mod subagents;
mod tables;
mod timeline;

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Connected, no Task open.
    Welcome,
    /// Connected, no Task open, a pinned Task being renamed in the sidebar.
    Renaming,
    /// Connected, no Task open, asking whether to delete a Task.
    Deleting,
    /// A Task mid-turn, waiting for the user to allow a write.
    Task,
    /// The same Task with the sidebar and its Outputs panel hidden.
    TaskCollapsed,
    /// The daemon isn't running.
    NoDaemon,
    /// A schedule Automation open on its long prompt.
    AutomationPrompt,
    /// The same Automation on its Settings tab.
    AutomationSettings,
    /// The same Automation on its Run history.
    AutomationRuns,
    /// A webhook Automation on its Settings tab, with its URL and secret.
    AutomationWebhook,
    /// A turned-off Automation open on its prompt.
    AutomationDisabled,
}

impl Scene {
    /// The Automation the scene opens, by number, and the tab it shows.
    const fn automation(self) -> Option<(u8, AutomationTab)> {
        match self {
            Self::AutomationPrompt => Some((1, AutomationTab::Prompt)),
            Self::AutomationSettings => Some((1, AutomationTab::Settings)),
            Self::AutomationRuns => Some((1, AutomationTab::Runs)),
            Self::AutomationWebhook => Some((3, AutomationTab::Settings)),
            Self::AutomationDisabled => Some((5, AutomationTab::Prompt)),
            Self::Welcome
            | Self::Renaming
            | Self::Deleting
            | Self::Task
            | Self::TaskCollapsed
            | Self::NoDaemon => None,
        }
    }
}

/// How tall the Main window is in every scene.
const HEIGHT: f32 = 820.;

/// A prompt as long as real ones get, in sections.
const TRIAGE_PROMPT: &str = "# Weekly receipts

Sort the new receipts into one summary I can send to my accountant.

## Step 1: find the new ones

Look in the Folder for PDFs and photos added since the last Run. Skip anything in `archive/`.

## Step 2: read each one

For each receipt, note the date, the shop, the total and the VAT. A photo that is too blurry to read goes on a list for me.

## Step 3: sort

Group them by month, then by category: **travel**, **office**, **software**, **other**.

## Step 4: check

- Totals that don't add up
- The same receipt twice
- Anything over CHF 500

## Step 5: write the summary

One table per month, with a total under each.

## Step 6: file

Move each receipt into `archive/<year>-<month>/`.

## Step 7: report

Three lines: how many receipts, the grand total, and what needs my attention.";

fn automation_id(n: u8) -> AutomationId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000002{n:02}")
        .parse()
        .unwrap()
}

fn automation(n: u8, name: &str, trigger: TriggerSpec) -> AutomationInfo {
    AutomationInfo {
        id: automation_id(n),
        slug: concierge_core::Slug::of(name).to_string(),
        spec: AutomationSpec {
            name: name.to_owned(),
            prompt: "Go through the new files and write a one-page summary of what changed. \
                     Flag anything that looks unusual."
                .to_owned(),
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger,
        },
        home_machine: MACHINE.parse::<MachineId>().unwrap(),
        enabled: true,
        armed: true,
        problem: None,
        next_run: None,
        last_run: None,
        webhook: None,
    }
}

const HOUR: u64 = 60 * 60 * 1000;

fn automations() -> Vec<AutomationInfo> {
    let now = now_ms();
    let mut receipts = automation(
        1,
        "Weekly receipts",
        TriggerSpec::Schedule {
            cron: "0 9 * * MON".to_owned(),
        },
    );
    receipts.spec.project = Some(project_id(1));
    receipts.spec.folders = vec!["/home/me/Documents/Receipts".into()];
    receipts.spec.prompt = TRIAGE_PROMPT.to_owned();
    receipts.next_run = Some(now + 51 * HOUR);
    receipts.last_run = Some(now - 5 * 60 * 1000);
    let mut inbox = automation(
        2,
        "Inbox watcher",
        TriggerSpec::WatchedFolder {
            path: "/home/me/Downloads/Inbox".into(),
        },
    );
    inbox.last_run = Some(now - 26 * HOUR);
    let mut digest = automation(3, "Standup digest", TriggerSpec::LocalWebhook);
    digest.webhook = Some(WebhookInfo {
        url: "http://127.0.0.1:47831/hooks/0190f0e2-6c1e-7b1a-9f00-000000000203".to_owned(),
        secret: "k3Rm0vQ9c2YtXb7LwHnE5sZaPdFuJ8gA".to_owned(),
    });
    digest.last_run = Some(now - 3 * HOUR);
    let mut brief = automation(4, "Morning brief", TriggerSpec::LoginOrWake);
    brief.armed = false;
    brief.problem = Some("Concierge can't see wake-ups: logind isn't answering.".to_owned());
    let mut backup = automation(5, "Backup check", TriggerSpec::TerminalCommand);
    backup.spec.project = Some(project_id(2));
    backup.enabled = false;
    backup.armed = false;
    vec![receipts, inbox, digest, brief, backup]
}

fn run(
    n: u8,
    automation: u8,
    task: u8,
    ago: u64,
    cause: RunCause,
    outcome: Option<RunOutcome>,
) -> RunInfo {
    RunInfo {
        id: format!("0190f0e2-6c1e-7b1a-9f00-0000000003{n:02}")
            .parse()
            .unwrap(),
        automation: automation_id(automation),
        task: task_id(task),
        cause,
        started: now_ms() - ago,
        title: None,
        task_deleted: false,
        status: TaskStatus::Idle,
        outcome,
        state: RunState::resolve(outcome, &TaskStatus::Idle, false),
    }
}

fn runs(automation: u8) -> Vec<RunInfo> {
    match automation {
        1 => vec![
            run(1, 1, 2, 5 * 60 * 1000, RunCause::Schedule, None),
            run(
                2,
                1,
                3,
                7 * 24 * HOUR,
                RunCause::Schedule,
                Some(RunOutcome::Completed),
            ),
            run(
                3,
                1,
                4,
                8 * 24 * HOUR,
                RunCause::RunNow,
                Some(RunOutcome::Failed),
            ),
            run(
                4,
                1,
                6,
                14 * 24 * HOUR,
                RunCause::Schedule,
                Some(RunOutcome::Interrupted),
            ),
            run(5, 1, 1, 15 * 24 * HOUR, RunCause::Schedule, None),
        ],
        3 => vec![
            run(
                6,
                3,
                3,
                3 * HOUR,
                RunCause::LocalWebhook,
                Some(RunOutcome::Completed),
            ),
            run(
                7,
                3,
                4,
                27 * HOUR,
                RunCause::LocalWebhook,
                Some(RunOutcome::Completed),
            ),
        ],
        _ => Vec::new(),
    }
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
        pinned: None,
        project: None,
        folders: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        status,
        created: 0,
        last_activity,
        place: i64::try_from(last_activity).unwrap_or(i64::MAX),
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
        TaskInfo {
            pinned: Some(0),
            ..task(3, "Summarise the board deck", TaskStatus::Idle, 30)
        },
        TaskInfo {
            project: Some(project_id(1)),
            pinned: Some(10),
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
        // A minute ago and on, so the working row's clock reads sensibly.
        at: now_ms() - 60_000 + sequence * 1_000,
        kind,
        subagent: None,
    }
}

/// The Task's history. Its Output is written under the temporary
/// directory, so the Task view finds it there and lists it.
fn history() -> Vec<Entry> {
    let invoices = std::env::temp_dir().join("concierge-ui-snapshots/Invoices/2026-03");
    let totals = invoices.join("totals.csv");
    fs::create_dir_all(&invoices).unwrap();
    fs::write(&totals, "vendor,amount\nACME GmbH,1240.00\n").unwrap();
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
                refused: false,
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
                attachments: Vec::new(),
                mentions: Vec::new(),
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
                attachments: Vec::new(),
                mentions: Vec::new(),
            },
        ),
        entry(
            7,
            EntryKind::Output {
                path: totals,
                change: OutputChange::Created,
                work_file: false,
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
        Arc::new(crate::ui::assets::Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(crate::ui::theme::init);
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
            Scene::Welcome
            | Scene::Renaming
            | Scene::Deleting
            | Scene::Task
            | Scene::TaskCollapsed
            | Scene::AutomationPrompt
            | Scene::AutomationSettings
            | Scene::AutomationRuns
            | Scene::AutomationWebhook
            | Scene::AutomationDisabled => {
                app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
                app.projects_loaded(projects(), cx);
                app.automations_loaded(automations(), cx);
                match scene {
                    Scene::Task => app.select(Some(task_id(1)), cx),
                    Scene::TaskCollapsed => {
                        app.select(Some(task_id(1)), cx);
                        app.toggle_sidebar(cx);
                        app.toggle_outputs(task_id(1), cx);
                    }
                    Scene::AutomationPrompt
                    | Scene::AutomationSettings
                    | Scene::AutomationRuns
                    | Scene::AutomationWebhook
                    | Scene::AutomationDisabled => {
                        if let Some((open, tab)) = scene.automation() {
                            app.runs_loaded(automation_id(open), runs(open), cx);
                            app.show_automation_tab(automation_id(open), tab, cx);
                            app.select_automation(automation_id(open), cx);
                        }
                    }
                    Scene::Welcome | Scene::Renaming | Scene::Deleting | Scene::NoDaemon => {}
                }
            }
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
    let main = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    if matches!(scene, Scene::Renaming) {
        cx.update_window(window.into(), |_, window, cx| {
            main.update(cx, |main, cx| main.start_renaming(task_id(3), window, cx));
        })
        .unwrap();
    }
    if matches!(scene, Scene::Task | Scene::TaskCollapsed) {
        show_the_open_task(&main, &mut cx);
    }
    if matches!(scene, Scene::Deleting) {
        cx.update_window(window.into(), |_, window, cx| {
            confirm_delete_task(
                "Delete “Plan the Lisbon trip”?".into(),
                Some(storage::lisbon_deletion()),
                None,
                |_, _| {},
                window,
                cx,
            );
        })
        .unwrap();
    }
    // A headless window draws again only when a view it shows notifies, so
    // a scene that changes nothing after the theme keeps its first, light
    // frame without this.
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

/// Fills the open Task's view: its history, a waiting write and the answer
/// Claude is writing.
fn show_the_open_task(main: &Entity<MainWindow>, cx: &mut HeadlessAppContext) {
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
                        questions: Vec::new(),
                        options: concierge_client::ClaudeOptions::default(),
                        context_window: None,
                        subagents: Vec::new(),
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

/// What the Quick panel shows.
#[derive(Clone, Copy)]
enum Panel {
    /// Just opened: the box.
    Idle,
    /// A pasted picture and a dropped file waiting for the question.
    Attaching,
    /// Claude answering, and asking to write a file.
    Answering,
}

fn quick_history() -> Vec<Entry> {
    vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: "What do I owe for March?".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
            },
        ),
        entry(
            2,
            EntryKind::ToolCall {
                call: "c1".to_owned(),
                tool: "Bash".to_owned(),
                input: r#"{"command": "ls ~/Documents/Invoices/2026-03"}"#.to_owned(),
            },
        ),
        entry(
            3,
            EntryKind::Message {
                author: Author::Claude,
                text: "Four invoices came in for March, **€1,419.12** in all. ACME GmbH is the \
                       big one at €1,240.00."
                    .to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
            },
        ),
    ]
}

fn render_quick_panel(scene: Panel, mode: ThemeMode, path: &Path) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let text_system = gpui::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(crate::ui::assets::Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(crate::ui::theme::init);
    let app: Entity<AppState> = cx.update(|cx| cx.new(|_| AppState::new(io)));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
        });
    });
    let height = match scene {
        Panel::Idle => COMPACT_HEIGHT,
        Panel::Attaching => COMPACT_HEIGHT + ATTACHMENTS_HEIGHT,
        Panel::Answering => EXPANDED_HEIGHT,
    };
    let mut panel = None;
    let window = cx
        .open_window(size(px(WIDTH), px(height)), |window, cx| {
            let view = cx.new(|cx| QuickPanel::new(app.clone(), window, cx));
            panel = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let panel = panel.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    if matches!(scene, Panel::Attaching) {
        cx.update(|cx| {
            let state = panel.read(cx).state().clone();
            state.update(cx, |state, cx| {
                state.add_attachments(
                    vec![
                        "/home/me/.cache/concierge/pasted/pasted-image-2026-10-10-091233.png"
                            .into(),
                        "/home/me/Documents/Invoices/acme-march.pdf".into(),
                    ],
                    cx,
                );
            });
        });
    }
    if matches!(scene, Panel::Answering) {
        cx.update(|cx| {
            let chat = cx.new(|cx| TaskModel::new(task_id(2), app.clone(), cx));
            chat.update(cx, |chat, cx| {
                chat.receive(
                    TaskFeed::Attached {
                        history: quick_history(),
                        state: Box::new(TaskState {
                            task: tasks().remove(1),
                            last_entry: None,
                            partial: None,
                            prompts: vec![prompt()],
                            questions: Vec::new(),
                            options: concierge_client::ClaudeOptions::default(),
                            context_window: None,
                            subagents: Vec::new(),
                        }),
                    },
                    cx,
                );
                chat.receive(
                    TaskFeed::Update(Update::Text {
                        delta: "Want me to write them up for your accountant?".to_owned(),
                    }),
                    cx,
                );
            });
            let state = panel.read(cx).state().clone();
            state.update(cx, |state, cx| {
                state.show("What do I owe for March?", chat, cx);
            });
        });
    }
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_quick_panel() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Panel::Idle, "quick-idle"),
        (Panel::Attaching, "quick-attaching"),
        (Panel::Answering, "quick-answering"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render_quick_panel(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_main_window() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Welcome, "welcome"),
        (Scene::Renaming, "renaming"),
        (Scene::Deleting, "deleting"),
        (Scene::Task, "task"),
        (Scene::TaskCollapsed, "task-collapsed"),
        (Scene::NoDaemon, "no-daemon"),
        (Scene::AutomationPrompt, "automation-prompt"),
        (Scene::AutomationSettings, "automation-settings"),
        (Scene::AutomationRuns, "automation-runs"),
        (Scene::AutomationWebhook, "automation-webhook"),
        (Scene::AutomationDisabled, "automation-disabled"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}

/// A headless app with the sample Tasks listed.
fn headless_app() -> (
    HeadlessAppContext,
    Entity<AppState>,
    tokio::runtime::Runtime,
) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let text_system = gpui::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(crate::ui::assets::Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(crate::ui::theme::init);
    let app: Entity<AppState> = cx.update(|cx| cx.new(|_| AppState::new(io)));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
        });
    });
    (cx, app, runtime)
}

/// What a Computer use window shows.
#[derive(Clone, Copy)]
enum ComputerUse {
    /// The consent prompt for "Plan the Lisbon trip".
    Consent,
    /// The overlay while that Task uses the computer.
    Overlay,
}

fn render_computer_use(scene: ComputerUse, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let host = cx.update(|cx| cx.new(|cx| ComputerUseHost::new(app.clone(), cx)));
    cx.update(|cx| {
        host.update(cx, |host, cx| {
            host.receive(
                HostFeed::Registered(ComputerUseState {
                    consents: vec![ConsentRequest {
                        task: task_id(2),
                        request: "c1".to_owned(),
                    }],
                    overlays: vec![OverlayInfo {
                        task: task_id(2),
                        kill_switch: Some("Ctrl+Alt+Shift+Esc".to_owned()),
                    }],
                }),
                cx,
            );
        });
    });
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window: gpui::AnyWindowHandle = match scene {
        ComputerUse::Consent => cx
            .open_window(size(px(PROMPT_WIDTH), px(PROMPT_HEIGHT)), |window, cx| {
                let view =
                    cx.new(|cx| ConsentPrompt::new(host.clone(), task_id(2), "c1".to_owned(), cx));
                cx.new(|cx| gpui::base::Root::new(view, window, cx))
            })
            .unwrap()
            .into(),
        ComputerUse::Overlay => cx
            .open_window(size(px(OVERLAY_WIDTH), px(OVERLAY_HEIGHT)), |window, cx| {
                let view = cx.new(|cx| ComputerUseOverlay::new(host.clone(), task_id(2), cx));
                cx.new(|cx| gpui::base::Root::new(view, window, cx))
            })
            .unwrap()
            .into(),
    };
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    image.save(path).unwrap();
}

/// The Access level and Grant menus as they drop down for a Task at Home
/// access holding Browser control: Computer use is greyed out with why.
struct Pickers {
    access: Entity<PopupMenu>,
    grants: Entity<PopupMenu>,
}

impl Render for Pickers {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        preview(self.access.clone(), self.grants.clone(), cx)
    }
}

/// `during_session`: as they show while Claude uses the computer.
fn render_pickers(mode: ThemeMode, during_session: bool, path: &Path) {
    let (mut cx, _app, _runtime) = headless_app();
    let held = [Grant::BrowserControl];
    let statuses = GrantStatuses::new(
        Grant::ALL
            .into_iter()
            .map(|grant| GrantStatus {
                grant,
                availability: GrantAvailability::Available,
            })
            .collect(),
    );
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window = cx
        .open_window(size(px(780.), px(420.)), |window, cx| {
            let access = PopupMenu::build(window, cx, |menu, _, _| {
                access_menu(
                    menu,
                    if during_session {
                        hold_back_levels(access_items(AccessLevel::HomeAccess, &held))
                    } else {
                        access_items(AccessLevel::HomeAccess, &held)
                    },
                    Some(ACCESS_CHANGE_NOTE),
                    false,
                    |_, _| {},
                )
            });
            let grants = PopupMenu::build(window, cx, |menu, _, _| {
                grant_menu(
                    menu,
                    if during_session {
                        hold_back_grants(grant_items(AccessLevel::HomeAccess, &held, &statuses))
                    } else {
                        grant_items(AccessLevel::HomeAccess, &held, &statuses)
                    },
                    Some(GRANT_CHANGE_NOTE),
                    |_| false,
                    |_, _, _| {},
                )
            });
            let view = cx.new(|_| Pickers { access, grants });
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_grants_and_computer_use() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        render_pickers(
            mode,
            false,
            &directory.join(format!("grant-pickers-{suffix}.png")),
        );
        render_pickers(
            mode,
            true,
            &directory.join(format!("grant-pickers-session-{suffix}.png")),
        );
        for (scene, name) in [
            (ComputerUse::Consent, "computer-use-consent"),
            (ComputerUse::Overlay, "computer-use-overlay"),
        ] {
            render_computer_use(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
