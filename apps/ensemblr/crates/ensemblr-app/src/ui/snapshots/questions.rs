//! The questionnaire's scenes (phase 12, Builder C): what
//! `ensemblr_ask_user_question` puts in front of the user, in the question
//! card that takes the composer's place. The daemon hands the card a
//! `PendingQuestion` exactly as a Harness's own Questions arrive, so these
//! are the card's limits as the control layer sets them: one to four
//! Questions, two to six options, a label of up to 80 characters and a
//! header trimmed at 64.

use std::sync::Arc;

use ensemblr_client::{PendingQuestion, SessionDetail, SessionState};
use ensemblr_core::timeline::{EntryKind, QuestionChoice, QuestionItem};
use ensemblr_ui::question::Staged::{self, Press};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

mod answered;

use super::chat::{fixtures, timeline};
use super::{Chromes, Scene};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// The longest option label the control layer takes.
const LABEL_MAX: usize = 80;
/// The longest header it keeps.
const HEADER_MAX: usize = 64;

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    let mut scenes = vec![
        scene("questionnaire-two", two),
        scene("questionnaire-paged", paged),
        scene("questionnaire-multi", multi),
        scene("questionnaire-review", review),
        scene("questionnaire-longest", longest),
        scene("question-preview", preview),
    ];
    scenes.extend(answered::scenes());
    scenes
}

/// An option with what picking it means.
fn choice(label: &str, description: &str) -> QuestionChoice {
    QuestionChoice {
        label: label.to_owned(),
        description: description.to_owned(),
        preview: None,
    }
}

/// An option that shows `preview` beside it, a trailing "(Recommended)" and
/// all.
fn previewed(label: &str, preview: &str) -> QuestionChoice {
    QuestionChoice {
        preview: Some(preview.to_owned()),
        ..choice(label, "")
    }
}

/// A Question that takes one answer.
fn question(header: &str, question: &str, options: Vec<QuestionChoice>) -> QuestionItem {
    QuestionItem {
        header: header.to_owned(),
        question: question.to_owned(),
        multi_select: false,
        options,
    }
}

/// The four decisions an orchestrator gathered from its sub-agents'
/// reports, asked in one round.
fn four() -> Vec<QuestionItem> {
    vec![
        question(
            "Store",
            "Where should the timeline's attachments live once a Session closes?",
            vec![
                choice(
                    "In the store",
                    "One SQLite file per Machine; copies travel with a sync.",
                ),
                choice(
                    "Beside the worktree",
                    "Under .context/attachments, removed with the Workspace.",
                ),
                choice(
                    "Both",
                    "The store keeps a copy; the worktree keeps the file.",
                ),
            ],
        ),
        question(
            "Retention",
            "How long should a closed Session's transcript stay searchable?",
            vec![
                choice("30 days", "Matches the compute queue's log retention."),
                choice(
                    "Until the Workspace is archived",
                    "Nothing expires on a timer.",
                ),
                choice("Forever", "The store grows by about 2 MB a busy day."),
            ],
        ),
        question(
            "Naming",
            "Which name should a sub-agent's tab take?",
            vec![
                choice("The title its parent gave", "Set once, at spawn."),
                choice(
                    "Its own first summary",
                    "It may rename itself with set_name.",
                ),
            ],
        ),
        question(
            "Rollout",
            "Ship the new layout behind a setting, or for everyone in 0.3?",
            vec![
                choice("Behind a setting", "Off by default until 0.3.1."),
                choice("For everyone", "One migration at the first start of 0.3."),
            ],
        ),
    ]
}

/// One Question, two options: the card's smallest shape.
fn two(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let migrate = question(
        "Migration",
        "Run the store migration now, or after the 0.3 release?",
        vec![
            choice("Now", "Sessions written today read back in the new layout."),
            choice(
                "After the release",
                "0.3 ships on the old layout; 0.3.1 migrates.",
            ),
        ],
    );
    card_scene(vec![migrate], &[], chrome, window, cx)
}

/// The second of four Questions, the first answered.
fn paged(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    card_scene(four(), &[Press("2")], chrome, window, cx)
}

/// One Question that takes several answers, two picked.
fn multi(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let checks = QuestionItem {
        multi_select: true,
        ..question(
            "Checks",
            "Which checks should block the merge on this branch?",
            vec![
                choice("just check", "Every gate, on this Machine."),
                choice("Clippy", "Warnings are errors."),
                choice("rust-doctor", "No blocking finding."),
                choice("The Mac's signoff", "just mac-check on a pushed commit."),
                choice("The bench", "ADR 0108's budgets; needs a quiet machine."),
            ],
        )
    };
    card_scene(vec![checks], &[Press("1"), Press("3")], chrome, window, cx)
}

/// One Question whose options each show a drawing or code, one recommended.
fn preview(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let layout = question(
        "Layout",
        "Which layout should the Board keep at 960 wide?",
        vec![
            previewed(
                "Columns (Recommended)",
                "┌──────┬──────┬──────┐\n│ Todo │ Doing│ Done │\n│ ▪    │ ▪    │ ▪    │\n└──────┴──────┴──────┘",
            ),
            previewed(
                "Rows",
                "```rust\nfn rows() -> Board {\n    Board::stacked()\n}\n```",
            ),
        ],
    );
    card_scene(vec![layout], &[], chrome, window, cx)
}

/// Every one of four Questions answered, on the review before sending.
fn review(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let steps = [Press("2"), Press("1"), Press("1"), Press("2")];
    card_scene(four(), &steps, chrome, window, cx)
}

/// The limits: four Questions with headers at 64 characters, six options,
/// one label at 80.
fn longest(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let headers = [
        "Where a closed Session's attachments live, and who keeps a copy.",
        "How long a closed Session's transcript stays in the search index",
        "Which name a sub-agent's chat tab takes if its parent names none",
        "Whether the new layout ships behind a setting or to everyone now",
    ];
    let label = "Keep the old JSONL transcripts readable for a release, then delete them at start";
    debug_assert!(
        headers
            .iter()
            .all(|header| header.chars().count() == HEADER_MAX)
    );
    debug_assert_eq!(label.chars().count(), LABEL_MAX);
    let mut questions = four();
    for (question, header) in questions.iter_mut().zip(headers) {
        header.clone_into(&mut question.header);
    }
    if let Some(first) = questions.first_mut() {
        first.options = vec![
            choice(label, "Nothing is lost if 0.3 has to be rolled back."),
            choice(
                "In the store",
                "One SQLite file per Machine; copies travel with a sync.",
            ),
            choice(
                "Beside the worktree",
                "Under .context/attachments, removed with the Workspace.",
            ),
            choice(
                "Both",
                "The store keeps a copy; the worktree keeps the file.",
            ),
            choice("Nowhere", ""),
            choice(
                "Ask the user each time a Session closes",
                "A question like this one, once per Session.",
            ),
        ];
    }
    card_scene(questions, &[], chrome, window, cx)
}

/// The Main window on the crowded fixtures, its open tab waiting on
/// `questions`, the card's keys pressed as `steps` and the keyboard on it.
fn card_scene(
    questions: Vec<QuestionItem>,
    steps: &[Staged],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let (rows, detail) = waiting(questions);
    let app = cx.new(|_| timeline::app(SessionState::AwaitingAnswer));
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let chat = main.read(cx).chat().clone();
    if let Some(tabs) = chat.read(cx).current().cloned() {
        let session = fixtures::session();
        let timeline =
            cx.new(|_| SessionTimeline::with_rows(session, rows, Vec::new(), Some(detail)));
        tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx));
    }
    chat.update(cx, |chat, cx| chat.build_views(window, cx));
    if let Some(card) = chat.read(cx).questions().cloned() {
        card.update(cx, |card, cx| card.stage(steps, window, cx));
    }
    main.into()
}

/// The rows of a turn that asked `questions`, and the detail that holds
/// them pending.
fn waiting(questions: Vec<QuestionItem>) -> (Vec<Row>, SessionDetail) {
    let asked = fixtures::entry(
        2,
        1,
        EntryKind::QuestionAsked {
            request: "ask-2".to_owned(),
            questions: questions.clone(),
        },
    );
    let rows = vec![
        fixtures::prompt(
            1,
            1,
            "Fan the store redesign out, then ask me what the reports leave open.",
        ),
        Row::Entry(Arc::new(EntryRow {
            entry: asked,
            followers: Vec::new(),
            steps: Vec::new(),
        })),
    ];
    let detail = SessionDetail {
        questions: vec![PendingQuestion {
            request: "ask-2".to_owned(),
            questions,
            parent_call: None,
        }],
        ..fixtures::idle_detail()
    };
    (rows, detail)
}
