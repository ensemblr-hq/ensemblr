//! The Quick panel's snapshots: just opened, with files waiting, with Claude
//! answering, and just opened on a Machine with two Accounts and two
//! Harnesses, with both pickers beside the box.

use super::headless_app;
use super::open_in_root;
use crate::state::app::AppState;
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::quick_panel::{
    ASKING_HEIGHT, ATTACHMENTS_HEIGHT, COMPACT_HEIGHT, EXPANDED_HEIGHT, QuickPanel, WIDTH,
};
use concierge_client::{Author, Entry, EntryCause, EntryKind, NoticeRemedy, TaskState, Update};
use concierge_core::{FailureCause, Harness, TurnFailure};
use ensemblr_ui::updates::fixtures::Case;
use gpui::{App, AppContext as _, Entity, Pixels, px, size};
use gpui_component::ThemeMode;
use std::path::Path;

use super::{entry, prompt, task_id, tasks};

/// What the Quick panel shows.
#[derive(Clone, Copy)]
enum Panel {
    /// Just opened: the box.
    Idle,
    /// A pasted picture and a dropped file waiting for the question.
    Attaching,
    /// Claude answering, and asking to write a file.
    Answering,
    /// Just opened, with the Harness and Account pickers.
    Accounts,
    /// A question longer than one line: the box and the panel grown with it.
    Long,
    /// A question sent, nothing back yet.
    Thinking,
    /// A turn that stopped, with why under the question.
    Stopped,
    /// A turn that failed: why, and what to do about it.
    Failed,
    /// The same with what the Harness said.
    FailedDetails,
    /// A dropped folder, turned away with a line saying why.
    Refused,
    /// Asking paused until the app restarts for an update.
    Paused,
}

/// The question in the [`Panel::Long`] scenes.
const LONG_QUESTION: &str = "What do I owe for March? Count the invoices in Taxes 2026, \
the two receipts in Downloads and the Hetzner bill that came by email.

Leave out anything already paid from the bank statements, and give me one total in CHF.";

fn quick_history() -> Vec<Entry> {
    vec![
        entry(
            1,
            EntryKind::Message {
                author: Author::User,
                text: "What do I owe for March?".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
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
                sender: None,
            },
        ),
    ]
}

/// Writes the Quick panel in `scene` and `mode`'s theme to `path`. A headless
/// window doesn't lay out again when the panel resizes it, so a grown panel
/// first fits itself in a tall window, then opens again at the height it
/// chose.
fn render_quick_panel(scene: Panel, mode: ThemeMode, path: &Path) {
    let height = match scene {
        Panel::Idle | Panel::Accounts => px(COMPACT_HEIGHT),
        Panel::Attaching | Panel::Refused | Panel::Paused => {
            px(COMPACT_HEIGHT + ATTACHMENTS_HEIGHT)
        }
        Panel::Thinking | Panel::Stopped | Panel::Failed | Panel::FailedDetails => {
            show_quick_panel(scene, mode, px(EXPANDED_HEIGHT), None)
        }
        Panel::Answering => show_quick_panel(scene, mode, px(EXPANDED_HEIGHT), None),
        Panel::Long => show_quick_panel(scene, mode, px(ASKING_HEIGHT), None),
    };
    show_quick_panel(scene, mode, height, Some(path));
}

/// Puts `scene`'s question in `panel`, with the history a Chat of `app`
/// would have so far, through `cx`.
fn ask(scene: Panel, panel: &Entity<QuickPanel>, app: &Entity<AppState>, cx: &mut App) {
    let mut history = quick_history();
    history.truncate(1);
    if matches!(scene, Panel::Stopped) {
        history.push(entry(
            2,
            EntryKind::Notice {
                text: "Claude stopped because the Task moved out of its Project.".to_owned(),
                remedy: Some(NoticeRemedy::Continue),
                cause: None,
            },
        ));
    }
    if matches!(scene, Panel::Failed | Panel::FailedDetails) {
        let said = "OAuth token refresh failed (400): {\"error\":\"invalid_grant\",\
                    \"error_description\":\"Refresh token expired\"}";
        history.push(entry(
            2,
            EntryKind::Notice {
                text: format!("The turn failed: {said}"),
                remedy: None,
                cause: Some(EntryCause {
                    cause: FailureCause::said(TurnFailure::NotSignedIn, said),
                    here: true,
                }),
            },
        ));
    }
    let chat = cx.new(|cx| TaskModel::new(task_id(2), app.clone(), cx));
    chat.update(cx, |chat, cx| {
        chat.receive(
            TaskFeed::Attached {
                history,
                state: Box::new(super::task_state(tasks().remove(1))),
            },
            cx,
        );
    });
    let state = panel.read(cx).state().clone();
    state.update(cx, |state, cx| {
        state.show("What do I owe for March?", chat, cx);
    });
}

/// Opens the Quick panel `height` tall in `scene`, saves it to `path` when
/// there is one, and answers the height the panel fitted itself to.
///
/// A headless window draws again only when a view in it notifies, so the panel
/// is notified: a scene that changes nothing after the theme would otherwise
/// keep its first, light frame.
///
/// `mode` sets the panel's theme.
fn show_quick_panel(scene: Panel, mode: ThemeMode, height: Pixels, path: Option<&Path>) -> Pixels {
    let (mut cx, app, _runtime) = headless_app();
    if matches!(scene, Panel::Accounts) {
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                app.take_in_accounts(&super::accounts::entries(), cx);
                app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
            });
        });
    }
    let (panel, window) = open_in_root(&mut cx, size(px(WIDTH), height), mode, |window, cx| {
        cx.new(|cx| QuickPanel::new(app.clone(), window, cx))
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
                            prompts: vec![prompt()],
                            options: concierge_client::ClaudeOptions::default(),
                            ..super::task_state(tasks().remove(1))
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
    if matches!(
        scene,
        Panel::Thinking | Panel::Stopped | Panel::Failed | Panel::FailedDetails
    ) {
        cx.update(|cx| ask(scene, &panel, &app, cx));
    }
    if matches!(scene, Panel::FailedDetails) {
        cx.update(|cx| panel.update(cx, QuickPanel::toggle_details));
    }
    if matches!(scene, Panel::Refused) {
        let folder = super::fixture_dir("Invoices/2026-03");
        cx.update(|cx| {
            let state = panel.read(cx).state().clone();
            state.update(cx, |state, cx| state.add_attachments(vec![folder], cx));
        });
        cx.run_until_parked();
    }
    if matches!(scene, Panel::Paused) {
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                app.preview_updates(Case::Ready.snapshot(), cx);
            });
            let updates = app.read(cx).updates().cloned().unwrap();
            updates.update(cx, ensemblr_ui::updates::Updates::preview_restart_pending);
        });
    }
    if matches!(scene, Panel::Long) {
        cx.update_window(window, |_, window, cx| {
            panel.update(cx, |panel, cx| panel.type_text(LONG_QUESTION, window, cx));
        })
        .unwrap();
    }
    cx.update(|cx| panel.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    if let Some(path) = path {
        let image = cx.capture_screenshot(window).unwrap();
        super::save(&image, path);
    }
    cx.update(|cx| panel.read(cx).fitted_height())
}

/// Renders the Quick panel scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_quick_panel() {
    super::render_scenes(
        &[
            (Panel::Idle, "quick-idle"),
            (Panel::Attaching, "quick-attaching"),
            (Panel::Answering, "quick-answering"),
            (Panel::Accounts, "quick-accounts"),
            (Panel::Long, "quick-long"),
            (Panel::Thinking, "quick-thinking"),
            (Panel::Stopped, "quick-stopped"),
            (Panel::Failed, "quick-failed"),
            (Panel::FailedDetails, "quick-failed-details"),
            (Panel::Refused, "quick-refused-attachment"),
            (Panel::Paused, "quick-sending-paused"),
        ],
        render_quick_panel,
    );
}
