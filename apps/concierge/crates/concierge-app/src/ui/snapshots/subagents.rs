//! Subagents in the Task's history, in the states a person should look at:
//! three started together, one done, one at work and opened to its steps,
//! one failed; and a finished turn whose work folded above a card that
//! finished, opened to its result, and one that was stopped.

use std::path::Path;
use std::time::Duration;

use concierge_client::{
    Author, ClaudeOptions, Entry, EntryId, EntryKind, TaskState, TaskStatus, Update,
};
use concierge_core::MachineId;
use gpui::{AppContext as _, size};
use gpui::{Entity, HeadlessAppContext, px};
use gpui_component::{Theme, ThemeMode};

use super::{MACHINE, headless_app, projects, task_id, tasks};
use crate::state::dictation;
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::main_window::MainWindow;
use crate::ui::parts::now_ms;

/// What the history shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Three Subagents started together, Claude's turn still on.
    Working,
    /// The turn over: its work folded, its Subagents done and stopped.
    Done,
}

/// The sample history of `scene`, timed back from now so the clocks read
/// sensibly.
fn history(scene: Scene) -> Vec<Entry> {
    let mut sample = Sample {
        began: now_ms() - 140_000,
        sequence: 0,
    };
    match scene {
        Scene::Working => working(&mut sample),
        Scene::Done => done(&mut sample),
    }
}

/// Numbers a sample history's entries and times them from when it began.
struct Sample {
    began: u64,
    sequence: u64,
}

impl Sample {
    /// The next entry: `kind`, `seconds` after the start, in `subagent`'s
    /// history if it's a Subagent's.
    fn entry(&mut self, seconds: u64, kind: EntryKind, subagent: Option<&str>) -> Entry {
        self.sequence += 1;
        Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence: self.sequence,
            },
            at: self.began + seconds * 1_000,
            kind,
            subagent: subagent.map(str::to_owned),
        }
    }
}

fn says(author: Author, text: &str) -> EntryKind {
    EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    }
}

fn calls(call: &str, tool: &str, input: &str) -> EntryKind {
    EntryKind::ToolCall {
        call: call.to_owned(),
        tool: tool.to_owned(),
        input: input.to_owned(),
    }
}

fn starts(call: &str, description: &str, kind: &str) -> EntryKind {
    EntryKind::ToolCall {
        call: call.to_owned(),
        tool: "Agent".to_owned(),
        input: serde_json::json!({
            "description": description,
            "subagent_type": kind,
            "prompt": "Find the renewal date and notice period.",
        })
        .to_string(),
    }
}

fn returns(call: &str, output: &str, failed: bool) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: output.to_owned(),
        failed,
        refused: false,
    }
}

/// Three Subagents started together, Claude's turn still on.
#[expect(
    clippy::too_many_lines,
    reason = "one entry per line of the sample history"
)]
fn working(sample: &mut Sample) -> Vec<Entry> {
    vec![
        sample.entry(
            0,
            says(
                Author::User,
                "Which of the three vendor contracts renews first?",
            ),
            None,
        ),
        sample.entry(
            3,
            says(
                Author::Claude,
                "I'll read the three contracts side by side.",
            ),
            None,
        ),
        sample.entry(
            4,
            starts("a1", "Read the ACME contract", "general-purpose"),
            None,
        ),
        sample.entry(4, starts("a2", "Read the Globex contract", "Explore"), None),
        sample.entry(
            4,
            starts("a3", "Read the Initech contract", "general-purpose"),
            None,
        ),
        sample.entry(
            6,
            calls("r1", "Read", r#"{"file_path": "contracts/acme.pdf"}"#),
            Some("a1"),
        ),
        sample.entry(
            7,
            calls("r2", "Read", r#"{"file_path": "contracts/globex.pdf"}"#),
            Some("a2"),
        ),
        sample.entry(
            8,
            calls("r3", "Read", r#"{"file_path": "contracts/initech.pdf"}"#),
            Some("a3"),
        ),
        sample.entry(9, returns("r3", "The file is encrypted.", true), Some("a3")),
        sample.entry(11, returns("r1", "ok", false), Some("a1")),
        sample.entry(12, returns("r2", "ok", false), Some("a2")),
        sample.entry(
            14,
            says(
                Author::Claude,
                "The renewal clause is in section 9; checking the annex for the notice period.",
            ),
            Some("a2"),
        ),
        sample.entry(
            15,
            calls(
                "g1",
                "Grep",
                r#"{"pattern": "notice period", "path": "contracts/globex-annex.pdf"}"#,
            ),
            Some("a2"),
        ),
        sample.entry(16, returns("g1", "ok", false), Some("a2")),
        sample.entry(
            17,
            calls(
                "g2",
                "Grep",
                r#"{"pattern": "renew", "path": "contracts/acme.pdf"}"#,
            ),
            Some("a1"),
        ),
        sample.entry(19, returns("g2", "ok", false), Some("a1")),
        sample.entry(
            21,
            returns(
                "a3",
                "Couldn't open `initech.pdf`: the file is encrypted.",
                true,
            ),
            None,
        ),
        sample.entry(
            26,
            calls(
                "b1",
                "Bash",
                r#"{"command": "pdftotext contracts/globex-annex.pdf -"}"#,
            ),
            Some("a2"),
        ),
        sample.entry(
            38,
            returns(
                "a1",
                "ACME renews on **1 March 2027** and needs 60 days' notice.",
                false,
            ),
            None,
        ),
    ]
}

/// The turn over: its work folded, its Subagents done and stopped.
fn done(sample: &mut Sample) -> Vec<Entry> {
    vec![
        sample.entry(
            0,
            says(
                Author::User,
                "Tidy the receipts folder and file each one by vendor.",
            ),
            None,
        ),
        sample.entry(3, says(Author::Claude, "Listing the folder first."), None),
        sample.entry(
            4,
            calls("c1", "Bash", r#"{"command": "ls receipts"}"#),
            None,
        ),
        sample.entry(5, returns("c1", "ok", false), None),
        sample.entry(
            6,
            starts("a1", "Sort the 2025 receipts", "general-purpose"),
            None,
        ),
        sample.entry(
            6,
            starts("a2", "Sort the 2026 receipts", "general-purpose"),
            None,
        ),
        sample.entry(
            8,
            calls(
                "m1",
                "Bash",
                r#"{"command": "mkdir -p receipts/acme receipts/globex"}"#,
            ),
            Some("a1"),
        ),
        sample.entry(9, returns("m1", "ok", false), Some("a1")),
        sample.entry(
            10,
            calls(
                "m2",
                "Bash",
                r#"{"command": "mv receipts/2025-*acme* receipts/acme/"}"#,
            ),
            Some("a1"),
        ),
        sample.entry(11, returns("m2", "ok", false), Some("a1")),
        sample.entry(
            12,
            calls("m3", "Read", r#"{"file_path": "receipts/2026-03-02.pdf"}"#),
            Some("a2"),
        ),
        sample.entry(
            47,
            returns(
                "a1",
                "Filed **14 receipts** from 2025:\n\n- ACME GmbH: 9\n- Globex: 5",
                false,
            ),
            None,
        ),
        sample.entry(
            49,
            says(
                Author::Claude,
                "The 2025 receipts are filed by vendor. I stopped the 2026 pass when you asked; it hadn't moved anything yet.",
            ),
            None,
        ),
    ]
}

/// The open Task's model.
fn task(main: &Entity<MainWindow>, cx: &mut HeadlessAppContext) -> Entity<TaskModel> {
    cx.update(|cx| {
        main.read(cx)
            .task_view()
            .map(|view| view.read(cx).model().clone())
            .unwrap()
    })
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let models = tempfile::tempdir().unwrap();
    cx.update(|cx| dictation::install(models.path(), cx));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            app.select(Some(task_id(1)), cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(1000.)), |window, cx| {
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
    let (status, running, opened): (_, &[&str], &[&str]) = match scene {
        Scene::Working => (TaskStatus::Working, &["a2"], &["a2"]),
        Scene::Done => (TaskStatus::Idle, &[], &["a1"]),
    };
    let model = task(&main, &mut cx);
    cx.update(|cx| {
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: history(scene),
                    state: Box::new(TaskState {
                        task: concierge_client::TaskInfo {
                            status: status.clone(),
                            ..tasks().remove(0)
                        },
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                        questions: Vec::new(),
                        options: ClaudeOptions::default(),
                        context_window: None,
                        subagents: running.iter().map(|&call| call.to_owned()).collect(),
                        held: Vec::new(),
                        waiting: Vec::new(),
                        sharing: concierge_client::Sharing::default(),
                        typing: Vec::new(),
                    }),
                },
                cx,
            );
            model.receive(TaskFeed::Update(Update::Status { status }), cx);
        });
        let view = main.read(cx).task_view().unwrap().clone();
        view.update(cx, |view, cx| {
            for call in opened {
                view.toggle_tool(call, cx);
            }
        });
    });
    cx.run_until_parked();
    let _first = cx.capture_screenshot(window.into()).unwrap();
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(50));
        cx.run_until_parked();
    }
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_subagents() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots");
    std::fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Working, "subagents-working"),
        (Scene::Done, "subagents-done"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
