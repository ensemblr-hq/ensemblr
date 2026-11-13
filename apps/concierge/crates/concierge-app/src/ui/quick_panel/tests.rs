//! The panel's Enter: the box's sends the question, and one in a field of
//! Claude's Questions is the card's. Its height fits an answer.

use concierge_client::{
    Author, ClaudeOptions, Entry, EntryId, EntryKind, Question, QuestionOption, QuestionPrompt,
    TaskInfo, TaskState, TaskStatus, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, MachineId, TaskId};
use std::path::PathBuf;

use gpui::{
    AppContext as _, ClipboardItem, Entity, Focusable as _, TestAppContext, VisualTestContext,
};
use gpui_component::input::Paste;
use tokio::runtime::Runtime;

use super::{EXPANDED_HEIGHT, QuickPanel};
use crate::clipboard;
use crate::model::question::{QuestionForm, Step};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::task::{TaskFeed, TaskModel};

const CHAT: &str = "0190f0e2-6c1e-7b1a-9f00-000000000002";

fn question(header: &str) -> Question {
    Question {
        question: format!("Which {header}?"),
        header: header.to_owned(),
        multi_select: false,
        options: ["Summary", "Full report"]
            .into_iter()
            .map(|label| QuestionOption {
                label: label.to_owned(),
                description: String::new(),
                preview: None,
                recommended: false,
            })
            .collect(),
    }
}

/// A Chat waiting on two Questions, with no daemon behind it.
pub(crate) fn asking_chat(app: &Entity<AppState>, cx: &mut VisualTestContext) -> Entity<TaskModel> {
    chat(app, true, cx)
}

/// A Chat, waiting on two Questions when `asking`, else done; with no daemon
/// behind it.
pub(crate) fn chat(
    app: &Entity<AppState>,
    asking: bool,
    cx: &mut VisualTestContext,
) -> Entity<TaskModel> {
    chat_with(app, asking, Vec::new(), cx)
}

/// [`chat`], its history `history`.
fn chat_with(
    app: &Entity<AppState>,
    asking: bool,
    history: Vec<Entry>,
    cx: &mut VisualTestContext,
) -> Entity<TaskModel> {
    let id = CHAT.parse::<TaskId>().unwrap();
    let chat = cx.new(|cx| TaskModel::new(id, app.clone(), cx));
    chat.update(cx, |chat, cx| {
        chat.receive(
            TaskFeed::Attached {
                history,
                state: Box::new(TaskState {
                    task: TaskInfo {
                        id,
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
                        status: if asking {
                            TaskStatus::AwaitingAnswer
                        } else {
                            TaskStatus::Idle
                        },
                        created: 0,
                        last_activity: 0,
                        place: 0,
                        places: Vec::new(),
                        account: concierge_core::AccountChoice::ThisMachineOnly,
                        can_change_account: false,
                        ensemblr_projects: Vec::new(),
                    },
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: if asking {
                        vec![QuestionPrompt {
                            request: "q1".to_owned(),
                            questions: vec![question("format"), question("length")],
                        }]
                    } else {
                        Vec::new()
                    },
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
    chat
}

/// The panel in a window of its own.
fn panel(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<QuickPanel>,
    &mut VisualTestContext,
    Runtime,
) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
    let mut panel = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| QuickPanel::new(app.clone(), window, cx));
        panel = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    cx.run_until_parked();
    (app, panel.unwrap(), cx, runtime)
}

#[gpui::test]
fn enter_in_a_question_field_answers_it_and_sends_nothing(cx: &mut TestAppContext) {
    let (app, panel, cx, _runtime) = panel(cx);
    let chat = asking_chat(&app, cx);
    panel.update(cx, |panel, cx| {
        let state = panel.state().clone();
        state.update(cx, |state, cx| {
            state.show("Make me a report", chat.clone(), cx);
        });
    });
    cx.run_until_parked();
    let card = panel.read_with(cx, |panel, _| panel.questions.clone().unwrap());
    let step = |cx: &VisualTestContext| {
        chat.read_with(cx, |chat, _| chat.question_form().map(QuestionForm::step))
    };
    assert_eq!(step(cx), Some(Step::Question(0)));
    // A word in the box, which a stolen Enter would send.
    cx.update(|window, cx| {
        let composer = panel.read(cx).composer.clone();
        composer.update(cx, |composer, cx| composer.set_value("draft", window, cx));
    });

    cx.update(|window, cx| {
        let other = card.read(cx).field(false).read(cx).focus_handle(cx);
        window.focus(&other, cx);
    });
    cx.run_until_parked();
    cx.simulate_input("A summary");
    cx.simulate_keystrokes("enter");

    assert_eq!(step(cx), Some(Step::Question(1)));
    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.composer.read(cx).value().as_ref(), "draft");
        assert_ne!(panel.state().read(cx).question(), Some("draft"));
    });
}

#[gpui::test]
fn enter_in_the_box_sends_the_question(cx: &mut TestAppContext) {
    let (_app, panel, cx, _runtime) = panel(cx);

    cx.simulate_input("Summarise my week");
    cx.simulate_keystrokes("enter");

    panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.state().read(cx).question(), Some("Summarise my week"));
    });
}

#[gpui::test]
fn a_paste_in_a_question_field_attaches_nothing_to_the_panel(cx: &mut TestAppContext) {
    let copied = vec![PathBuf::from("/home/me/report.pdf")];
    let pictures = tempfile::tempdir().unwrap();
    let listed = copied.clone();
    cx.update(|cx| clipboard::install(pictures.path(), move || Some(listed.clone()), cx));
    let (app, panel, cx, _runtime) = panel(cx);
    let chat = asking_chat(&app, cx);
    panel.update(cx, |panel, cx| {
        let state = panel.state().clone();
        state.update(cx, |state, cx| {
            state.show("Make me a report", chat.clone(), cx);
        });
    });
    cx.run_until_parked();
    let card = panel.read_with(cx, |panel, _| panel.questions.clone().unwrap());
    let attached = |cx: &VisualTestContext| {
        panel.read_with(cx, |panel, cx| {
            panel.state().read(cx).attachments().to_vec()
        })
    };
    let paste = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string("/home/me/report.pdf".to_owned()));
        });
        cx.dispatch_action(Paste);
        cx.run_until_parked();
    };

    cx.update(|window, cx| {
        let other = card.read(cx).field(false).read(cx).focus_handle(cx);
        window.focus(&other, cx);
    });
    cx.run_until_parked();
    paste(cx);
    assert_eq!(attached(cx), Vec::<PathBuf>::new());

    // The box's own paste still attaches what was copied.
    cx.update(|window, cx| {
        let composer = panel.read(cx).composer.read(cx).focus_handle(cx);
        window.focus(&composer, cx);
    });
    cx.run_until_parked();
    paste(cx);
    assert_eq!(attached(cx), copied);
}

#[gpui::test]
fn the_panel_fits_a_short_answer_and_scrolls_a_long_one_at_its_ceiling(cx: &mut TestAppContext) {
    let (app, panel, cx, _runtime) = panel(cx);
    let asked = Entry {
        id: EntryId {
            machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa"
                .parse::<MachineId>()
                .unwrap(),
            sequence: 1,
        },
        at: 0,
        kind: EntryKind::Message {
            author: Author::User,
            text: "What's due?".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        },
        subagent: None,
    };
    let chat = chat_with(&app, false, vec![asked], cx);
    panel.update(cx, |panel, cx| {
        let state = panel.state().clone();
        state.update(cx, |state, cx| state.show("What's due?", chat.clone(), cx));
    });
    let answer = |text: String, cx: &mut VisualTestContext| {
        chat.update(cx, |chat, cx| {
            chat.receive(TaskFeed::Update(Update::Text { delta: text }), cx);
        });
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
        }
        panel.read_with(cx, |panel, _| f32::from(panel.fitted_height()))
    };

    let short = answer("Two invoices, both due Friday.".to_owned(), cx);
    assert!(
        short > 100. && short < EXPANDED_HEIGHT - 100.,
        "a short answer fits: {short}"
    );
    let long = answer("\n\nAnother line of the answer.".repeat(40), cx);
    assert!(
        (long - EXPANDED_HEIGHT).abs() < 0.5,
        "a long one stops at the ceiling: {long}"
    );
}
