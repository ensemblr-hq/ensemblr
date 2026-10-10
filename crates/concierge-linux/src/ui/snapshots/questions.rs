//! Claude's Questions in the states a person should look at: a single
//! choice whose focused option previews code, a multi-select Question with
//! two options and "Other" chosen, the review before sending, the Quick
//! panel asking, and the answered Questions in the history.

use std::path::Path;

use concierge_client::{
    AnsweredQuestion, Author, ClaudeOptions, Entry, EntryKind, Question, QuestionOption,
    QuestionPrompt, TaskInfo, TaskListEvent, TaskState, TaskStatus, Update,
};
use gpui::{AppContext as _, Entity, HeadlessAppContext, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{entry, headless_app, projects, task_id, tasks};
use crate::model::question::Step;
use crate::state::app::ListFeed;
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::main_window::MainWindow;
use crate::ui::quick_panel::{ASKING_HEIGHT, QuickPanel, WIDTH};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// The first of three Questions, a single choice whose focused option
    /// previews its layout as code.
    Single,
    /// The second, multi-select, with two options and "Other" chosen.
    Multi,
    /// The review of all three, one left unanswered, one with a note.
    Review,
    /// The history after the user answered.
    Answered,
}

fn option(label: &str, description: &str, preview: Option<&str>) -> QuestionOption {
    QuestionOption {
        label: label.to_owned(),
        description: description.to_owned(),
        preview: preview.map(str::to_owned),
        recommended: label.ends_with("(Recommended)"),
    }
}

/// What Claude asks before writing up the March invoices.
fn prompt() -> QuestionPrompt {
    QuestionPrompt {
        request: "ask-1".to_owned(),
        questions: vec![
            Question {
                question: "How should the summary for your accountant be laid out?".to_owned(),
                header: "Layout".to_owned(),
                multi_select: false,
                options: vec![
                    option(
                        "One table (Recommended)",
                        "Every invoice in one table, the total underneath",
                        Some(
                            "```markdown\n# March 2026\n\n| Vendor    | Amount    |\n| --------- | --------: |\n| ACME GmbH | €1,240.00 |\n| Linear    |    €96.00 |\n| Figma     |    €45.00 |\n| Hetzner   |    €38.12 |\n\n**Total: €1,419.12**\n```",
                        ),
                    ),
                    option(
                        "By category",
                        "Software, hosting and services under their own headings",
                        Some(
                            "```markdown\n## Software\n- Linear: €96.00\n- Figma: €45.00\n\n## Hosting\n- Hetzner: €38.12\n```",
                        ),
                    ),
                    option("Plain list", "One line per invoice, nothing else", None),
                ],
            },
            Question {
                question: "What should go in it besides the invoices?".to_owned(),
                header: "Extras".to_owned(),
                multi_select: true,
                options: vec![
                    option(
                        "VAT breakdown",
                        "The tax on each invoice in its own column",
                        None,
                    ),
                    option("Due dates", "When each invoice has to be paid", None),
                    option("PDF links", "A link to each invoice's file", None),
                ],
            },
            Question {
                question: "Where should I save it?".to_owned(),
                header: "Location".to_owned(),
                multi_select: false,
                options: vec![
                    option(
                        "Next to the PDFs (Recommended)",
                        "Invoices/2026-03/march-summary.md",
                        None,
                    ),
                    option("Scratch only", "Keep it out of your Folders", None),
                ],
            },
        ],
    }
}

/// The open Task's history up to Claude asking.
fn history(answered: bool) -> Vec<Entry> {
    let mut history = vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: "Write up March's invoices for my accountant.".to_owned(),
                attachments: Vec::new(),
            },
        ),
        entry(
            2,
            EntryKind::Message {
                author: Author::Claude,
                text: "I found four invoices for March. A few questions before I write it up."
                    .to_owned(),
                attachments: Vec::new(),
            },
        ),
        entry(
            3,
            EntryKind::ToolCall {
                call: "toolu_ask".to_owned(),
                tool: "AskUserQuestion".to_owned(),
                input: "{}".to_owned(),
            },
        ),
    ];
    if answered {
        history.extend([
            entry(
                4,
                EntryKind::Questions {
                    call: Some("toolu_ask".to_owned()),
                    questions: vec![
                        AnsweredQuestion {
                            header: "Layout".to_owned(),
                            question: "How should the summary for your accountant be laid out?"
                                .to_owned(),
                            answer: Some("One table (Recommended)".to_owned()),
                            notes: Some("She likes the total at the top".to_owned()),
                        },
                        AnsweredQuestion {
                            header: "Extras".to_owned(),
                            question: "What should go in it besides the invoices?".to_owned(),
                            answer: Some("VAT breakdown, PDF links, Payment status".to_owned()),
                            notes: None,
                        },
                        AnsweredQuestion {
                            header: "Location".to_owned(),
                            question: "Where should I save it?".to_owned(),
                            answer: None,
                            notes: None,
                        },
                    ],
                    declined: false,
                },
            ),
            entry(
                5,
                EntryKind::ToolResult {
                    call: "toolu_ask".to_owned(),
                    output: "User has answered your questions".to_owned(),
                    failed: false,
                },
            ),
            entry(
                6,
                EntryKind::Message {
                    author: Author::Claude,
                    text: "Got it: one table with the total on top, VAT and links to the PDFs, \
                           and a column for whether each invoice is paid."
                        .to_owned(),
                    attachments: Vec::new(),
                },
            ),
        ]);
    }
    history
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

/// Answers the way the scene shows them.
fn answer(scene: Scene, model: &Entity<TaskModel>, cx: &mut HeadlessAppContext) {
    cx.update(|cx| {
        model.update(cx, |model, cx| {
            model.edit_answers(
                |form| match scene {
                    Scene::Single | Scene::Answered => {}
                    Scene::Multi | Scene::Review => {
                        form.press_number(1);
                        form.open_note();
                        form.set_notes("She likes the total at the top");
                        form.go_to(Step::Question(1));
                        form.press_number(1);
                        form.press_number(3);
                        form.focus_on(3);
                        form.set_other("Payment status");
                        if matches!(scene, Scene::Review) {
                            form.go_to(Step::Review);
                        }
                    }
                },
                cx,
            );
        });
    });
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let models = tempfile::tempdir().unwrap();
    cx.update(|cx| crate::state::dictation::install(models.path(), cx));
    let asking = !matches!(scene, Scene::Answered);
    let status = if asking {
        TaskStatus::AwaitingAnswer
    } else {
        TaskStatus::Idle
    };
    let info = TaskInfo {
        status: status.clone(),
        title: Some("Write up the March invoices".to_owned()),
        ..tasks().remove(0)
    };
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            let mut listed = tasks();
            listed[0] = info.clone();
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(listed)), cx);
            app.projects_loaded(projects(), cx);
            app.select(Some(task_id(1)), cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(900.)), |window, cx| {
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
    let model = task(&main, &mut cx);
    cx.update(|cx| {
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: history(!asking),
                    state: Box::new(TaskState {
                        task: info,
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                        questions: if asking { vec![prompt()] } else { Vec::new() },
                        options: ClaudeOptions::default(),
                    }),
                },
                cx,
            );
            model.receive(TaskFeed::Update(Update::Status { status }), cx);
        });
    });
    answer(scene, &model, &mut cx);
    cx.run_until_parked();
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

/// The Quick panel asking one Question whose options preview a drawing.
fn render_quick_panel(mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let mut panel = None;
    let window = cx
        .open_window(size(px(WIDTH), px(ASKING_HEIGHT)), |window, cx| {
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
    cx.update(|cx| {
        let chat = cx.new(|cx| TaskModel::new(task_id(2), app.clone(), cx));
        chat.update(cx, |chat, cx| {
            chat.receive(
                TaskFeed::Attached {
                    history: vec![
                        entry(
                            1,
                            EntryKind::Message {
                                author: Author::User,
                                text: "Make me a header for the newsletter".to_owned(),
                                attachments: Vec::new(),
                            },
                        ),
                        entry(
                            2,
                            EntryKind::Message {
                                author: Author::Claude,
                                text: "Happy to. Which layout do you have in mind?".to_owned(),
                                attachments: Vec::new(),
                            },
                        ),
                    ],
                    state: Box::new(TaskState {
                        task: TaskInfo {
                            status: TaskStatus::AwaitingAnswer,
                            ..tasks().remove(1)
                        },
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                        questions: vec![QuestionPrompt {
                            request: "ask-2".to_owned(),
                            questions: vec![Question {
                                question: "Which layout should the header use?".to_owned(),
                                header: "Header".to_owned(),
                                multi_select: false,
                                options: vec![
                                    option(
                                        "Logo left (Recommended)",
                                        "The logo beside the issue's title",
                                        Some(
                                            "┌──────────────────────────────┐\n│ [logo]  The Weekly · No. 12  │\n├──────────────────────────────┤\n│ Lead story                   │\n└──────────────────────────────┘",
                                        ),
                                    ),
                                    option(
                                        "Centred",
                                        "The logo above a centred title",
                                        Some(
                                            "┌──────────────────────────────┐\n│            [logo]            │\n│     The Weekly · No. 12      │\n├──────────────────────────────┤\n│ Lead story                   │\n└──────────────────────────────┘",
                                        ),
                                    ),
                                ],
                            }],
                        }],
                        options: ClaudeOptions::default(),
                    }),
                },
                cx,
            );
        });
        let state = panel.read(cx).state().clone();
        state.update(cx, |state, cx| {
            state.show("Make me a header for the newsletter", chat, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|cx| panel.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_questions() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    std::fs::create_dir_all(&directory).unwrap();
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        for (scene, name) in [
            (Scene::Single, "questions-single"),
            (Scene::Multi, "questions-multi"),
            (Scene::Review, "questions-review"),
            (Scene::Answered, "questions-answered"),
        ] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
        render_quick_panel(
            mode,
            &directory.join(format!("quick-question-{suffix}.png")),
        );
    }
}
