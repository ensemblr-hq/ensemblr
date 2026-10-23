//! The Quick panel's snapshots: just opened, with files waiting, with Claude
//! answering, and just opened on a Machine with two Accounts and two
//! Harnesses, with both pickers beside the box.

use crate::runtime::{self, Io};
use crate::state::app::{AppState, ListFeed};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::quick_panel::{
    ATTACHMENTS_HEIGHT, COMPACT_HEIGHT, EXPANDED_HEIGHT, QuickPanel, WIDTH,
};
use concierge_client::{Author, Entry, EntryKind, TaskListEvent, TaskState, Update};
use concierge_core::Harness;
use gpui::{AppContext as _, Entity, HeadlessAppContext, px, size};
use gpui_component::{Theme, ThemeMode};
use std::fs;
use std::path::Path;
use std::sync::Arc;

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
}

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
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let text_system = gpui::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(
        text_system,
        Arc::new(crate::ui::assets::Assets),
        gpui::platform::current_headless_renderer,
    );
    cx.update(crate::ui::theme::init);
    let app: Entity<AppState> = cx.update(|cx| cx.new(|_| AppState::new(io)));
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks())), cx);
            if matches!(scene, Panel::Accounts) {
                app.take_in_accounts(&super::accounts::entries(), cx);
                app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
            }
        });
    });
    let height = match scene {
        Panel::Idle | Panel::Accounts => COMPACT_HEIGHT,
        Panel::Attaching => COMPACT_HEIGHT + ATTACHMENTS_HEIGHT,
        Panel::Answering => EXPANDED_HEIGHT,
    };
    let mut panel = None;
    let window = cx
        .open_window(size(px(WIDTH), px(height)), |window, cx| {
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
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_quick_panel() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Panel::Idle, "quick-idle"),
        (Panel::Attaching, "quick-attaching"),
        (Panel::Answering, "quick-answering"),
        (Panel::Accounts, "quick-accounts"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render_quick_panel(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
