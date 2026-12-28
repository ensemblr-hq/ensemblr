//! What a Task's view shows that no other scene does: a deleted Task, notices
//! with links, waiting changes, a file's "Add to Skills…", a Computer use
//! failure, a Connector's setting picker and the menu beside an answer's copy
//! button.

use std::path::Path;

use concierge_client::{
    Author, ClientError, Entry, EntryKind, NoticeRemedy, TaskInfo, TaskState, WaitingChange,
};
use concierge_client::{ComputerUseState, ConsentRequest, TaskStatus};
use concierge_core::{AccessLevel, ConnectorSetting};
use gpui::{AppContext as _, px, size};
use gpui_component::{Theme, ThemeMode};

use super::open;
use crate::state::computer_use::{ComputerUseHost, HostFeed};
use crate::state::task::TaskFeed;
use crate::ui::computer_use::{ConsentPrompt, PROMPT_HEIGHT, PROMPT_WIDTH};
use crate::ui::file_menu::{FileTarget, file_items};
use crate::ui::snapshots::surfaces::Opened;
use crate::ui::snapshots::{
    connectors, headless_app, message, render_scenes, shoot_menu, task_id, task_model, task_state,
    tasks, write_fixture,
};

/// How much taller than the app opens it the failed question is drawn: at the
/// app's height the failure pushes the buttons out of the window.
const ERROR_ROOM: f32 = 64.;

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    Deleted,
    Notices,
    Waiting,
    Connector,
    CopyMenu,
}

/// A history with a Connector's notice and a stopped turn's.
fn noticed() -> Vec<Entry> {
    let notice = |sequence, text: &str, remedy| {
        crate::ui::snapshots::entry(
            sequence,
            EntryKind::Notice {
                text: text.to_owned(),
                remedy: Some(remedy),
            },
        )
    };
    vec![
        message(
            1,
            Author::User,
            "Post the March summary to the team channel.",
        ),
        notice(
            2,
            "\"claude.ai Slack\" isn't available in this Task at Folder access. Check it in \
             Settings > Connectors.",
            NoticeRemedy::Connectors {
                connectors: vec!["claude.ai Slack".to_owned()],
            },
        ),
        message(
            3,
            Author::Claude,
            "I wrote the summary and started on the table.",
        ),
        notice(
            4,
            "Claude stopped because the Task moved out of its Project.",
            NoticeRemedy::Continue,
        ),
    ]
}

/// The open Task in `mode`'s theme, attached as `scene` needs it.
fn task_view(scene: Scene, mode: ThemeMode) -> Opened {
    let mut opened = open(mode, |app, cx| app.select(Some(task_id(1)), cx));
    let info = TaskInfo {
        status: TaskStatus::Idle,
        ..tasks().remove(0)
    };
    match scene {
        Scene::Notices => opened.attach_with(info, noticed()),
        Scene::Waiting => opened.attach_state(
            TaskState {
                waiting: vec![WaitingChange::AccessLevel {
                    level: AccessLevel::FullAccess,
                }],
                ..task_state(TaskInfo {
                    status: TaskStatus::Working,
                    access: AccessLevel::FolderAccess,
                    ..info
                })
            },
            crate::ui::snapshots::history(),
        ),
        Scene::Deleted => {
            opened.attach(info);
            let main = opened.main.clone();
            opened.cx.update(|cx| {
                task_model(&main, cx).update(cx, |model, cx| model.receive(TaskFeed::Deleted, cx));
            });
            opened.redraw();
        }
        Scene::Connector => {
            opened.attach(info);
            opened.in_window(|main, _, cx| {
                let view = main.read(cx).task_view().cloned().unwrap();
                let model = view.read(cx).connectors().clone();
                model.update(cx, |model, cx| {
                    let report = connectors::scoped(
                        &[("claude.ai Slack", ConnectorSetting::AskFirst)],
                        None,
                    );
                    model.loaded_report(report, cx);
                });
                view.update(cx, |view, cx| view.set_connectors_open(true, cx));
            });
            opened.redraw();
            opened.click_probed("task-connector-claude.ai Slack");
        }
        Scene::CopyMenu => {
            opened.attach(info);
            opened.click_probed("copy-more");
        }
    }
    opened
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    task_view(scene, mode).save(path);
}

/// Writes the menu of a `SKILL.md` in `mode`'s theme to `path`.
fn render_skill_menu((): (), mode: ThemeMode, path: &Path) {
    let files = tempfile::tempdir().unwrap();
    let skill = files.path().join("SKILL.md");
    write_fixture(&skill, "---\nname: tax-prep\n---\n");
    let (mut cx, app, _runtime) = headless_app();
    shoot_menu(
        &mut cx,
        size(px(300.), px(340.)),
        mode,
        path,
        move |menu, window, cx| file_items(menu, &FileTarget::of(&skill), &app, window, cx),
    );
}

/// Writes the Computer use question, after it failed to start because the
/// daemon went away, in `mode`'s theme to `path`.
fn render_computer_use_failure((): (), mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let host = cx.update(|cx| cx.new(|cx| ComputerUseHost::new(app.clone(), cx)));
    cx.update(|cx| {
        host.update(cx, |host, cx| {
            host.receive(
                HostFeed::Registered(ComputerUseState {
                    consents: vec![ConsentRequest {
                        task: task_id(2),
                        request: "c1".to_owned(),
                    }],
                    overlays: Vec::new(),
                }),
                cx,
            );
            host.show_failure(task_id(2), &ClientError::Disconnected.to_string(), cx);
        });
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window = cx
        .open_window(
            size(px(PROMPT_WIDTH), px(PROMPT_HEIGHT + ERROR_ROOM)),
            |window, cx| {
                let view =
                    cx.new(|cx| ConsentPrompt::new(host.clone(), task_id(2), "c1".to_owned(), cx));
                cx.new(|cx| gpui::base::Root::new(view, window, cx))
            },
        )
        .unwrap();
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    crate::ui::snapshots::save(&image, path);
}

/// Renders the Task view scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_guide_task() {
    render_scenes(
        &[
            (Scene::Deleted, "guide-task-deleted"),
            (Scene::Notices, "guide-task-notices"),
            (Scene::Waiting, "guide-task-waiting-line"),
            (Scene::Connector, "guide-connector-setting-menu"),
            (Scene::CopyMenu, "guide-task-copy-menu"),
        ],
        render,
    );
    render_scenes(&[((), "guide-file-menu-add-to-skills")], render_skill_menu);
    render_scenes(
        &[((), "guide-computer-use-failed")],
        render_computer_use_failure,
    );
}
