//! Renders the Main window (with its Automation list and an Automation's
//! Prompt, Settings and Runs tabs, the composer's popups and dictation, and Claude's Questions),
//! code blocks in Claude's answer with their Copy button,
//! the Quick panel, the Share picker, the Access level and Grant menus,
//! Computer use's consent prompt and overlay, Settings on each of its
//! sections, the Connectors a Task, a Project and an Automation get, the
//! open Task in narrow windows, the sidebar grouped by Account with its
//! dialogs, a shared Task's Collaborators with their key fingerprints, and
//! the Setup screen in their main states to PNG files,
//! offscreen on the GPU, for a person to look at. Ignored by default because
//! it needs a GPU; `just ui-snapshots` runs it and writes
//! `target/ui-snapshots/`.

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use concierge_client::{
    Author, AutomationInfo, AutomationSpec, ClientError, Entry, EntryId, EntryKind,
    PermissionPrompt, ProjectInfo, RunCause, RunInfo, RunOutcome, RunState, TaskInfo,
    TaskListEvent, TaskState, TaskStatus, TriggerSpec, Update, WebhookInfo,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, MachineId, OutputChange, ProjectId, TaskId,
};
use ensemblr_ui::snapshots::runner;
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, HeadlessAppContext, IntoElement,
    ParentElement as _, Pixels, Render, Size, Styled as _, Window, div, px, size,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};
use image::RgbaImage;

use crate::model::automations::tabs::AutomationTab;
use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::now_ms;
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::main_window::{MainWindow, confirm_delete_task};

mod accounts;
mod approval;
mod automation;
mod automation_fixtures;
mod code;
mod collaborators;
mod composer;
mod connectors;
mod ensemblr_links;
mod files;
mod grants;
mod hotkeys;
mod narrow;
mod project;
mod questions;
mod quick;
mod rail;
mod rich;
mod settings;
mod setup;
mod share;
mod sidebar;
mod states_sheet;
mod storage;
mod subagents;
mod surfaces;
mod surfaces_dialogs;
mod surfaces_menus;
mod surfaces_pickers;
mod surfaces_popovers;
mod tables;
mod timeline;
mod timeline_kinds;
mod tooltips;
mod updates;

use automation_fixtures::{HOUR, automation_id, automations, runs};

static FIRST_PASS: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The directory every scene writes its PNGs to.
fn directory() -> PathBuf {
    FIRST_PASS
        .lock()
        .ok()
        .and_then(|first| first.clone())
        .unwrap_or_else(|| {
            let root =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots");
            match ensemblr_lang::current() {
                ensemblr_lang::Language::English => root,
                language => root.join(format!("concierge-{}", language.code())),
            }
        })
}

/// Every scene renderer that writes its PNGs once, by the name
/// `CONCIERGE_SCENES` picks it with. The Ensemblr Connector's scenes go
/// through `shoot`, which renders each twice itself.
const SCENES: [(&str, fn()); 32] = [
    ("main", render_the_main_window),
    ("accounts", accounts::render_the_accounts),
    ("approval", approval::render_approval),
    ("automation", automation::render_the_new_automation_screen),
    ("code", code::render_the_code_blocks),
    (
        "collaborators",
        collaborators::render_the_collaborators_panel,
    ),
    ("composer", composer::render_the_composer),
    ("connectors", connectors::render_connectors),
    ("ensemblr-links", ensemblr_links::render_the_ensemblr_links),
    ("files", files::render_the_file_menus),
    ("grants", grants::render_grants_and_computer_use),
    ("hotkeys", hotkeys::render_the_hotkeys_pane),
    ("narrow", narrow::render_the_task_in_narrow_windows),
    ("project", project::render_the_project_screen),
    ("questions", questions::render_the_questions),
    ("quick", quick::render_the_quick_panel),
    ("rail", rail::render_the_rail),
    ("rich", rich::render_the_rich_answers),
    ("settings", settings::render_settings),
    ("setup", setup::render_the_setup_screen),
    ("share", share::render_the_share_picker),
    ("sidebar", sidebar::render_the_sidebar),
    ("states-sheet", states_sheet::render_the_states_sheet),
    ("subagents", subagents::render_the_subagents),
    ("surface-dialogs", surfaces_dialogs::render_the_dialogs),
    ("surface-menus", surfaces_menus::render_the_menus),
    ("surface-popovers", surfaces_popovers::render_the_popovers),
    ("tables", tables::render_the_tables),
    ("timeline", timeline::render_the_timeline),
    ("timeline-kinds", timeline_kinds::render_the_timeline_kinds),
    ("tooltips", tooltips::render_the_tooltips),
    ("updates", updates::render_updates),
];

/// `just ui-snapshots` for Concierge: every scene twice, first into a
/// scratch directory and then into `target/ui-snapshots/`, and the two
/// passes byte for byte the same. `CONCIERGE_SCENES=composer,timeline`
/// renders only the renderers it names; `ensemblr-connector` names the
/// Ensemblr Connector's scenes at every size. `ensemblr_ui::snapshots::runner`
/// adds rendering once (no first pass), shards, which split the renderers,
/// and a list of the renderers that failed, the rest rendered regardless.
///
/// Each process compares its own first pass, kept in a directory named for
/// its process id, which no other one removes: a shard, or another run in
/// this checkout, never touches it. A shard leaves the run's one summary line
/// to the process that started it.
///
/// Takes no parameters: the scenes and passes come from `CONCIERGE_SCENES`
/// and the runner's environment. Returns nothing.
///
/// # Panics
///
/// When a renderer failed or rendered differently the second time, or the
/// first pass's directory can't be read or written.
pub(crate) fn render_all() {
    #[cfg(feature = "ui-snapshots")]
    crate::ui::main_window::begin_snapshot_run();
    let _ = runner::language();
    if runner::fan_out() {
        return;
    }
    crate::state::freeze_now();
    let only = std::env::var("CONCIERGE_SCENES").unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.split(',').any(|pick| pick == name);
    let root = directory();
    let once = runner::once();
    let first = root.join(format!("first-pass-{}", std::process::id()));
    if !once {
        let _ = fs::remove_dir_all(&first);
        fs::create_dir_all(&first).unwrap();
    }
    let passes = if once {
        vec![None]
    } else {
        vec![Some(first.clone()), None]
    };
    let writers = render_passes(passes, &first, &wanted);
    if wanted("ensemblr-connector") {
        runner::attempt(
            "ensemblr-connector",
            connectors::ensemblr::render_the_ensemblr_connector_scenes,
        );
    }
    if once {
        if runner::shard().is_none() {
            println!(
                "Concierge snapshots, each rendered once, in {}",
                root.display()
            );
        }
    } else {
        compare_passes(&first, &root, &writers);
    }
    runner::finish();
}

/// Renders every wanted scene once per entry of `passes`, the first pass's
/// files going to `first`. Returns which renderer wrote each first-pass
/// file: `UI_SNAPSHOTS_ONLY` picks renderers, so a file that differs is
/// reported under its renderer.
fn render_passes(
    passes: Vec<Option<PathBuf>>,
    first: &Path,
    wanted: &impl Fn(&str) -> bool,
) -> Vec<(String, &'static str)> {
    let mut writers: Vec<(String, &'static str)> = Vec::new();
    for pass in passes {
        let first_pass = pass.is_some();
        *FIRST_PASS.lock().unwrap() = pass;
        for (position, (name, scene)) in SCENES.into_iter().enumerate() {
            if wanted(name) && runner::wanted(position, name) {
                runner::attempt(name, scene);
                if first_pass {
                    note_writers(first, name, &mut writers);
                }
            }
        }
    }
    writers
}

/// Records `name` as the writer of each file in `first` no renderer has
/// claimed yet.
fn note_writers(first: &Path, name: &'static str, writers: &mut Vec<(String, &'static str)>) {
    for file in fs::read_dir(first).unwrap() {
        let file = file.unwrap().file_name().to_string_lossy().into_owned();
        if !writers.iter().any(|(written, _)| *written == file) {
            writers.push((file, name));
        }
    }
}

/// Fails the renderer of each file whose first render differs from the
/// second, in `root`, then removes the first pass.
fn compare_passes(first: &Path, root: &Path, writers: &[(String, &str)]) {
    for (file, renderer) in writers {
        if fs::read(first.join(file)).ok() != fs::read(root.join(file)).ok() {
            runner::fail(
                renderer,
                format!("{file}: two renders differ, so something in this scene isn't fixed"),
            );
        }
    }
    fs::remove_dir_all(first).unwrap();
    println!(
        "{} Concierge snapshots, each rendered twice, in {}",
        writers.len(),
        root.display()
    );
}

/// Saves a scene's PNG at `path`. Outside the first pass it goes in the
/// manifest and the count of what changed, recorded by the process that saved
/// it: a shard never hashes another shard's half-written file.
fn save(image: &RgbaImage, path: &Path) {
    image.save(path).unwrap();
    if FIRST_PASS.lock().unwrap().is_none() {
        let file = path.file_name().unwrap().to_string_lossy();
        if let Err(error) = ensemblr_ui::snapshots::record(path.parent().unwrap(), &file) {
            panic!("{file}: couldn't record it: {error}");
        }
    }
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_concierge_app() {
    render_all();
}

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
    /// The same prompt scrolled to about its middle: the frame stays put.
    AutomationPromptMiddle,
    /// The same prompt in its editor, scrolled to about its middle.
    AutomationPromptEditMiddle,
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
            Self::AutomationPrompt
            | Self::AutomationPromptMiddle
            | Self::AutomationPromptEditMiddle => Some((1, AutomationTab::Prompt)),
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
            read_only: Vec::new(),
            conflicts: Vec::new(),
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            ensemblr_projects: Vec::new(),
        },
        ProjectInfo {
            id: project_id(2),
            name: "Home".to_owned(),
            folders: vec!["/home/me/Documents/Home".into()],
            read_only: Vec::new(),
            conflicts: Vec::new(),
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            ensemblr_projects: Vec::new(),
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
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        harness: concierge_core::Harness::ClaudeCode,
        harness_missing: false,
        can_change_harness: false,
        status,
        created: 0,
        last_activity,
        place: i64::try_from(last_activity).unwrap_or(i64::MAX),
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

fn tasks() -> Vec<TaskInfo> {
    vec![
        TaskInfo {
            project: Some(project_id(1)),
            folders: vec!["/home/me/Downloads/Bank statements".into()],
            read_only: Vec::new(),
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

/// Returns the history entry numbered `sequence` that holds `kind`.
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

/// Returns the message `author` wrote as `text`, the history entry numbered
/// `sequence`.
fn message(sequence: u64, author: Author, text: &str) -> Entry {
    entry(sequence, says(author, text))
}

/// Returns `text` as a message `author` wrote, with nothing attached.
fn says(author: Author, text: &str) -> EntryKind {
    EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    }
}

/// Returns the call `call` of `tool` with `input`.
fn calls(call: &str, tool: &str, input: &str) -> EntryKind {
    EntryKind::ToolCall {
        call: call.to_owned(),
        tool: tool.to_owned(),
        input: input.to_owned(),
    }
}

/// Returns what the call `call` gave back as `output`, and whether it
/// `failed`.
fn returns(call: &str, output: &str, failed: bool) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: output.to_owned(),
        failed,
        refused: false,
    }
}

/// The Task's history. Its Output is written under the temporary
/// directory, so the Task view finds it there and lists it.
fn history() -> Vec<Entry> {
    let invoices = fixture_dir("Invoices/2026-03");
    let totals = invoices.join("totals.csv");
    write_fixture(&totals, "vendor,amount\nACME GmbH,1240.00\n");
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
                sender: None,
            },
        ),
        tool(2, "c1", "Bash", r#"{"command": "ls ~/Documents/Invoices/2026-03"}"#),
        result(3, "c1", "acme.pdf\nfigma.pdf\nhetzner.pdf\nlinear.pdf"),
        tool(4, "c2", "Read", r#"{"file_path": "/home/me/Documents/Invoices/2026-03/acme.pdf"}"#),
        result(5, "c2", "Invoice 2026-031 · ACME GmbH · EUR 1,240.00"),
        tool(
            6,
            "c4",
            "mcp__gmail__search_threads",
            r#"{"query": "invoice March 2026"}"#,
        ),
        result(7, "c4", "3 threads: Hetzner, Figma, Linear"),
        entry(
            8,
            EntryKind::Message {
                author: Author::Claude,
                text: "I found **four invoices** for March:\n\n| Vendor | Amount |\n| --- | ---: |\n| ACME GmbH | €1,240.00 |\n| Figma | €45.00 |\n| Hetzner | €38.12 |\n| Linear | €96.00 |\n\nI'll put them in `march-summary.md` next to the PDFs."
                    .to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        ),
        entry(
            9,
            EntryKind::Output {
                path: totals,
                change: OutputChange::Created,
                work_file: false,
            },
        ),
        tool(
            10,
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
        why: concierge_core::AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
    }
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let mut cx = snapshot_app();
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
            | Scene::AutomationPromptMiddle
            | Scene::AutomationPromptEditMiddle
            | Scene::AutomationSettings
            | Scene::AutomationRuns
            | Scene::AutomationWebhook
            | Scene::AutomationDisabled => {
                app.show_connected();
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
                    | Scene::AutomationPromptMiddle
                    | Scene::AutomationPromptEditMiddle
                    | Scene::AutomationSettings
                    | Scene::AutomationRuns
                    | Scene::AutomationWebhook
                    | Scene::AutomationDisabled => {
                        let (open, tab) = scene.automation().unwrap();
                        app.runs_loaded(automation_id(open), runs(open), cx);
                        app.show_automation_tab(automation_id(open), tab, cx);
                        app.select_automation(automation_id(open), cx);
                    }
                    Scene::Welcome | Scene::Renaming | Scene::Deleting | Scene::NoDaemon => {}
                }
            }
        });
    });
    let (main, window) = open_main_window(&mut cx, &app, size(px(1280.), px(HEIGHT)), mode);
    if matches!(scene, Scene::Renaming) {
        cx.update_window(window, |_, window, cx| {
            main.update(cx, |main, cx| main.start_renaming(task_id(3), window, cx));
        })
        .unwrap();
    }
    if matches!(scene, Scene::Task | Scene::TaskCollapsed) {
        show_the_open_task(&main, &mut cx);
    }
    if matches!(scene, Scene::Deleting) {
        cx.update_window(window, |_, window, cx| {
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
    if matches!(
        scene,
        Scene::AutomationPromptMiddle | Scene::AutomationPromptEditMiddle
    ) {
        let edit = matches!(scene, Scene::AutomationPromptEditMiddle);
        scroll_the_prompt(&main, window, edit, &mut cx);
    }
    settle(&main, &mut cx);
    let image = cx.capture_screenshot(window).unwrap();
    save(&image, path);
}

/// Turns the open Automation's prompt to its editor when `edit`, then
/// scrolls the prompt to about its middle.
///
/// `main` is the Main window's view and `window` its handle, which receives the
/// scroll through the headless `cx`.
fn scroll_the_prompt(
    main: &Entity<MainWindow>,
    window: AnyWindowHandle,
    edit: bool,
    cx: &mut HeadlessAppContext,
) {
    if edit {
        cx.update_window(window, |_, window, cx| {
            let view = main.read(cx).automation_view().cloned().unwrap();
            view.update(cx, |view, cx| view.edit_prompt(Some(0.), None, window, cx));
        })
        .unwrap();
    }
    settle(main, cx);
    cx.update_window(window, |_, window, cx| {
        window.dispatch_event(
            gpui::PlatformInput::Scroll(gpui::ScrollEvent {
                position: gpui::point(px(640.), px(420.)),
                delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(-280.))),
                modifiers: gpui::Modifiers::default(),
                touch_phase: gpui::TouchPhase::Moved,
                ..Default::default()
            }),
            cx,
        );
    })
    .unwrap();
}

/// Fills the open Task's view: its history, a waiting write and the answer
/// Claude is writing.
///
/// `main` holds the open Task view, and the headless `cx` applies the
/// attachment and text updates to it.
fn show_the_open_task(main: &Entity<MainWindow>, cx: &mut HeadlessAppContext) {
    cx.update(|cx| {
        let model = task_model(main, cx);
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: history(),
                    state: Box::new(TaskState {
                        prompts: vec![prompt()],
                        ..task_state(tasks().remove(0))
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

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
fn render_the_main_window() {
    render_scenes(
        &[
            (Scene::Welcome, "welcome"),
            (Scene::Renaming, "renaming"),
            (Scene::Deleting, "deleting"),
            (Scene::Task, "task"),
            (Scene::TaskCollapsed, "task-collapsed"),
            (Scene::NoDaemon, "no-daemon"),
            (Scene::AutomationPrompt, "automation-prompt"),
            (Scene::AutomationPromptMiddle, "automation-prompt-middle"),
            (
                Scene::AutomationPromptEditMiddle,
                "automation-prompt-edit-middle",
            ),
            (Scene::AutomationSettings, "automation-settings"),
            (Scene::AutomationRuns, "automation-runs"),
            (Scene::AutomationWebhook, "automation-webhook"),
            (Scene::AutomationDisabled, "automation-disabled"),
        ],
        render,
    );
}

/// Renders each of `scenes` light and dark into [`directory`], as
/// `<name>-light.png` and `<name>-dark.png`.
pub(super) fn render_scenes<S: Copy>(scenes: &[(S, &str)], render: impl Fn(S, ThemeMode, &Path)) {
    let directory = directory();
    fs::create_dir_all(&directory).unwrap();
    for &(scene, name) in scenes {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            let file = format!("{name}-{suffix}");
            SCENE.set(file.clone());
            render(scene, mode, &directory.join(format!("{file}.png")));
        }
    }
}

/// The state a scene's Task is attached with when the scene says nothing
/// else: no prompts, questions, Subagents or held messages, and the models a
/// signed-in Claude Code lists.
pub(super) fn task_state(task: TaskInfo) -> TaskState {
    TaskState {
        task,
        last_entry: None,
        partial: None,
        prompts: Vec::new(),
        questions: Vec::new(),
        options: composer::options(),
        context_window: None,
        subagents: Vec::new(),
        held: Vec::new(),
        waiting: Vec::new(),
        sharing: concierge_client::Sharing::default(),
        typing: Vec::new(),
    }
}

thread_local! {
    /// The scene [`render_scenes`] is rendering, for a press that misses to name.
    static SCENE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// The file stem of the scene [`render_scenes`] is rendering.
pub(super) fn scene() -> String {
    SCENE.with_borrow(Clone::clone)
}

/// Draws `view` once more once everything it waits on has come in. A
/// headless window draws again only when a view in it notifies, so a scene
/// that changes nothing after the theme would keep its first, light frame;
/// and the editor wraps its lines on a background thread the test executor
/// doesn't wait for, so the scene gives it a moment first.
pub(super) fn settle<V: 'static>(view: &Entity<V>, cx: &mut HeadlessAppContext) {
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(150));
    // The prompt editor's highlighting retries on a 150 ms timer of the
    // test clock, which only an advance fires (ledger F.1, cause 2).
    cx.advance_clock(std::time::Duration::from_millis(200));
    cx.run_until_parked();
    cx.update(|cx| view.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
}

/// A directory for files a scene's views must find on disk, at the same
/// path in every run: a temporary directory's random name would show in the
/// views and change between the two renders. Its root is this user's own.
pub(super) fn fixture_dir(name: &str) -> PathBuf {
    let root = Path::new("/tmp/concierge-ui-snapshots");
    private_root(root).unwrap();
    let directory = root.join(name);
    fs::create_dir_all(&directory).unwrap();
    directory
}

/// Makes `root` a directory only this user can write, or refuses one that
/// isn't: a link, another user's, or writable by others, any of whom could
/// plant a link anywhere under it for a fixture write to follow.
fn private_root(root: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
    match fs::DirBuilder::new().mode(0o700).create(root) {
        Err(error) if error.kind() != io::ErrorKind::AlreadyExists => return Err(error),
        _ => {}
    }
    let metadata = fs::symlink_metadata(root)?;
    let own = metadata.is_dir()
        && metadata.uid() == rustix::process::getuid().as_raw()
        && metadata.mode() & 0o022 == 0;
    if own {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{} isn't a directory only you can write; remove it and run again",
            root.display()
        )))
    }
}

/// Writes `bytes` to `path` in [`fixture_dir`] whole or not at all: into a
/// file of this process's own, made new so it follows no link planted in the
/// shared directory, then renamed over `path`. Shards and other checkouts
/// read these files while one writes them.
pub(super) fn write_fixture(path: &Path, bytes: impl AsRef<[u8]>) {
    use std::io::Write as _;
    let mut partial = path.as_os_str().to_owned();
    partial.push(format!(".{}.partial", std::process::id()));
    let partial = PathBuf::from(partial);
    // A crashed run's leftover, or a link: removing either touches no target.
    let _ = fs::remove_file(&partial);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&partial)
        .and_then(|mut file| file.write_all(bytes.as_ref()))
        .unwrap();
    fs::rename(&partial, path).unwrap();
}

/// The headless app every scene renders in, as `shoot` sets its own up:
/// both clocks stopped at `FROZEN_AT` and motion reduced, so the spinners
/// stand still and two renders match.
pub(super) fn snapshot_app() -> HeadlessAppContext {
    crate::state::freeze_now();
    let mut cx = ensemblr_ui::snapshots::headless();
    cx.update(|cx| {
        ensemblr_ui::clock::freeze(ensemblr_ui::snapshots::FROZEN_AT, cx);
        cx.set_reduce_motion(true);
        cx.set_reduce_motion(true);
    });
    cx
}

/// Sets dictation up with its model in `models` where the app offers its
/// own: on Linux. On macOS Concierge leaves dictation to the system's (ADR
/// 0063), as `dictation::start` does, so the composer has no microphone.
pub(super) fn install_dictation(
    models: &Path,
    cx: &mut HeadlessAppContext,
) -> Option<Entity<crate::state::dictation::DictationModel>> {
    cfg!(target_os = "linux").then(|| cx.update(|cx| crate::state::dictation::install(models, cx)))
}

/// A headless app with the sample Tasks listed.
fn headless_app() -> (
    HeadlessAppContext,
    Entity<AppState>,
    tokio::runtime::Runtime,
) {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let mut cx = snapshot_app();
    let app: Entity<AppState> = cx.update(|cx| cx.new(|_| AppState::new(io)));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.show_connected();
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
        });
    });
    (cx, app, runtime)
}

/// Opens a window of `size` in `cx` showing the view `build` makes, inside a
/// `Root`. Returns that view and the window.
fn open_root<V: Render>(
    cx: &mut HeadlessAppContext,
    size: Size<Pixels>,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (Entity<V>, AnyWindowHandle) {
    let mut shown = None;
    let window = cx
        .open_window(size, |window, cx| {
            let view = build(window, cx);
            shown = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    (shown.unwrap(), window.into())
}

/// [`open_root`] with `mode`'s theme applied, for `cx`, `size` and `build`.
fn open_in_root<V: Render>(
    cx: &mut HeadlessAppContext,
    size: Size<Pixels>,
    mode: ThemeMode,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> (Entity<V>, AnyWindowHandle) {
    let opened = open_root(cx, size, build);
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    opened
}

/// The Main window over `app`, `size` large, in `mode`'s theme, opened in
/// `cx`. Returns it and its window.
fn open_main_window(
    cx: &mut HeadlessAppContext,
    app: &Entity<AppState>,
    size: Size<Pixels>,
    mode: ThemeMode,
) -> (Entity<MainWindow>, AnyWindowHandle) {
    open_in_root(cx, size, mode, |window, cx| {
        cx.new(|cx| MainWindow::new(app.clone(), window, cx))
    })
}

/// A menu on the window's background.
struct Menu {
    menu: Entity<PopupMenu>,
}

impl Render for Menu {
    /// Draws the menu on the background, read through `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_6()
            .bg(cx.theme().background)
            .child(self.menu.clone())
    }
}

/// Writes to `path` the popup menu `items` builds, in a window of `size` in
/// `mode`'s theme, opened in `cx`.
fn shoot_menu(
    cx: &mut HeadlessAppContext,
    size: Size<Pixels>,
    mode: ThemeMode,
    path: &Path,
    items: impl Fn(PopupMenu, &mut Window, &mut Context<'_, PopupMenu>) -> PopupMenu + 'static,
) {
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let (_, window) = open_root(cx, size, |window, cx| {
        let menu = PopupMenu::build(window, cx, items);
        cx.new(|_| Menu { menu })
    });
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    save(&image, path);
}

/// The open Task view's model in `main`.
///
/// Reads through `cx`.
fn task_model(main: &Entity<MainWindow>, cx: &App) -> Entity<TaskModel> {
    main.read(cx)
        .task_view()
        .map(|view| view.read(cx).model().clone())
        .unwrap()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use std::os::unix::fs::PermissionsExt as _;

    use super::{FIRST_PASS, private_root, save, write_fixture};

    #[test]
    fn a_saved_png_is_recorded_only_outside_the_first_pass() {
        let dir = tempfile::tempdir().unwrap();
        let image = image::RgbaImage::new(1, 1);
        *FIRST_PASS.lock().unwrap() = Some(dir.path().to_owned());
        save(&image, &dir.path().join("first.png"));
        *FIRST_PASS.lock().unwrap() = None;
        save(&image, &dir.path().join("last.png"));
        let manifest = ensemblr_ui::snapshots::read_manifest(dir.path());
        assert_eq!(manifest.keys().collect::<Vec<_>>(), ["last.png"]);
    }

    #[test]
    fn a_fixture_root_that_is_a_link_or_writable_by_others_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        private_root(&root).unwrap();
        private_root(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(private_root(&root).is_err());
        let link = dir.path().join("link");
        let theirs = dir.path().join("theirs");
        fs::create_dir(&theirs).unwrap();
        std::os::unix::fs::symlink(&theirs, &link).unwrap();
        assert!(private_root(&link).is_err());
    }

    #[test]
    fn a_fixture_write_replaces_a_planted_link_instead_of_writing_through_it() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("someone-elses.txt");
        fs::write(&target, "theirs").unwrap();
        let fixture = dir.path().join("totals.csv");
        std::os::unix::fs::symlink(&target, &fixture).unwrap();
        write_fixture(&fixture, "ours");
        assert_eq!(fs::read_to_string(&target).unwrap(), "theirs");
        assert_eq!(fs::read_to_string(&fixture).unwrap(), "ours");
        assert!(!fs::symlink_metadata(&fixture).unwrap().is_symlink());
    }
}
