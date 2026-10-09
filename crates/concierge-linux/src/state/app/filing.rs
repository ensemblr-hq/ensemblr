//! What [`AppState`] does to file a Task: rename it, pin or unpin it, move
//! it between Projects, and what dropping a dragged Task in the sidebar
//! asks for. The daemon's Task list subscription brings the change back.

use concierge_core::{ProjectId, TaskId};
use gpui::Context;

use super::AppState;
use crate::model::projects::{PinPlace, pin_drop, sidebar};

impl AppState {
    /// Gives `task` the title the user typed. The daemon tidies it and
    /// refuses a blank one.
    pub(crate) fn rename_task(&mut self, task: TaskId, title: String, cx: &mut Context<'_, Self>) {
        self.request(
            "Couldn't rename the Task",
            move |client| async move { client.rename_task(task, title).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// Pins `task` just above `before` among the pinned Tasks, or below
    /// them all.
    pub(crate) fn pin_task(
        &mut self,
        task: TaskId,
        before: Option<TaskId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            "Couldn't pin the Task",
            move |client| async move { client.pin_task(task, before).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// Unpins `task`.
    pub(crate) fn unpin_task(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        self.request(
            "Couldn't unpin the Task",
            move |client| async move { client.unpin_task(task).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// Moves `task` into `project`, or out of its Project with `None`.
    pub(crate) fn move_task(
        &mut self,
        task: TaskId,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            "Couldn't move the Task",
            move |client| async move { client.move_task(task, project).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// `task` was dropped on the pinned Tasks: on the pinned Task `target`,
    /// it takes that place (see [`pin_drop`]); on the section itself, it
    /// goes below them all.
    pub(crate) fn drop_on_pinned(
        &mut self,
        task: TaskId,
        target: Option<TaskId>,
        cx: &mut Context<'_, Self>,
    ) {
        let before = match target {
            Some(target) => {
                let pinned: Vec<TaskId> = sidebar(&self.tasks, &self.projects)
                    .pinned
                    .iter()
                    .map(|pinned| pinned.id)
                    .collect();
                match pin_drop(&pinned, task, target) {
                    Some(PinPlace::Above(before)) => Some(before),
                    Some(PinPlace::Last) => None,
                    None => return,
                }
            }
            None => None,
        };
        self.pin_task(task, before, cx);
    }

    /// `task` was dropped on `project`'s row or one of its Tasks: it moves
    /// into the Project and shows under it, so a pinned Task is unpinned.
    pub(crate) fn drop_on_project(
        &mut self,
        task: TaskId,
        project: ProjectId,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(info) = self.tasks.get(task) else {
            return;
        };
        let (pinned, elsewhere) = (info.pinned.is_some(), info.project != Some(project));
        if pinned {
            self.unpin_task(task, cx);
        }
        if elsewhere {
            self.move_task(task, Some(project), cx);
        }
    }

    /// `task` was dropped on the Tasks heading: it becomes a Task that
    /// stands alone, out of its Project and no longer pinned.
    pub(crate) fn drop_on_tasks(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        let Some(info) = self.tasks.get(task) else {
            return;
        };
        let (pinned, in_project) = (info.pinned.is_some(), info.project.is_some());
        if pinned {
            self.unpin_task(task, cx);
        }
        if in_project {
            self.move_task(task, None, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{TaskInfo, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};
    use gpui::{AppContext as _, TestAppContext};
    use serde_json::json;

    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};

    const PINNED: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    const LOOSE: &str = "0190f0e2-6c1e-7b1a-9f00-000000000002";
    const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

    fn task(id: &str) -> TaskInfo {
        TaskInfo {
            id: id.parse().unwrap(),
            title: Some("Receipts".to_owned()),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
        }
    }

    #[gpui::test]
    fn a_drop_asks_for_what_it_changes_and_nothing_else(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("pin_task" | "unpin_task" | "move_task") => done(),
            _ => refused("unsupported", "not in this test"),
        });
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let pinned: TaskId = PINNED.parse().unwrap();
        let loose: TaskId = LOOSE.parse().unwrap();
        let project: ProjectId = PROJECT.parse().unwrap();
        let tasks = vec![
            TaskInfo {
                pinned: Some(0),
                project: Some(project),
                ..task(PINNED)
            },
            task(LOOSE),
        ];
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Connected { client, tasks }, cx);
            // Dropped where it already is: nothing to ask.
            app.drop_on_pinned(pinned, Some(pinned), cx);
            app.drop_on_tasks(loose, cx);
            // Dropped on its own Project while pinned: it shows there now,
            // so it is unpinned and not moved.
            app.drop_on_project(pinned, project, cx);
            // Dropped somewhere new.
            app.drop_on_pinned(loose, Some(pinned), cx);
            app.drop_on_project(loose, project, cx);
            app.drop_on_tasks(pinned, cx);
        });
        wait_until(cx, |_| {
            fake.requests("move_task").len() == 2
                && fake.requests("pin_task").len() == 1
                && fake.requests("unpin_task").len() == 2
        });
        // Long enough for a request that shouldn't have gone out to arrive.
        std::thread::sleep(std::time::Duration::from_millis(200));
        cx.run_until_parked();

        assert_eq!(
            fake.requests("pin_task"),
            [json!({"type": "pin_task", "task": LOOSE, "before": PINNED})]
        );
        assert_eq!(
            fake.requests("unpin_task"),
            vec![json!({"type": "unpin_task", "task": PINNED}); 2]
        );
        let moves = fake.requests("move_task");
        assert!(moves.contains(&json!({"type": "move_task", "task": LOOSE, "project": PROJECT})));
        assert!(moves.contains(&json!({"type": "move_task", "task": PINNED, "project": null})));
    }
}
