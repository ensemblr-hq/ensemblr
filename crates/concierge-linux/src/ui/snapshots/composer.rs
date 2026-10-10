//! The composer in the Main window, in the states a person should look at:
//! the "/" popup, the "@" popup with Attachments waiting to go, and the
//! speech model downloading. The history ends with a message the user sent
//! with Attachments.

use std::path::Path;
use std::sync::Arc;

use concierge_client::{
    Author, ClaudeOptions, CommandOption, Entry, EntryKind, FileMatch, ModelOption, Place,
    TaskState,
};
use gpui::{AppContext as _, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{entry, headless_app, history, projects, task_id, tasks};
use crate::state::dictation::{self, Phase, Progress};
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

/// What the composer shows.
#[derive(Clone, Copy)]
enum Scene {
    /// "/co" typed: the slash commands that match.
    Commands,
    /// Two Attachments, and "@inv" typed: the files that match.
    Files,
    /// The speech model a third of the way down.
    Download,
}

fn command(name: &str, description: &str, argument_hint: &str) -> CommandOption {
    CommandOption {
        name: name.to_owned(),
        description: description.to_owned(),
        argument_hint: argument_hint.to_owned(),
    }
}

fn options() -> ClaudeOptions {
    ClaudeOptions {
        models: vec![
            ModelOption {
                value: "default".to_owned(),
                display_name: "Default (recommended)".to_owned(),
                description: "Claude Code's own pick for this account".to_owned(),
                thinking_levels: None,
            },
            ModelOption {
                value: "opus".to_owned(),
                display_name: "Opus".to_owned(),
                description: "The most capable, for complex work".to_owned(),
                thinking_levels: None,
            },
        ],
        commands: vec![
            command(
                "compact",
                "Clear the history but keep a summary of it",
                "[instructions]",
            ),
            command("context", "Show how full the context window is", ""),
            command("cost", "Show what this session has cost so far", ""),
            command("doctor", "Check the Claude Code installation", ""),
            command("review", "Review a pull request", "<number>"),
        ],
    }
}

fn found(shown: &str, place: Place) -> FileMatch {
    FileMatch {
        path: format!("/home/me/Documents/{shown}").into(),
        place,
        shown: shown.to_owned(),
        mention: shown.to_owned(),
    }
}

/// The sample history, then a message the user sent with two Attachments.
fn history_with_attachments() -> Vec<Entry> {
    let mut entries = history();
    entries.push(entry(
        40,
        EntryKind::Message {
            author: Author::User,
            text: "Here are the two receipts that were missing.".to_owned(),
            attachments: vec![
                "/home/me/.local/share/concierge/scratch/attachments/hetzner-march.pdf".into(),
                "/home/me/.local/share/concierge/scratch/attachments/linear-receipt.png".into(),
            ],
        },
    ));
    entries
}

#[expect(
    clippy::too_many_lines,
    reason = "one scene per arm, each a few lines of setup"
)]
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let models = tempfile::tempdir().unwrap();
    let dictation = cx.update(|cx| dictation::install(models.path(), cx));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            app.select(Some(task_id(1)), cx);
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
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let composer = cx.update(|cx| {
        main.read(cx)
            .task_view()
            .unwrap()
            .read(cx)
            .composer()
            .clone()
    });
    cx.update(|cx| {
        let task = composer.read(cx).state().read(cx).task().clone();
        task.update(cx, |task, cx| {
            task.receive(
                TaskFeed::Attached {
                    history: history_with_attachments(),
                    state: Box::new(TaskState {
                        task: tasks().remove(0),
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                        questions: Vec::new(),
                        options: options(),
                    }),
                },
                cx,
            );
        });
    });
    match scene {
        Scene::Commands => {
            cx.update_window(window.into(), |_, window, cx| {
                composer.update(cx, |composer, cx| composer.type_text("/co", window, cx));
            })
            .unwrap();
        }
        Scene::Files => {
            cx.update(|cx| {
                composer.read(cx).state().clone().update(cx, |state, cx| {
                    state.add_attachments(
                        [
                            "/home/me/Documents/Invoices/acme-march.pdf".into(),
                            "/home/me/Pictures/whiteboard.jpg".into(),
                        ],
                        cx,
                    );
                });
            });
            cx.update_window(window.into(), |_, window, cx| {
                composer.update(cx, |composer, cx| {
                    composer.type_text("Compare these with @inv", window, cx);
                });
            })
            .unwrap();
            cx.update(|cx| {
                composer.read(cx).state().clone().update(cx, |state, cx| {
                    state.show_files(
                        vec![
                            found("Invoices/acme-march.pdf", Place::Folder),
                            found("Invoices/hetzner-march.pdf", Place::Folder),
                            found("invoice-summary.md", Place::Output),
                            found("Documents/Invoices/2025/inventory.xlsx", Place::Home),
                        ],
                        cx,
                    );
                });
            });
        }
        Scene::Download => {
            let progress = Arc::new(Progress::default());
            progress.set(31 * 1024 * 1024, 81_781_811);
            cx.update(|cx| {
                let owner = composer.entity_id();
                dictation.update(cx, |dictation, cx| {
                    dictation.stage(
                        Phase::Downloading {
                            progress,
                            ours: true,
                        },
                        owner,
                        cx,
                    );
                });
            });
        }
    }
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_composer() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/ui-snapshots");
    std::fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Commands, "composer-commands"),
        (Scene::Files, "composer-files"),
        (Scene::Download, "composer-download"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
