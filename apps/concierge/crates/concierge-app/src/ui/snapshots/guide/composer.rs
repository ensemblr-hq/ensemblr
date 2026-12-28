//! The composer's Account menu and each state of dictation's status line.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
use concierge_core::Harness;
use ensemblr_ui::dictation::Voice;
use ensemblr_ui::keys::KeyStyle;
use gpui_component::ThemeMode;

use super::open;
use crate::model::dictation::Recovery;
use crate::state::app::ListFeed;
use crate::state::dictation::{Phase, Progress, Step};
use crate::ui::snapshots::surfaces::Opened;
use crate::ui::snapshots::{accounts, fixture_dir, render_scenes, task_id, tasks};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    Account,
    Ask,
    Downloading,
    Listening,
    Failed,
}

/// A new Task outside a Project in the work Account, listed beside the others.
fn untitled() -> TaskInfo {
    TaskInfo {
        id: task_id(7),
        title: None,
        status: TaskStatus::Idle,
        project: None,
        folders: Vec::new(),
        can_change_harness: true,
        can_change_account: true,
        account: accounts::work(),
        ..tasks().remove(0)
    }
}

/// The [`untitled`] Task in `mode`'s theme, with two Accounts to put it in
/// and, with `dictation`, the microphone of Linux's composer.
fn new_task(mode: ThemeMode, dictation: bool) -> Opened {
    let mut opened = open(mode, |app, cx| {
        if dictation {
            cx.set_global(KeyStyle { mac: false });
            crate::state::dictation::install(&fixture_dir("speech-models"), cx);
        }
        accounts::sign_in_to_both(app, cx);
        app.receive(ListFeed::Event(TaskListEvent::Changed(untitled())), cx);
        app.take_in_harnesses(Harness::ALL.to_vec(), Some(Harness::ClaudeCode), cx);
        app.select(Some(task_id(7)), cx);
    });
    opened.attach_with(untitled(), Vec::new());
    opened
}

/// Puts the composer's dictation where `scene` shows it.
fn dictate(opened: &mut Opened, scene: Scene) {
    opened.in_window(|main, _, cx| {
        let composer = main
            .read(cx)
            .task_view()
            .unwrap()
            .read(cx)
            .composer()
            .clone();
        let owner = composer.entity_id();
        let dictation = crate::state::dictation::dictation(cx).unwrap();
        dictation.update(cx, |dictation, cx| {
            let phase = match scene {
                Scene::Ask => Phase::Confirming,
                Scene::Downloading => {
                    let progress = Arc::new(Progress::default());
                    progress.set(168 * 1024 * 1024, dictation.size());
                    Phase::Downloading {
                        progress,
                        ours: true,
                    }
                }
                Scene::Failed => Phase::Failed {
                    message: "Couldn't transcribe the recording: out of memory".to_owned(),
                    recovery: Recovery::Retry,
                    step: Step::Record,
                },
                Scene::Listening | Scene::Account => Phase::Starting,
            };
            dictation.stage(phase, owner, cx);
            if matches!(scene, Scene::Listening) {
                dictation.preview(
                    Voice::Recording {
                        level: 0.6,
                        elapsed: Duration::from_secs(7),
                    },
                    cx,
                );
            }
        });
    });
}

/// Where the Account button sits.
const ACCOUNT_BUTTON: (f32, f32) = (632., 830.);

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let dictation = !matches!(scene, Scene::Account);
    let mut opened = new_task(mode, dictation);
    if dictation {
        dictate(&mut opened, scene);
    } else {
        opened.click(ACCOUNT_BUTTON.0, ACCOUNT_BUTTON.1);
    }
    opened.save(path);
}

/// Renders the composer scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_guide_composer() {
    render_scenes(
        &[
            (Scene::Account, "guide-composer-account-menu"),
            (Scene::Ask, "guide-dictation-download-question"),
            (Scene::Downloading, "guide-dictation-downloading"),
            (Scene::Listening, "guide-dictation-listening"),
            (Scene::Failed, "guide-dictation-failed"),
        ],
        render,
    );
}
