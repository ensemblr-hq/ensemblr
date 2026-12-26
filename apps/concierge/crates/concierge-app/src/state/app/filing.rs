//! What [`AppState`] does to file a Task: rename it, pin or unpin it, place
//! it in its list, move it between Projects or delete it, and what dropping
//! a dragged Task in the sidebar asks for. The daemon's Task list
//! subscription brings the change back.

use std::path::PathBuf;
use std::time::Duration;

use concierge_client::TaskStorage;
use concierge_core::{ProjectId, TaskId};
use gpui::{Context, Task};

use super::AppState;
use crate::model::projects::{DropPlace, drop_place, sidebar};
use crate::words::tr;

/// How long the question before deleting a Task waits for the daemon to
/// measure its files before it asks without them.
const STORAGE_LOOKUP_WAIT: Duration = Duration::from_secs(3);

impl AppState {
    /// Gives `task` the title the user typed. The daemon tidies it and
    /// refuses a blank one.
    pub(crate) fn rename_task(&mut self, task: TaskId, title: String, cx: &mut Context<'_, Self>) {
        self.request(
            tr("app-couldnt-rename-the-task"),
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
            tr("app-couldnt-pin-the-task"),
            move |client| async move { client.pin_task(task, before).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// Unpins `task`.
    pub(crate) fn unpin_task(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        self.request(
            tr("app-couldnt-unpin-the-task"),
            move |client| async move { client.unpin_task(task).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// Puts `task` just above `next_to`, or just below it with `below`, in
    /// `next_to`'s list. The daemon unpins it and moves it into that list's
    /// Project on the way.
    pub(crate) fn place_task(
        &mut self,
        task: TaskId,
        next_to: TaskId,
        below: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            tr("app-couldnt-move-the-task"),
            move |client| async move { client.place_task(task, next_to, below).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// Deletes `task`, which moves its Scratch and Claude Code session to
    /// the trash, and the Outputs in `trash` with them: files outside its
    /// Scratch the user picked one by one. The Task list takes it out when
    /// the daemon says it's gone, and the window closes it if it was open.
    pub(crate) fn delete_task(
        &mut self,
        task: TaskId,
        trash: Vec<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            tr("app-couldnt-delete-the-task"),
            move |client| async move { client.delete_task_trashing(task, trash).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// `task`'s files on disk, for the question before it is deleted, or
    /// `None` when the daemon can't say in time: the question then asks
    /// without them.
    pub(crate) fn task_storage(
        &self,
        task: TaskId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Option<TaskStorage>> {
        let Some(client) = self.client.clone() else {
            return Task::ready(None);
        };
        let asked = self.io.run(async move {
            tokio::time::timeout(STORAGE_LOOKUP_WAIT, client.task_storage(task)).await
        });
        cx.spawn(async move |_, _| match asked.await {
            Some(Ok(Ok(storage))) => Some(storage),
            Some(Ok(Err(error))) => {
                tracing::debug!(%error, "couldn't measure the Task's files");
                None
            }
            Some(Err(_)) => {
                tracing::debug!("the daemon didn't measure the Task's files in time");
                None
            }
            None => None,
        })
    }

    /// Moves `task` into `project`, or out of its Project with `None`.
    pub(crate) fn move_task(
        &mut self,
        task: TaskId,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.request(
            tr("app-couldnt-move-the-task"),
            move |client| async move { client.move_task(task, project).await },
            |_, (), _| {},
            |_| {},
            cx,
        );
    }

    /// `task` was dropped on the pinned Tasks: on the pinned Task `target`,
    /// it takes that place (see [`drop_place`]); on the section itself, it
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
                match drop_place(&pinned, task, target) {
                    Some(DropPlace::Above(before)) => Some(before),
                    Some(DropPlace::Last) => None,
                    None => return,
                }
            }
            None => None,
        };
        self.pin_task(task, before, cx);
    }

    /// `task` was dropped on the unpinned Task `target`: it takes that place
    /// in `target`'s list (see [`drop_place`]), leaving the pinned Tasks
    /// and moving into `target`'s Project, or out of its own, on the way.
    pub(crate) fn drop_on_task(
        &mut self,
        task: TaskId,
        target: TaskId,
        cx: &mut Context<'_, Self>,
    ) {
        let list = sidebar(&self.tasks, &self.projects).list_of(target);
        let (next_to, below) = match drop_place(&list, task, target) {
            Some(DropPlace::Above(next_to)) => (next_to, false),
            Some(DropPlace::Last) => (target, true),
            None => return,
        };
        self.place_task(task, next_to, below, cx);
    }

    /// Where dropping `task` on the row of `target` would put it, for the
    /// line the row draws while a Task is dragged over it: `Some(true)`
    /// just below `target`, `Some(false)` just above, `None` when the drop
    /// changes nothing. `pinned` says `target` is among the pinned Tasks.
    /// It reads the same lists as [`AppState::drop_on_pinned`] and
    /// [`AppState::drop_on_task`], so the line shows what a drop does.
    pub(crate) fn drop_lands_below(
        &self,
        task: TaskId,
        target: TaskId,
        pinned: bool,
    ) -> Option<bool> {
        let sidebar = sidebar(&self.tasks, &self.projects);
        let list: Vec<TaskId> = if pinned {
            sidebar.pinned.iter().map(|shown| shown.id).collect()
        } else {
            sidebar.list_of(target)
        };
        match drop_place(&list, task, target)? {
            DropPlace::Above(next) => Some(next != target),
            DropPlace::Last => Some(true),
        }
    }

    /// `task` was dropped on `project`'s row: it moves into the Project and
    /// shows under it, so a pinned Task is unpinned.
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

    use concierge_client::TaskListEvent;

    use crate::model::selection::Selection;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::state::fake_daemon::{
        FakeDaemon, done, refused, storage_item, task_storage, wait_until,
    };

    const PINNED: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
    const LOOSE: &str = "0190f0e2-6c1e-7b1a-9f00-000000000002";
    const OTHER: &str = "0190f0e2-6c1e-7b1a-9f00-000000000003";
    const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000bb";

    fn task(id: &str) -> TaskInfo {
        TaskInfo {
            id: id.parse().unwrap(),
            title: Some("Receipts".to_owned()),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: concierge_core::Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
            place: 0,
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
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

    #[gpui::test]
    fn a_task_dropped_on_another_takes_its_place_in_that_list(cx: &mut TestAppContext) {
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("place_task" | "delete_task") => done(),
            _ => refused("unsupported", "not in this test"),
        });
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let [pinned, loose, other]: [TaskId; 3] =
            [PINNED, LOOSE, OTHER].map(|id| id.parse().unwrap());
        let tasks = vec![
            TaskInfo {
                pinned: Some(0),
                project: Some(PROJECT.parse().unwrap()),
                ..task(PINNED)
            },
            TaskInfo {
                place: 20,
                ..task(LOOSE)
            },
            TaskInfo {
                place: 10,
                ..task(OTHER)
            },
        ];
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Connected { client, tasks }, cx);
            // On itself: nothing to ask.
            app.drop_on_task(loose, loose, cx);
            // Down its own list onto the last Task: below it.
            app.drop_on_task(loose, other, cx);
            // In from the pinned Tasks and another Project: above it. The
            // daemon unpins and moves it on the way.
            app.drop_on_task(pinned, loose, cx);
            app.delete_task(other, Vec::new(), cx);
        });
        wait_until(cx, |_| {
            fake.requests("place_task").len() == 2 && fake.requests("delete_task").len() == 1
        });
        // Long enough for a request that shouldn't have gone out to arrive.
        std::thread::sleep(std::time::Duration::from_millis(200));
        cx.run_until_parked();

        let places = fake.requests("place_task");
        assert_eq!(places.len(), 2);
        assert!(places.contains(
            &json!({"type": "place_task", "task": LOOSE, "next_to": OTHER, "below": true})
        ));
        assert!(places.contains(
            &json!({"type": "place_task", "task": PINNED, "next_to": LOOSE, "below": false})
        ));
        assert_eq!(
            app.read_with(cx, |app, _| app.error().map(str::to_owned)),
            None
        );
        assert_eq!(
            fake.requests("delete_task"),
            [json!({"type": "delete_task", "task": OTHER})]
        );
    }

    #[gpui::test]
    fn the_drop_line_sits_where_the_drop_puts_the_task(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let [pinned, loose, other]: [TaskId; 3] =
            [PINNED, LOOSE, OTHER].map(|id| id.parse().unwrap());
        let tasks = vec![
            TaskInfo {
                pinned: Some(0),
                ..task(PINNED)
            },
            TaskInfo {
                place: 20,
                ..task(LOOSE)
            },
            TaskInfo {
                place: 10,
                ..task(OTHER)
            },
        ];
        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Resubscribed(tasks)), cx);
        });
        let line = |task, target, pinned: bool| {
            app.read_with(cx, |app, _| app.drop_lands_below(task, target, pinned))
        };

        // Down its own list: below the Task it is over; up it: above.
        assert_eq!(line(loose, other, false), Some(true));
        assert_eq!(line(other, loose, false), Some(false));
        // From the pinned Tasks, or over itself: above, or no line.
        assert_eq!(line(pinned, loose, false), Some(false));
        assert_eq!(line(loose, loose, false), None);
        // Over the only pinned Task, another Task takes its place.
        assert_eq!(line(loose, pinned, true), Some(false));
    }

    #[gpui::test]
    fn a_deleted_task_leaves_the_list_and_closes_if_it_was_open(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let [loose, other]: [TaskId; 2] = [LOOSE, OTHER].map(|id| id.parse().unwrap());
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task(LOOSE), task(OTHER)])),
                cx,
            );
            app.select(Some(loose), cx);

            app.receive(ListFeed::Event(TaskListEvent::Deleted(other)), cx);
            assert_eq!(app.selection(), Some(Selection::Task(loose)));
            app.receive(ListFeed::Event(TaskListEvent::Deleted(loose)), cx);
        });

        app.read_with(cx, |app, _| {
            assert_eq!(app.selection(), None);
            assert_eq!(app.tasks().all().count(), 0);
        });
    }

    #[gpui::test]
    fn deleting_a_task_reads_its_files_then_sends_the_picked_ones_to_the_trash(
        cx: &mut TestAppContext,
    ) {
        let notes = "/home/ada/notes.md";
        let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
            Some("task_storage") => task_storage(&json!({
                "id": OTHER, "title": "Receipts", "created": 0, "last_activity": 0,
                "removable_from_server": false,
                "size": 400,
                "items": [storage_item(
                    notes,
                    &json!({"type": "output", "change": "created", "in_scratch": false}),
                    400,
                    false,
                )],
            })),
            Some("delete_task") => done(),
            _ => refused("unsupported", "not in this test"),
        });
        let runtime = runtime::start().unwrap();
        let client = fake.client(&runtime, cx);
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let other: TaskId = OTHER.parse().unwrap();
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Connected {
                    client,
                    tasks: vec![task(OTHER)],
                },
                cx,
            );
        });

        let asked = app.update(cx, |app, cx| app.task_storage(other, cx));
        let found = std::rc::Rc::new(std::cell::RefCell::new(None));
        let seen = found.clone();
        cx.spawn(async move |_| *seen.borrow_mut() = asked.await)
            .detach();
        wait_until(cx, |_| found.borrow().is_some());
        let storage = found.borrow_mut().take().unwrap();
        assert_eq!(storage.items[0].path, std::path::PathBuf::from(notes));

        app.update(cx, |app, cx| {
            app.delete_task(other, vec![storage.items[0].path.clone()], cx);
        });
        wait_until(cx, |_| fake.requests("delete_task").len() == 1);

        assert_eq!(
            fake.requests("delete_task"),
            [json!({"type": "delete_task", "task": OTHER, "trash": [notes]})]
        );
    }
}
