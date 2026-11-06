//! The Quick panel's snapshots: just opened, with files waiting, with Claude
//! answering, and just opened on a Machine with two Accounts and two
//! Harnesses, with both pickers beside the box.

use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::quick_panel::{
    ASKING_HEIGHT, ATTACHMENTS_HEIGHT, COMPACT_HEIGHT, EXPANDED_HEIGHT, QuickPanel, WIDTH,
};
use concierge_client::{Author, Entry, EntryKind, TaskListEvent, TaskState, Update};
use concierge_core::Harness;
use gpui::{AppContext as _, Entity, Pixels, px, size};
use gpui_component::{Theme, ThemeMode};
use std::fs;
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

fn render_quick_panel(scene: Panel, mode: ThemeMode, path: &Path) {
    // A headless window doesn't lay out again when the panel resizes it, so
    // a grown panel first fits itself in a tall window, then opens again at
    // the height it chose.
    let height = match scene {
        Panel::Idle | Panel::Accounts => px(COMPACT_HEIGHT),
        Panel::Attaching => px(COMPACT_HEIGHT + ATTACHMENTS_HEIGHT),
        Panel::Answering => show_quick_panel(scene, mode, px(EXPANDED_HEIGHT), None),
        Panel::Long => show_quick_panel(scene, mode, px(ASKING_HEIGHT), None),
    };
    show_quick_panel(scene, mode, height, Some(path));
}

/// Opens the Quick panel `height` tall in `scene`, saves it to `path` when
/// there is one, and answers the height the panel fitted itself to.
fn show_quick_panel(scene: Panel, mode: ThemeMode, height: Pixels, path: Option<&Path>) -> Pixels {
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let mut cx = super::snapshot_app();
    let app: Entity<AppState> = cx.update(|cx| cx.new(|_| AppState::new(io)));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.show_connected();
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
            if matches!(scene, Panel::Accounts) {
                app.take_in_accounts(&super::accounts::entries(), cx);
                app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
            }
        });
    });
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
                            task: tasks().remove(1),
                            last_entry: None,
                            partial: None,
                            prompts: vec![prompt()],
                            questions: Vec::new(),
                            options: concierge_client::ClaudeOptions::default(),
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
    if matches!(scene, Panel::Long) {
        cx.update_window(window.into(), |_, window, cx| {
            panel.update(cx, |panel, cx| panel.type_text(LONG_QUESTION, window, cx));
        })
        .unwrap();
    }
    // A headless window draws again only when a view in it notifies, so a
    // scene that changes nothing after the theme keeps its first, light
    // frame without this.
    cx.update(|cx| panel.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    if let Some(path) = path {
        let image = cx.capture_screenshot(window.into()).unwrap();
        image.save(path).unwrap();
    }
    cx.update(|cx| panel.read(cx).fitted_height())
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_quick_panel() {
    let directory = super::directory();
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Panel::Idle, "quick-idle"),
        (Panel::Attaching, "quick-attaching"),
        (Panel::Answering, "quick-answering"),
        (Panel::Accounts, "quick-accounts"),
        (Panel::Long, "quick-long"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render_quick_panel(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
