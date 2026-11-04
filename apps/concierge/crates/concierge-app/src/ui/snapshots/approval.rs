//! The Approval mode's states a person should look at: a permanent-delete
//! prompt that says why it asks and offers "Allow for the rest of this Task",
//! the history lines of prompts that ended, a Task header in Never ask, and
//! the question before Never ask starts (ADR 0084).

use std::fs;
use std::path::Path;

use concierge_client::{
    ClaudeOptions, Entry, EntryKind, PermissionPrompt, Resolution, TaskInfo, TaskState, TaskStatus,
};
use concierge_core::{ApprovalMode, AskReason};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{entry, headless_app, history, projects, task_id, tasks};
use crate::model::approval::ask_before;
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;
use crate::ui::never_ask::confirm_never_ask;

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// A Task in Auto waiting on a delete outside its Scratch, with the
    /// third answer, and four ended prompts in the history.
    DeletePrompt,
    /// A Task in Never ask, idle: the header's button in the warning colour.
    NeverAskHeader,
    /// The question before Never ask, over a Task in Auto.
    NeverAskQuestion,
    /// The delete prompt in a Codex Task: the card and the composer name
    /// Codex, not Claude.
    CodexPrompt,
}

fn delete_prompt() -> PermissionPrompt {
    PermissionPrompt {
        request: "perm-delete".to_owned(),
        tool: "Bash".to_owned(),
        display_name: Some("Bash".to_owned()),
        description: Some("Remove the old archive".to_owned()),
        input: "{\n  \"command\": \"cd ~/Documents/Invoices && ls && rm -r 2025-archive\"\n}"
            .to_owned(),
        reason: None,
        blocked_path: None,
        why: AskReason::PermanentDelete,
        trigger: Some("rm -r 2025-archive".to_owned()),
        allow_for_task: Some("rm".to_owned()),
    }
}

/// A prompt that ended, as the history keeps it.
fn ended(
    sequence: u64,
    why: AskReason,
    trigger: Option<&str>,
    deleter: Option<&str>,
    resolution: Resolution,
) -> Entry {
    entry(
        sequence,
        EntryKind::PermissionAsked {
            call: None,
            tool: "Bash".to_owned(),
            why,
            trigger: trigger.map(str::to_owned),
            deleter: deleter.map(str::to_owned),
            resolution,
        },
    )
}

fn ended_prompts() -> Vec<Entry> {
    vec![
        ended(
            20,
            AskReason::PermanentDelete,
            Some("rm -r .work/tmp"),
            None,
            Resolution::Allowed,
        ),
        ended(
            21,
            AskReason::PermanentDelete,
            Some("find . -name '*.bak' -delete"),
            Some("find -delete"),
            Resolution::AllowedForTask,
        ),
        ended(
            22,
            AskReason::OutsideAccessLevel,
            Some("/etc/hosts"),
            None,
            Resolution::Denied,
        ),
        ended(
            23,
            AskReason::ConnectorAsksFirst,
            Some("claude.ai Slack"),
            None,
            Resolution::Withdrawn,
        ),
    ]
}

fn info(scene: Scene) -> TaskInfo {
    let (approval_mode, status) = match scene {
        Scene::DeletePrompt | Scene::CodexPrompt => {
            (ApprovalMode::Auto, TaskStatus::AwaitingApproval)
        }
        Scene::NeverAskHeader => (ApprovalMode::NeverAsk, TaskStatus::Idle),
        Scene::NeverAskQuestion => (ApprovalMode::Auto, TaskStatus::Idle),
    };
    let harness = if matches!(scene, Scene::CodexPrompt) {
        concierge_core::Harness::Codex
    } else {
        concierge_core::Harness::ClaudeCode
    };
    TaskInfo {
        approval_mode,
        status,
        harness,
        ..tasks().remove(0)
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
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
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    cx.update(|cx| {
        let model = main
            .read(cx)
            .task_view()
            .map(|view| view.read(cx).model().clone())
            .unwrap();
        model.update(cx, |model, cx| {
            let mut entries = history();
            entries.extend(ended_prompts());
            model.receive(
                TaskFeed::Attached {
                    history: entries,
                    state: Box::new(TaskState {
                        task: info(scene),
                        last_entry: None,
                        partial: None,
                        prompts: matches!(scene, Scene::DeletePrompt | Scene::CodexPrompt)
                            .then(delete_prompt)
                            .into_iter()
                            .collect(),
                        questions: Vec::new(),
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
    });
    if matches!(scene, Scene::NeverAskQuestion) {
        cx.update_window(window.into(), |_, window, cx| {
            if let Some(question) = ask_before(ApprovalMode::Auto, ApprovalMode::NeverAsk) {
                confirm_never_ask(question, window, cx, |_| {});
            }
        })
        .unwrap();
    }
    for _ in 0..3 {
        cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
        cx.run_until_parked();
    }
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_approval() {
    let directory = super::directory();
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::DeletePrompt, "approval-delete-prompt"),
        (Scene::NeverAskHeader, "approval-never-ask-header"),
        (Scene::NeverAskQuestion, "approval-never-ask-question"),
        (Scene::CodexPrompt, "approval-codex-prompt"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
