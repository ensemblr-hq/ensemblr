//! A shared Task's Collaborators panel with each Account's key fingerprint
//! (ADR 0098): as the Account that started the Task sees it, with one
//! Collaborator whose key changed since they were invited, and as a
//! Collaborator sees it, with the starter's key changed since they joined.

use std::fs;
use std::path::Path;

use concierge_client::{
    ClaudeOptions, Collaborator, CollaboratorKey, Sharing, TaskState, TaskStatus,
};
use concierge_core::AccountId;
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{HEIGHT, headless_app, history, task, task_id};
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

/// Who looks at the panel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    /// The Account that started the Task.
    Starter,
    /// A Collaborator.
    Collaborator,
}

const ADA: &str = "ada@home.example";
const BO: &str = "bo@studio.example";
const CY: &str = "cy@lovelace-labs.example";

fn account(n: u8) -> AccountId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000c{n}")
        .parse()
        .unwrap()
}

/// Who shares the Task: Ada started it and invited Bo and Cy.
fn sharing(scene: Scene) -> Sharing {
    let collaborator = |n: u8, email: &str| Collaborator {
        account: account(n),
        email: email.to_owned(),
    };
    Sharing {
        owner: (scene == Scene::Collaborator).then(|| ADA.to_owned()),
        collaborators: vec![collaborator(2, BO), collaborator(3, CY)],
        removed: false,
    }
}

/// The fingerprints the daemon gives: Cy's key changed for the starter,
/// Ada's for a Collaborator.
fn keys(scene: Scene) -> Vec<CollaboratorKey> {
    let key = |n: u8, email: &str, fingerprint: &str, changed: bool| CollaboratorKey {
        account: account(n),
        email: email.to_owned(),
        fingerprint: fingerprint.to_owned(),
        changed,
    };
    vec![
        key(
            1,
            ADA,
            "3f9a 1c07 b2e4 88d1 0a5e 77c2 e910 4b6d",
            scene == Scene::Collaborator,
        ),
        key(2, BO, "9e21 d4f0 6a3b 1c58 e7a2 04bd 5f9c 3016", false),
        key(
            3,
            CY,
            "c41e 9b0d 52a7 fe38 6d19 a0c4 3b8e 7712",
            scene == Scene::Starter,
        ),
    ]
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    open(scene, mode).shoot(path);
}

/// The Collaborators panel open, as the Account that started the Task sees
/// it.
pub(super) fn open_as_starter(mode: ThemeMode) -> super::surfaces::Opened {
    open(Scene::Starter, mode)
}

fn open(scene: Scene, mode: ThemeMode) -> super::surfaces::Opened {
    let (mut cx, app, runtime) = headless_app();
    cx.update(|cx| app.update(cx, |app, cx| app.select(Some(task_id(2)), cx)));
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(HEIGHT)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    cx.update(|cx| {
        let view = main.read(cx).task_view().cloned().unwrap();
        let model = view.read(cx).model().clone();
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: history(),
                    state: Box::new(TaskState {
                        task: task(2, "Plan the Lisbon trip", TaskStatus::Idle, 40),
                        last_entry: None,
                        partial: None,
                        prompts: Vec::new(),
                        questions: Vec::new(),
                        options: ClaudeOptions::default(),
                        context_window: None,
                        subagents: Vec::new(),
                        held: Vec::new(),
                        waiting: Vec::new(),
                        sharing: sharing(scene),
                        typing: Vec::new(),
                    }),
                },
                cx,
            );
        });
        view.update(cx, |view, cx| view.set_collaborators_open(true, cx));
        model.update(cx, |model, cx| {
            model.collaborator_keys_loaded(keys(scene), cx);
        });
    });
    super::surfaces::Opened::new(cx, app, main, window.into(), runtime)
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_collaborators_panel() {
    let directory = super::directory();
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Starter, "collaborators-fingerprints"),
        (
            Scene::Collaborator,
            "collaborators-fingerprints-collaborator",
        ),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
