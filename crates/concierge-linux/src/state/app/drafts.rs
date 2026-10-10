//! What other apps shared, on its way to a Task's Composer as a draft
//! (ADR 0038). [`AppState`] keeps it until the Task's Composer opens and
//! takes it; nothing here sends anything.

use concierge_core::{ProjectId, Share, TaskId};
use gpui::Context;

use super::{AppState, DraftWaiting};
use crate::model::status::Connection;

impl AppState {
    /// Opens `task` with `share` in its Composer, after any draft already
    /// waiting for it. A Composer that is open takes it at once; one that
    /// opens later takes it then.
    pub(crate) fn share_to_task(&mut self, task: TaskId, share: Share, cx: &mut Context<'_, Self>) {
        if self.connection == Connection::Ready && self.tasks.get(task).is_none() {
            self.report(format!("Couldn't share: Concierge has no Task {task}."), cx);
            return;
        }
        let draft = match self.drafts.remove(&task) {
            Some(waiting) => waiting.merged(share),
            None => share,
        };
        self.drafts.insert(task, draft);
        cx.emit(DraftWaiting(task));
        self.select(Some(task), cx);
    }

    /// Starts a Task in `project`, or a Chat with none, and opens it with
    /// `share` in its Composer.
    pub(crate) fn share_to_new_task(
        &mut self,
        project: Option<ProjectId>,
        share: Share,
        cx: &mut Context<'_, Self>,
    ) {
        let failure = if project.is_some() {
            "Couldn't start a Task"
        } else {
            "Couldn't start a Chat"
        };
        self.start_task(failure, project, Vec::new(), Some(share), cx);
    }

    /// Takes the draft waiting for `task`'s Composer.
    pub(crate) fn take_draft(&mut self, task: TaskId) -> Option<Share> {
        self.drafts.remove(&task)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, Share, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, DraftWaiting, ListFeed};

    fn app(cx: &mut TestAppContext) -> (Entity<AppState>, Runtime) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        (cx.new(|_| AppState::new(io)), runtime)
    }

    fn task(n: u8) -> TaskInfo {
        TaskInfo {
            id: format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
                .parse::<TaskId>()
                .unwrap(),
            title: None,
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
            place: 0,
        }
    }

    fn connected(app: &Entity<AppState>, cx: &mut TestAppContext) {
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1)])),
                cx,
            );
        });
    }

    #[gpui::test]
    fn a_share_waits_for_its_tasks_composer_and_opens_the_task(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let hearing = heard.clone();
        cx.update(|cx| {
            cx.subscribe(&app, move |_, waiting: &DraftWaiting, _| {
                hearing.borrow_mut().push(waiting.0);
            })
            .detach();
        });
        let id = task(1).id;

        app.update(cx, |app, cx| {
            app.share_to_task(id, Share::new().with_text("one"), cx);
            app.share_to_task(id, Share::new().with_file("/tmp/a"), cx);
        });

        assert_eq!(*heard.borrow(), [id, id]);
        app.update(cx, |app, _| {
            assert_eq!(app.selected(), Some(id));
            let draft = app.take_draft(id).expect("the draft waits");
            assert_eq!(draft.text(), "one");
            assert_eq!(draft.files().len(), 1);
            assert_eq!(app.take_draft(id), None);
        });
    }

    #[gpui::test]
    fn a_share_for_a_task_the_daemon_doesnt_have_is_refused(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx);
        let unknown = task(9).id;

        app.update(cx, |app, cx| {
            app.share_to_task(unknown, Share::new().with_text("x"), cx);
        });

        app.update(cx, |app, _| {
            assert_eq!(app.selected(), None);
            assert_eq!(app.take_draft(unknown), None);
            assert!(app.error().unwrap().contains("no Task"));
        });
    }
}
