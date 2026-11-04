//! Claude's Questions in the states a person should look at, in the Main
//! window and the Quick panel, and the history after the user answered or
//! declined.

use std::path::Path;

use concierge_client::{
    Author, ClaudeOptions, EntryKind, QuestionPrompt, TaskInfo, TaskListEvent, TaskState,
    TaskStatus, Update,
};
use gpui::{AnyWindowHandle, AppContext as _, Entity, HeadlessAppContext, Pixels, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{entry, headless_app, projects, task_id, tasks};
use crate::model::question::{QuestionForm, Step};
use crate::state::app::ListFeed;
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::main_window::MainWindow;
use crate::ui::question::QuestionCard;
use crate::ui::quick_panel::{ASKING_HEIGHT, QuickPanel, WIDTH};

mod fixtures;

use self::fixtures::{Transcript, four_prompt, history, long_prompt, prompt, quick_prompt};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// The first of three Questions, a single choice whose focused option
    /// previews its layout as code.
    Single,
    /// The same with option 2 picked and the keyboard on option 3.
    Picked,
    /// "Other" typed in, its field with the keyboard.
    OtherTyped,
    /// An option picked and the note open, its field with the keyboard.
    NoteOpen,
    /// The second, multi-select, with two options and "Other" chosen.
    Multi,
    /// The review of all three, one left unanswered, one with a note.
    Review,
    /// The review after the answers didn't go out.
    Failed,
    /// A long Question with long option descriptions.
    Long,
    /// One Question with four options, one recommended, and previews.
    Four,
    /// The first Question in a narrow window: the preview goes under.
    Narrow,
    /// Four options with previews and the note open in a short window: the
    /// middle of the card scrolls, the keyboard's choice kept in view.
    Tight,
    /// The composer has the keyboard and a half-written message.
    Composing,
    /// The history after the user answered.
    Answered,
    /// The history after the user declined.
    Declined,
    /// The first Esc pressed: Decline turns red and the footer says to
    /// press Esc again.
    Armed,
}

impl Scene {
    fn prompt(self) -> Option<QuestionPrompt> {
        match self {
            Self::Answered | Self::Declined => None,
            Self::Long => Some(long_prompt()),
            Self::Four | Self::Tight => Some(four_prompt()),
            _ => Some(prompt()),
        }
    }

    const fn transcript(self) -> Transcript {
        match self {
            Self::Answered => Transcript::Answered,
            Self::Declined => Transcript::Declined,
            _ => Transcript::Asking,
        }
    }

    const fn width(self) -> f32 {
        match self {
            Self::Narrow | Self::Tight => 1_000.,
            _ => 1_280.,
        }
    }

    const fn height(self) -> f32 {
        match self {
            Self::Tight => 700.,
            _ => 900.,
        }
    }

    /// Answers the way the scene shows them.
    fn answer(self, form: &mut QuestionForm) {
        match self {
            Self::Picked => {
                form.pick(1);
                form.focus_on(2);
            }
            Self::OtherTyped => {
                form.focus_on(3);
                form.set_other("A short memo, no table");
            }
            Self::Tight => {
                form.pick(0);
                form.open_note();
                form.set_notes("She likes the total at the top");
                form.focus_on(3);
            }
            Self::NoteOpen => {
                form.pick(0);
                form.open_note();
                form.set_notes("She likes the total at the top");
            }
            Self::Multi | Self::Review | Self::Failed => {
                form.pick(0);
                form.open_note();
                form.set_notes("She likes the total at the top");
                form.go_to(Step::Question(1));
                form.pick(0);
                form.pick(2);
                form.focus_on(3);
                form.set_other("Payment status");
                if !matches!(self, Self::Multi) {
                    form.go_to(Step::Review);
                }
            }
            _ => {}
        }
    }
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

/// Opens the Main window on the Task the scene shows.
fn open(
    scene: Scene,
    mode: ThemeMode,
    cx: &mut HeadlessAppContext,
    app: &Entity<crate::state::app::AppState>,
) -> (Entity<MainWindow>, AnyWindowHandle) {
    let info = info(scene);
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            let mut listed = tasks();
            listed[0] = info;
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(listed)), cx);
            app.projects_loaded(projects(), cx);
            app.select(Some(task_id(1)), cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(scene.width()), px(scene.height())), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    (main.unwrap(), window.into())
}

fn info(scene: Scene) -> TaskInfo {
    let status = if scene.prompt().is_some() {
        TaskStatus::AwaitingAnswer
    } else {
        TaskStatus::Idle
    };
    TaskInfo {
        status,
        title: Some("Write up the March invoices".to_owned()),
        ..tasks().remove(0)
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let models = tempfile::tempdir().unwrap();
    cx.update(|cx| crate::state::dictation::install(models.path(), cx));
    let (main, window) = open(scene, mode, &mut cx, &app);
    let model = task(&main, &mut cx);
    if matches!(scene, Scene::Composing) {
        cx.update_window(window, |_, window, cx| {
            let view = main.read(cx).task_view().unwrap().clone();
            let composer = view.read(cx).composer().clone();
            composer.update(cx, |composer, cx| {
                composer.type_text("Also add the receipts from", window, cx);
                composer.focus(window, cx);
            });
        })
        .unwrap();
    }
    let status = info(scene).status;
    cx.update(|cx| {
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: history(scene.transcript()),
                    state: Box::new(TaskState {
                        task: info(scene),
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                        questions: scene.prompt().into_iter().collect(),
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
            model.receive(TaskFeed::Update(Update::Status { status }), cx);
            model.edit_answers(|form| scene.answer(form), cx);
            if matches!(scene, Scene::Failed) {
                // No daemon takes them, so they don't go out.
                model.send_answers(cx);
            }
        });
    });
    cx.run_until_parked();
    let field = match scene {
        Scene::OtherTyped => Some(false),
        Scene::NoteOpen => Some(true),
        _ => None,
    };
    if matches!(scene, Scene::Armed) {
        cx.update(|cx| {
            let view = main.read(cx).task_view().unwrap().clone();
            let card = view.read(cx).question_card().clone();
            card.update(cx, QuestionCard::arm_decline);
        });
    }
    if let Some(notes) = field {
        cx.update_window(window, |_, window, cx| {
            let view = main.read(cx).task_view().unwrap().clone();
            let field = view.read(cx).question_card().read(cx).field(notes);
            field.update(cx, |field, cx| field.focus(window, cx));
        })
        .unwrap();
    }
    // The card measures itself on its first frame and settles on the next.
    for _ in 0..3 {
        cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
    }
    let image = cx.capture_screenshot(window).unwrap();
    image.save(path).unwrap();
}

/// The Quick panel asking one Question whose options preview a drawing,
/// in a window as tall as the panel fits itself to.
fn render_quick_panel(mode: ThemeMode, path: &Path) {
    // A headless window doesn't lay out again when the panel resizes it, so
    // the panel first fits itself in the tallest window, then opens again
    // at the height it chose.
    let fitted = show_quick_panel(mode, px(ASKING_HEIGHT), |_, _| {});
    show_quick_panel(mode, fitted, |cx, window| {
        let image = cx.capture_screenshot(window).unwrap();
        image.save(path).unwrap();
    });
}

/// Opens the Quick panel `height` tall on a Chat whose Question waits, hands
/// the window to `look`, and returns the height the panel fitted itself to.
fn show_quick_panel(
    mode: ThemeMode,
    height: Pixels,
    look: impl FnOnce(&mut HeadlessAppContext, AnyWindowHandle),
) -> Pixels {
    let (mut cx, app, _runtime) = headless_app();
    let mut panel = None;
    let window = cx
        .open_window(size(px(WIDTH), height), |window, cx| {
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
            let message = |sequence, author, text: &str| {
                entry(
                    sequence,
                    EntryKind::Message {
                        author,
                        text: text.to_owned(),
                        attachments: Vec::new(),
                        mentions: Vec::new(),
                        sender: None,
                    },
                )
            };
            chat.receive(
                TaskFeed::Attached {
                    history: vec![
                        message(1, Author::User, "Make me a header for the newsletter"),
                        message(
                            2,
                            Author::Claude,
                            "Happy to. Which layout do you have in mind?",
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
                        questions: vec![quick_prompt()],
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
        let state = panel.read(cx).state().clone();
        state.update(cx, |state, cx| {
            state.show("Make me a header for the newsletter", chat, cx);
        });
    });
    for _ in 0..4 {
        cx.update(|cx| panel.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
    }
    look(&mut cx, window.into());
    cx.update(|cx| panel.read(cx).fitted_height())
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_questions() {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        for (scene, name) in [
            (Scene::Single, "questions-single"),
            (Scene::Picked, "questions-picked"),
            (Scene::OtherTyped, "questions-other"),
            (Scene::NoteOpen, "questions-note"),
            (Scene::Multi, "questions-multi"),
            (Scene::Review, "questions-review"),
            (Scene::Failed, "questions-failed"),
            (Scene::Long, "questions-long"),
            (Scene::Four, "questions-four"),
            (Scene::Narrow, "questions-narrow"),
            (Scene::Tight, "questions-tight"),
            (Scene::Composing, "questions-composing"),
            (Scene::Answered, "questions-answered"),
            (Scene::Declined, "questions-declined"),
            (Scene::Armed, "questions-decline-armed"),
        ] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
        render_quick_panel(
            mode,
            &directory.join(format!("quick-question-{suffix}.png")),
        );
    }
}
