//! The composer in the Main window, in the states a person should look at:
//! the "/" popup, the "@" popup with Attachments waiting to go, the speech
//! model downloading, and the model picker on a model and thinking level,
//! with its menu and a model's submenu of levels, and the context window
//! meter with room left and mostly full, with its panel; the Account chip
//! of a new Task on a Machine with two Accounts, and the strip that says a
//! message takes files from another Account. The history ends with a
//! message the user sent with Attachments.

use std::path::Path;
use std::sync::Arc;

use concierge_client::{
    Author, ClaudeOptions, Collaborator, CommandOption, ContextWindowUsage, Entry, EntryKind,
    FileMatch, FolderPlace, HeldMessage, ModelOption, Place, Sharing, TaskInfo, TaskState,
    TaskStatus,
};
use concierge_core::{AccountId, Harness, ThinkingLevel};
use gpui::{
    AnyWindowHandle, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div, px, size,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{ActiveTheme as _, Theme, ThemeMode, ThemeStyled as _, h_flex};

use super::{entry, headless_app, history, projects, task_id, tasks};
use crate::state::composer::ComposerState;
use crate::state::dictation::{self, DictationModel, Phase, Progress};
use crate::state::task::TaskFeed;
use crate::ui::composer::Composer;
use crate::ui::composer::context_window_meter::panel;
use crate::ui::composer::model_menu::{Running, level_menu, model_menu};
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
    /// The Task on Opus at High: the model picker says both.
    Model,
    /// The model picker's menu, and Opus's submenu of thinking levels
    /// beside it, as they drop down.
    ModelMenu,
    /// The Task left on Claude Code's model and level: the picker names
    /// the model and the level Claude Code runs it at.
    Defaults,
    /// The menus of [`Scene::Defaults`]: Claude Code's own pick checked,
    /// and its default row naming the level beside it.
    DefaultsMenu,
    /// A fifth of the context window used: the meter's ring in the
    /// muted colour.
    ContextWindow,
    /// The context window mostly full: the ring in the brand's orange.
    ContextWindowFull,
    /// The meter's panel, with room left and mostly full, side by side.
    ContextWindowPanel,
    /// Another Machine runs a turn in the Task: its mark in the header and
    /// under the history, and a message held for it.
    Elsewhere,
    /// The Task has a Folder this Machine hasn't mapped: the strip above the
    /// Composer.
    Unmapped,
    /// A new Task on a Machine with two Accounts: the Account chip beside
    /// the Harness chip, until the first message (ADR 0097).
    NewTaskAccount,
    /// A message with files from the personal Account about to reach the
    /// work Account's server: the strip above the Composer.
    Reach,
    /// The Task is shared with another Account (ADR 0066): who sent each
    /// message above its bubble, "Working on bo@example.com's message on
    /// desktop" in the header and under the history, and who is typing
    /// above the Composer.
    Shared,
    /// A prompt longer than the field's room: the field grown to two
    /// fifths of the window and scrolled to the caret at its end.
    Long,
}

/// The prompt in the [`Scene::Long`] scenes.
const LONG_PROMPT: &str = "Sort the March invoices into one summary I can send to my accountant.

For each invoice note:
- the date and the vendor
- the total, and the VAT on its own line
- whether it is paid, from the bank statements

Group them by category: travel, office, software and other.
Flag anything over CHF 500, any vendor that appears twice, and totals that don't add up.

Then write the summary as march-summary.md next to the PDFs:
one table per category with a total under each,
a grand total at the end,
and three lines on what needs my attention before I send it.

Keep the vendor names as they appear on the invoices.
Round to two decimals and use CHF throughout.
If an invoice is in another currency, convert it at the rate on its date and say which rate you used.
Leave the PDFs where they are.";

/// The other Account in the [`Scene::Shared`] scene.
const COLLABORATOR: &str = "bo@example.com";

/// The context window in the [`Scene::ContextWindow`] scenes.
const ROOM_LEFT: ContextWindowUsage = ContextWindowUsage {
    used: 38_748,
    window: 200_000,
};

/// The context window in the [`Scene::ContextWindowFull`] scenes.
const MOSTLY_FULL: ContextWindowUsage = ContextWindowUsage {
    used: 873_400,
    window: 1_000_000,
};

impl Scene {
    /// How full the Task's context window is in this scene.
    const fn context_window(self) -> Option<ContextWindowUsage> {
        match self {
            Self::ContextWindow => Some(ROOM_LEFT),
            Self::ContextWindowFull => Some(MOSTLY_FULL),
            _ => None,
        }
    }
}

/// The Task's model and thinking level in the [`Scene::Model`] scenes.
const MODEL: &str = "opus";
const LEVEL: ThinkingLevel = ThinkingLevel::High;

fn command(name: &str, description: &str, argument_hint: &str) -> CommandOption {
    CommandOption {
        name: name.to_owned(),
        description: description.to_owned(),
        argument_hint: argument_hint.to_owned(),
        terminal_only: false,
    }
}

pub(super) fn options() -> ClaudeOptions {
    ClaudeOptions {
        models: vec![
            ModelOption {
                value: "default".to_owned(),
                display_name: "Default (recommended)".to_owned(),
                description: "Opus 5.5 · Best for everyday, complex tasks".to_owned(),
                thinking_levels: Some(ThinkingLevel::ALL.to_vec()),
                is_default: false,
                default_level: Some(ThinkingLevel::High),
            },
            ModelOption {
                value: "opus".to_owned(),
                display_name: "Opus 5.5".to_owned(),
                description: "For complex work and everyday tasks".to_owned(),
                thinking_levels: Some(ThinkingLevel::ALL.to_vec()),
                is_default: true,
                default_level: Some(ThinkingLevel::High),
            },
            ModelOption {
                value: "sonnet".to_owned(),
                display_name: "Sonnet 5.5".to_owned(),
                description: "Most efficient for simpler tasks".to_owned(),
                thinking_levels: Some(vec![
                    ThinkingLevel::Low,
                    ThinkingLevel::Medium,
                    ThinkingLevel::High,
                ]),
                is_default: false,
                default_level: None,
            },
            ModelOption {
                value: "haiku".to_owned(),
                display_name: "Haiku 4.5".to_owned(),
                description: "Fastest for quick answers".to_owned(),
                thinking_levels: None,
                is_default: false,
                default_level: None,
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
            mentions: Vec::new(),
            sender: None,
        },
    ));
    entries
}

/// The history `scene` shows: the sample one with a message the user sent
/// with Attachments, which another Account sent in the [`Scene::Shared`]
/// scene.
fn scene_history(scene: Scene) -> Vec<Entry> {
    let mut entries = history_with_attachments();
    if matches!(scene, Scene::Shared)
        && let Some(Entry {
            kind: EntryKind::Message { sender, .. },
            ..
        }) = entries.last_mut()
    {
        *sender = Some(COLLABORATOR.to_owned());
    }
    entries
}

/// The Task the scene's composer belongs to.
fn scene_task(scene: Scene) -> TaskInfo {
    let on_model = matches!(scene, Scene::Model | Scene::ModelMenu);
    let mut info = tasks().remove(0);
    match scene {
        Scene::Elsewhere => {
            info.status = TaskStatus::Elsewhere {
                machine: "desktop".to_owned(),
                by: None,
            };
        }
        Scene::Shared => {
            info.status = TaskStatus::Elsewhere {
                machine: "desktop".to_owned(),
                by: Some(COLLABORATOR.to_owned()),
            };
        }
        Scene::NewTaskAccount => {
            info.can_change_harness = true;
            info.can_change_account = true;
            info.account = super::accounts::work();
        }
        Scene::Unmapped => {
            info.folders = vec!["/home/ada/Receipts".into()];
            info.places = vec![FolderPlace {
                folder: "/home/ada/Receipts".into(),
                here: None,
                attached_on: Some("desktop".to_owned()),
            }];
        }
        _ => {}
    }
    if on_model {
        info.model = Some(MODEL.to_owned());
        info.thinking_level = Some(LEVEL);
    }
    if matches!(scene, Scene::Defaults | Scene::DefaultsMenu) {
        info.model = None;
        info.thinking_level = None;
    }
    info
}

/// The state the scene's Task is attached with.
fn scene_state(scene: Scene, info: TaskInfo) -> TaskState {
    TaskState {
        task: info,
        last_entry: None,
        partial: None,
        prompts: Vec::new(),
        questions: Vec::new(),
        options: options(),
        context_window: scene.context_window(),
        subagents: Vec::new(),
        held: if matches!(scene, Scene::Elsewhere) {
            vec![HeldMessage {
                text: "Also add the March receipts.".to_owned(),
                attachments: Vec::new(),
            }]
        } else {
            Vec::new()
        },
        waiting: Vec::new(),
        sharing: if matches!(scene, Scene::Shared) {
            Sharing {
                collaborators: vec![Collaborator {
                    account: "0190f0e2-6c1e-7b1a-9f00-0000000000cc"
                        .parse::<AccountId>()
                        .unwrap(),
                    email: COLLABORATOR.to_owned(),
                }],
                ..Sharing::default()
            }
        } else {
            Sharing::default()
        },
        typing: if matches!(scene, Scene::Shared) {
            vec![COLLABORATOR.to_owned()]
        } else {
            Vec::new()
        },
    }
}

/// Types, attaches or starts what the scene shows in the composer.
fn stage(
    scene: Scene,
    cx: &mut gpui::HeadlessAppContext,
    window: AnyWindowHandle,
    composer: &Entity<Composer>,
    dictation: &Entity<DictationModel>,
) {
    match scene {
        Scene::Commands => {
            cx.update_window(window, |_, window, cx| {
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
            cx.update_window(window, |_, window, cx| {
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
        Scene::Model
        | Scene::ModelMenu
        | Scene::Defaults
        | Scene::DefaultsMenu
        | Scene::ContextWindow
        | Scene::ContextWindowFull
        | Scene::ContextWindowPanel
        | Scene::Elsewhere
        | Scene::Shared
        | Scene::NewTaskAccount
        | Scene::Unmapped => {}
        Scene::Long => {
            cx.update_window(window, |_, window, cx| {
                composer.update(cx, |composer, cx| {
                    composer.type_text(LONG_PROMPT, window, cx);
                });
            })
            .unwrap();
        }
        Scene::Reach => {
            cx.update(|cx| {
                composer.read(cx).state().clone().update(cx, |state, cx| {
                    state.show_reach(
                        "This message takes 2 files from ada@home.example to \
                         sync.lovelace-labs.example.",
                        cx,
                    );
                });
            });
        }
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let models = tempfile::tempdir().unwrap();
    let dictation = cx.update(|cx| dictation::install(models.path(), cx));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            if matches!(scene, Scene::NewTaskAccount | Scene::Reach) {
                app.take_in_accounts(&super::accounts::entries(), cx);
                app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
            }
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
    let info = scene_task(scene);
    cx.update(|cx| {
        let task = composer.read(cx).state().read(cx).task().clone();
        task.update(cx, |task, cx| {
            task.receive(
                TaskFeed::Attached {
                    history: scene_history(scene),
                    state: Box::new(scene_state(scene, info)),
                },
                cx,
            );
        });
    });
    stage(scene, &mut cx, window.into(), &composer, &dictation);
    let shot: AnyWindowHandle = match scene {
        Scene::ModelMenu | Scene::DefaultsMenu => {
            let state = cx.update(|cx| composer.read(cx).state().clone());
            menus_window(&mut cx, &state, scene)
        }
        Scene::ContextWindowPanel => panels_window(&mut cx),
        _ => window.into(),
    };
    cx.run_until_parked();
    let image = cx.capture_screenshot(shot).unwrap();
    image.save(path).unwrap();
}

/// The model picker's menu and Opus's submenu, side by side.
struct ModelMenus {
    models: Entity<PopupMenu>,
    levels: Entity<PopupMenu>,
}

impl Render for ModelMenus {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .size_full()
            .items_start()
            .gap_2()
            .p_6()
            .bg(cx.theme().background)
            .child(self.models.clone())
            .child(self.levels.clone())
    }
}

/// A window with the menus `state`'s model picker drops down, and the
/// submenu of the model the Task runs on in `scene`.
fn menus_window(
    cx: &mut gpui::HeadlessAppContext,
    state: &Entity<ComposerState>,
    scene: Scene,
) -> AnyWindowHandle {
    let (value, running) = match scene {
        Scene::DefaultsMenu => ("default", Running(None)),
        _ => (MODEL, Running(Some(LEVEL))),
    };
    let opus = options()
        .models
        .into_iter()
        .find(|model| model.value == value)
        .unwrap();
    cx.open_window(size(px(680.), px(460.)), |window, cx| {
        let models = PopupMenu::build(window, cx, |menu, window, cx| {
            model_menu(menu, state, window, cx)
        });
        let levels = PopupMenu::build(window, cx, |menu, window, cx| {
            level_menu(
                menu,
                &opus,
                Harness::ClaudeCode,
                Some(running),
                state,
                window,
                cx,
            )
        });
        let view = cx.new(|_| ModelMenus { models, levels });
        cx.new(|cx| gpui::base::Root::new(view, window, cx))
    })
    .unwrap()
    .into()
}

/// The context window meter's panel, as it opens over the composer, with
/// room left and mostly full.
struct ContextWindowPanels;

impl Render for ContextWindowPanels {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .size_full()
            .items_start()
            .gap_6()
            .p_6()
            .bg(cx.theme().background)
            // Each under an id of its own, so the two bars don't share one
            // value's transition.
            .child(
                div()
                    .id("room-left")
                    .popover_style(cx)
                    .p_3()
                    .child(panel(ROOM_LEFT, Harness::ClaudeCode, cx)),
            )
            .child(
                div()
                    .id("mostly-full")
                    .popover_style(cx)
                    .p_3()
                    .child(panel(MOSTLY_FULL, Harness::ClaudeCode, cx)),
            )
    }
}

/// A window with the meter's two panels.
fn panels_window(cx: &mut gpui::HeadlessAppContext) -> AnyWindowHandle {
    cx.open_window(size(px(640.), px(200.)), |window, cx| {
        let view = cx.new(|_| ContextWindowPanels);
        cx.new(|cx| gpui::base::Root::new(view, window, cx))
    })
    .unwrap()
    .into()
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_composer() {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Commands, "composer-commands"),
        (Scene::Files, "composer-files"),
        (Scene::Download, "composer-download"),
        (Scene::Model, "composer-model"),
        (Scene::ModelMenu, "composer-model-menu"),
        (Scene::Defaults, "composer-defaults"),
        (Scene::DefaultsMenu, "composer-defaults-menu"),
        (Scene::ContextWindow, "composer-context-window"),
        (Scene::ContextWindowFull, "composer-context-window-full"),
        (Scene::ContextWindowPanel, "composer-context-window-panel"),
        (Scene::Elsewhere, "task-elsewhere"),
        (Scene::Shared, "task-shared"),
        (Scene::Unmapped, "composer-unmapped-folder"),
        (Scene::NewTaskAccount, "composer-account-chip"),
        (Scene::Reach, "composer-account-reach"),
        (Scene::Long, "composer-long"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
