//! The Task view's history as the user sees it: Claude's work folds once a
//! turn is over and opens on a click, a last row says Claude is at work,
//! and each turn's Outputs come together with their previews, a text
//! file's first lines folded until the user opens them.

use std::path::{Path, PathBuf};

use concierge_client::{
    Author, ClaudeOptions, Entry, EntryId, EntryKind, NoticeRemedy, PermissionPrompt, Question,
    QuestionPrompt, TaskInfo, TaskState, TaskStatus, TurnOutcome, Update, WaitingChange,
};
use concierge_core::{AccessLevel, ApprovalMode, MachineId, OutputChange, TaskId};
use gpui::{
    AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext, px,
};
use image::{Rgba, RgbaImage};
use tempfile::TempDir;
use tokio::runtime::Runtime;

use super::{READING_WIDTH, TaskView};
use crate::model::rows::{Fold, Row};
use crate::model::selection::{Selection, SettingsSection};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::task::{TaskFeed, TaskModel};
use crate::state::{dictation, motion};

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";
const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

/// What a test keeps alive while it runs: the runtime the app's I/O runs
/// on, and the directories of the speech model and the Task's files.
struct Kept {
    runtime: Runtime,
    _models: TempDir,
    files: TempDir,
}

/// A Task view in a window of its own, with its model.
fn task_view(
    cx: &mut TestAppContext,
) -> (
    Entity<TaskView>,
    Entity<TaskModel>,
    &mut VisualTestContext,
    Kept,
) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    let models = tempfile::tempdir().unwrap();
    cx.update(|cx| dictation::install(models.path(), cx));
    let id = TASK.parse::<TaskId>().unwrap();
    let model = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
    let mut view = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let task = cx.new(|cx| TaskView::new(model.clone(), window, cx));
        view = Some(task.clone());
        gpui::base::Root::new(task, window, cx)
    });
    let kept = Kept {
        runtime,
        _models: models,
        files: tempfile::tempdir().unwrap(),
    };
    (view.unwrap(), model, cx, kept)
}

fn entry(sequence: u64, kind: EntryKind) -> Entry {
    Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        at: 1_700_000_000_000 + sequence * 1_000,
        kind,
        subagent: None,
    }
}

fn info(status: TaskStatus) -> TaskInfo {
    TaskInfo {
        id: TASK.parse::<TaskId>().unwrap(),
        title: None,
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
        last_activity: 0,
        place: 0,
        places: Vec::new(),
        account: concierge_core::AccountChoice::ThisMachineOnly,
        can_change_account: false,
        ensemblr_projects: Vec::new(),
    }
}

/// A turn in `files`: the user sends a picture and asks for a chart, Claude
/// writes one with a tool, says it's done, and the chart and its notes are
/// its Outputs.
fn history(files: &Path) -> Vec<Entry> {
    let sent = files.join("sketch.png");
    let chart = files.join("chart.png");
    let notes = files.join("notes.md");
    for picture in [&sent, &chart] {
        RgbaImage::from_pixel(800, 600, Rgba([40, 120, 220, 255]))
            .save(picture)
            .unwrap();
    }
    std::fs::write(&notes, "# Chart\n\nBlue bars.\n").unwrap();
    vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: "Make a chart like this".to_owned(),
                attachments: vec![sent],
                mentions: Vec::new(),
                sender: None,
            },
        ),
        entry(
            2,
            EntryKind::ToolCall {
                call: "c1".to_owned(),
                tool: "Write".to_owned(),
                input: format!(r#"{{"file_path": "{}"}}"#, chart.display()),
            },
        ),
        entry(
            3,
            EntryKind::ToolResult {
                call: "c1".to_owned(),
                output: "ok".to_owned(),
                failed: false,
                refused: false,
            },
        ),
        entry(
            4,
            EntryKind::Message {
                author: Author::Claude,
                text: "Here's the chart.".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        ),
        entry(
            5,
            EntryKind::Output {
                path: chart,
                change: OutputChange::Created,
                work_file: false,
            },
        ),
        entry(
            6,
            EntryKind::Output {
                path: notes,
                change: OutputChange::Created,
                work_file: false,
            },
        ),
    ]
}

fn attach(
    model: &Entity<TaskModel>,
    history: Vec<Entry>,
    status: TaskStatus,
    cx: &mut VisualTestContext,
) {
    attach_asking(model, history, status, Vec::new(), cx);
}

/// Attaches `history` with Claude waiting on `prompts`.
fn attach_asking(
    model: &Entity<TaskModel>,
    history: Vec<Entry>,
    status: TaskStatus,
    prompts: Vec<PermissionPrompt>,
    cx: &mut VisualTestContext,
) {
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history,
                state: Box::new(TaskState {
                    task: info(status),
                    last_entry: None,
                    partial: None,
                    prompts,
                    questions: Vec::new(),
                    options: ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
}

/// Draws the window, after letting the previews be made.
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// The rows the view shows, and whether its scroller knows as many.
fn shown(view: &Entity<TaskView>, cx: &mut VisualTestContext) -> Vec<Row> {
    view.read_with(cx, |view, cx| {
        assert_eq!(view.rows.read(cx).item_count(), view.history.rows().len());
        view.history.rows().to_vec()
    })
}

#[gpui::test]
fn a_turn_folds_its_work_once_claude_is_done_and_opens_on_a_click(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Working, cx);
    draw(cx);

    let working = shown(&view, cx);
    assert!(
        matches!(working[1], Row::Tool { item: 1, .. }),
        "{working:?}"
    );
    assert_eq!(working.last(), Some(&Row::Working));

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::TurnFinished {
                outcome: TurnOutcome::Completed,
            }),
            cx,
        );
        model.receive(
            TaskFeed::Update(Update::Status {
                status: TaskStatus::Idle,
            }),
            cx,
        );
    });
    draw(cx);
    let done = shown(&view, cx);
    assert!(
        matches!(
            done[1],
            Row::Work {
                turn: 0,
                open: false,
                ..
            }
        ),
        "{done:?}"
    );
    assert_eq!(
        done[2],
        Row::Item {
            item: 2,
            step: false,
            answer: true,
        }
    );
    assert!(matches!(&done[3], Row::Outputs { files, .. } if files.len() == 2));
    assert_eq!(done.len(), 4);

    view.update(cx, |view, cx| {
        view.toggle(Fold::Turn(0), cx);
    });
    draw(cx);
    let opened = shown(&view, cx);
    assert!(matches!(opened[1], Row::Work { open: true, .. }));
    assert!(matches!(
        opened[2],
        Row::Tool {
            item: 1,
            step: true,
            ..
        }
    ));
    assert_eq!(opened.len(), 5);
}

#[gpui::test]
fn a_task_read_after_its_turn_ended_starts_folded(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);

    let rows = shown(&view, cx);
    assert!(matches!(rows[1], Row::Work { .. }), "{rows:?}");
    assert!(!rows.contains(&Row::Working));
}

#[gpui::test]
fn the_outputs_previews_are_made_from_the_files(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);

    let chart: PathBuf = kept.files.path().join("chart.png");
    let previews = view.read_with(cx, |view, _| view.previews.clone());
    let made = previews.update(cx, |previews, cx| previews.get(&chart, 1, cx));
    assert!(
        matches!(
            made.map(|preview| preview.content),
            Some(crate::state::previews::Content::Image(_))
        ),
        "the chart has no thumbnail"
    );
}

#[gpui::test]
fn a_text_files_first_lines_stay_folded_until_the_user_opens_them(cx: &mut TestAppContext) {
    let (view, model, cx, kept) = task_view(cx);
    attach(&model, history(kept.files.path()), TaskStatus::Idle, cx);
    draw(cx);
    assert_eq!(cx.debug_bounds("first-lines"), None);
    // The turn's grid may fold to its picture in this window: show it all.
    if !matches!(shown(&view, cx)[3], Row::Outputs { all: true, .. }) {
        view.update(cx, |view, cx| view.toggle_all_files((0, 3), false, cx));
        draw(cx);
    }

    let notes = kept.files.path().join("notes.md");
    view.update(cx, |view, cx| {
        view.toggle(Fold::Lines(0, notes.clone().into()), cx);
    });
    draw(cx);
    let opened = shown(&view, cx);
    assert!(
        matches!(
            &opened[3],
            Row::Outputs { turn: 0, files, .. }
                if files.iter().any(|file| file.path == notes && file.open)
        ),
        "{opened:?}"
    );
    assert!(cx.debug_bounds("first-lines").is_some());
    // A Markdown file opens formatted, and Source turns it back to its lines.
    assert!(cx.debug_bounds("formatted-lines").is_some());
    view.update(cx, |view, cx| {
        view.toggle(Fold::Source(0, notes.clone().into()), cx);
    });
    draw(cx);
    assert!(cx.debug_bounds("first-lines").is_some());
    assert_eq!(cx.debug_bounds("formatted-lines"), None);

    view.update(cx, |view, cx| {
        view.toggle(Fold::Lines(0, notes.clone().into()), cx);
    });
    draw(cx);
    assert_eq!(cx.debug_bounds("first-lines"), None);
}

/// Which of the header's working marks are drawn: the spinner, the dot.
fn working_marks(cx: &mut VisualTestContext) -> (bool, bool) {
    (
        cx.debug_bounds("working-spinner").is_some(),
        cx.debug_bounds("working-dot").is_some(),
    )
}

/// The mark the title bar sets after a Task's name, for `status`.
struct Mark(TaskStatus);

impl gpui::Render for Mark {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        cx: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        use gpui::ParentElement as _;
        gpui::div().children(super::controls::status_mark(&self.0, cx))
    }
}

/// The marks shown for `status`: the working spinner and the still dot, and
/// whether another Machine's mark shows.
fn marks(status: TaskStatus, reduced: bool, cx: &mut TestAppContext) -> (bool, bool, bool) {
    cx.update(gpui_component::init);
    cx.update(|cx| motion::set_for_test(reduced, cx));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let mark = cx.new(|_| Mark(status));
        gpui::base::Root::new(mark, window, cx)
    });
    draw(cx);
    let (spinner, dot) = working_marks(cx);
    (spinner, dot, cx.debug_bounds("elsewhere-mark").is_some())
}

#[gpui::test]
fn the_title_bar_shows_a_spinner_while_claude_works_and_nothing_when_idle(cx: &mut TestAppContext) {
    assert_eq!(marks(TaskStatus::Working, false, cx), (true, false, false));
    assert_eq!(marks(TaskStatus::Idle, false, cx), (false, false, false));
}

#[gpui::test]
fn the_working_mark_stays_when_the_desktop_asks_for_reduced_motion(cx: &mut TestAppContext) {
    // GPUI holds its arc still; the mark itself stays.
    assert_eq!(marks(TaskStatus::Working, true, cx), (true, false, false));
}

#[gpui::test]
fn the_title_bar_says_when_another_machine_is_at_work(cx: &mut TestAppContext) {
    let elsewhere = TaskStatus::Elsewhere {
        machine: "desktop".to_owned(),
        by: None,
    };
    assert_eq!(marks(elsewhere, false, cx), (false, false, true));
}

#[gpui::test]
fn a_long_notice_wraps_inside_the_reading_width(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let servers = (1..=12)
        .map(|n| format!("\"plugin:hm:server-{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let long = format!("These MCP servers didn't start at Folder access: {servers}.");
    let linked = Some(NoticeRemedy::NetworkSettings {
        refused: vec!["mcp.linear.app".to_owned()],
    });
    let notices = [
        (long.clone(), None),
        (long, linked),
        ("Stopped.".to_owned(), None),
    ]
    .into_iter()
    .zip(1..)
    .map(|((text, remedy), sequence)| entry(sequence, EntryKind::Notice { text, remedy }))
    .collect();
    attach(&model, notices, TaskStatus::Idle, cx);
    draw(cx);

    let short = cx.debug_bounds("notice-2").unwrap();
    for item in ["notice-0", "notice-1"] {
        let long = cx.debug_bounds(item).unwrap();
        assert!(long.size.width <= px(READING_WIDTH), "{item}: {long:?}");
        // The rules give way: the text takes most of the row, not a sliver.
        assert!(long.size.width > px(READING_WIDTH / 2.), "{item}: {long:?}");
        assert!(long.size.height > short.size.height, "{item}: {long:?}");
    }
}

#[gpui::test]
fn a_notice_about_refused_hosts_links_to_the_network_section(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let notices = vec![
        entry(
            1,
            EntryKind::Notice {
                text: "The MCP server \"linear\" didn't start.".to_owned(),
                remedy: Some(NoticeRemedy::NetworkSettings {
                    refused: vec!["mcp.linear.app".to_owned()],
                }),
            },
        ),
        entry(
            2,
            EntryKind::Notice {
                text: "Stopped.".to_owned(),
                remedy: None,
            },
        ),
    ];
    attach(&model, notices, TaskStatus::Idle, cx);
    draw(cx);

    assert_eq!(cx.debug_bounds("notice-remedy-1"), None);
    let link = cx.debug_bounds("notice-remedy-0").unwrap();
    cx.simulate_click(link.center(), Modifiers::none());

    let app = model.read_with(cx, |model, _| model.app().clone());
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.selection(),
            Some(Selection::Settings(SettingsSection::Network))
        );
        assert_eq!(app.refused_hosts(), ["mcp.linear.app"]);
    });
}

#[gpui::test]
fn a_notice_about_a_connector_links_to_the_connectors_section(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    let notices = vec![entry(
        1,
        EntryKind::Notice {
            text: "The Connector \"mailspring\" didn't start.".to_owned(),
            remedy: Some(NoticeRemedy::Connectors {
                connectors: vec!["plugin:hm:mailspring".to_owned()],
            }),
        },
    )];
    attach(&model, notices, TaskStatus::Idle, cx);
    draw(cx);

    let link = cx.debug_bounds("notice-remedy-0").unwrap();
    cx.simulate_click(link.center(), Modifiers::none());

    let app = model.read_with(cx, |model, _| model.app().clone());
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.selection(),
            Some(Selection::Settings(SettingsSection::Connectors))
        );
        assert_eq!(app.pointed_connectors(), ["plugin:hm:mailspring"]);
    });
}

#[gpui::test]
fn a_change_that_waits_for_the_turn_shows_under_the_title_until_it_ends(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);
    attach(&model, Vec::new(), TaskStatus::Working, cx);
    draw(cx);
    assert_eq!(cx.debug_bounds("task-waiting"), None);
    let waiting = |changes| TaskFeed::Update(Update::WaitingChanged { changes });

    model.update(cx, |model, cx| {
        model.receive(
            waiting(vec![WaitingChange::AccessLevel {
                level: AccessLevel::FullAccess,
            }]),
            cx,
        );
    });
    draw(cx);
    let line = cx.debug_bounds("task-waiting").unwrap();
    let title = cx.debug_bounds("task-header").unwrap();
    assert!(line.top() >= title.bottom(), "{line:?} under {title:?}");

    model.update(cx, |model, cx| model.receive(waiting(Vec::new()), cx));
    draw(cx);
    assert_eq!(cx.debug_bounds("task-waiting"), None);
}

#[gpui::test]
fn a_deleted_task_draws_its_own_screen_and_never_waits_to_attach(cx: &mut TestAppContext) {
    let (_view, model, cx, _kept) = task_view(cx);

    model.update(cx, |model, cx| model.receive(TaskFeed::Deleted, cx));
    draw(cx);

    model.read_with(cx, |model, _| {
        assert!(model.is_deleted());
        assert!(!model.is_attached());
        assert_eq!(model.error(), None);
    });
}

mod copying;
mod file_grid;
mod harness;
mod mentions;
mod narrow;
mod outputs;
mod permission;
mod publishing;
mod rail;
mod scrolling;

#[gpui::test]
fn a_subagent_card_opens_on_a_click_and_the_header_counts_those_running(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    let starts = |sequence, call: &str| {
        entry(
            sequence,
            EntryKind::ToolCall {
                call: call.to_owned(),
                tool: "Agent".to_owned(),
                input: r#"{"description": "Read alpha", "subagent_type": "Explore"}"#.to_owned(),
            },
        )
    };
    let history = vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: "Read both".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        ),
        starts(2, "a1"),
        starts(3, "a2"),
        Entry {
            subagent: Some("a1".to_owned()),
            ..entry(
                4,
                EntryKind::ToolCall {
                    call: "r1".to_owned(),
                    tool: "Read".to_owned(),
                    input: "{}".to_owned(),
                },
            )
        },
    ];
    attach(&model, history, TaskStatus::Working, cx);
    let running = |calls: &[&str]| Update::SubagentsChanged {
        running: calls.iter().map(|&call| call.to_owned()).collect(),
    };
    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Update(running(&["a1", "a2"])), cx);
    });
    draw(cx);
    let rows = shown(&view, cx);
    assert!(
        matches!(
            rows[1],
            Row::Subagent {
                item: 1,
                tools: 1,
                open: false,
                stacked: true,
                ..
            }
        ),
        "{rows:?}"
    );
    assert!(cx.debug_bounds("subagents-running").is_some());

    let card = cx.debug_bounds("subagent-1").unwrap();
    cx.simulate_click(card.center(), Modifiers::none());
    draw(cx);
    let rows = shown(&view, cx);
    assert!(
        matches!(rows[1], Row::Subagent { open: true, .. }),
        "{rows:?}"
    );
    assert!(
        matches!(
            rows[2],
            Row::Tool {
                item: 3,
                step: true,
                cut_off: false,
                ..
            }
        ),
        "{rows:?}"
    );

    model.update(cx, |model, cx| {
        model.receive(TaskFeed::Update(running(&[])), cx);
        model.receive(
            TaskFeed::Update(Update::Status {
                status: TaskStatus::Idle,
            }),
            cx,
        );
    });
    draw(cx);
    assert_eq!(cx.debug_bounds("subagents-running"), None);
}

mod sending;
mod sharing;
mod sync;

#[gpui::test]
fn new_questions_leave_a_half_written_message_the_keyboard(cx: &mut TestAppContext) {
    let (view, model, cx, _kept) = task_view(cx);
    attach(&model, Vec::new(), TaskStatus::Idle, cx);
    cx.run_until_parked();
    let composer = view.read_with(cx, |view, _| view.composer().clone());
    cx.update(|window, cx| {
        composer.update(cx, |composer, cx| {
            composer.type_text("Also add the receipts from", window, cx);
            composer.focus(window, cx);
        });
    });
    cx.run_until_parked();

    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Update(Update::QuestionAsked {
                prompt: QuestionPrompt {
                    request: "q1".to_owned(),
                    questions: vec![Question {
                        question: "Which format?".to_owned(),
                        header: "Format".to_owned(),
                        multi_select: false,
                        options: Vec::new(),
                    }],
                },
            }),
            cx,
        );
    });
    draw(cx);

    cx.update(|window, cx| {
        let card = view.read(cx).question_card().focus_handle(cx);
        assert!(!card.contains_focused(window, cx));
        assert!(
            window.focused(cx).is_some(),
            "the message keeps the keyboard"
        );
    });
}
