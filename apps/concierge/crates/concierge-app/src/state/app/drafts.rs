//! The composers' drafts, and what other apps shared on its way into one
//! (ADR 0039, 0043).
//!
//! Every composer saves what it holds here after each change, by its Task
//! or as the Quick panel's new Chat, and finds it again when it opens.
//! [`AppState`] keeps a Share until its Task's Composer opens and takes it
//! into that draft, starts the new Task a Share asked for once the daemon
//! answers, and hands a Share back to the Share picker when it can't go
//! where it was sent, so nothing the user shared is lost. Nothing here sends
//! anything.

use std::path::PathBuf;

use concierge_core::{ProjectId, Share, TaskId};
use gpui::Context;

use super::{ALREADY_STARTING, AppState, DraftReturned, DraftWaiting, ShareReturned, failed};
use crate::model::draft::{Draft, DraftFor};
use crate::model::grants::HELD_BACK;
use crate::model::selection::Selection;
use crate::model::status::Connection;
use crate::words::{tr, tr_with};

impl AppState {
    /// Opens `task` with `share` in its Composer, after any draft already
    /// waiting for it. A Composer that is open takes it at once; one that
    /// opens later takes it then. Before the daemon has answered, the Share
    /// waits: a Task it turns out not to have hands it back.
    pub(crate) fn share_to_task(&mut self, task: TaskId, share: Share, cx: &mut Context<'_, Self>) {
        if self.connection == Connection::Ready && self.tasks.get(task).is_none() {
            Self::return_share(share, no_such_task(task), cx);
            return;
        }
        let draft = match self.shares.remove(&task) {
            Some(waiting) => waiting.merged(share),
            None => share,
        };
        self.shares.insert(task, draft);
        cx.emit(DraftWaiting(task));
        self.select(Some(task), cx);
    }

    /// Starts a Task in `project`, or a Chat with none, and opens it with
    /// `share` in its Composer. Before the daemon has answered, as when the
    /// Share started the app, the Task starts once it does. When no Task can
    /// start, the Share goes back to the picker.
    pub(crate) fn share_to_new_task(
        &mut self,
        project: Option<ProjectId>,
        share: Share,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(refusal) = self.new_task_refusal() {
            Self::return_share(share, refusal.to_owned(), cx);
            return;
        }
        let Some(client) = self.client.clone() else {
            let share = match self.waiting_new_task.take() {
                Some((_, waiting)) => waiting.merged(share),
                None => share,
            };
            self.waiting_new_task = Some((project, share));
            cx.notify();
            return;
        };
        self.creating = true;
        let created = self
            .io
            .run(async move { client.create_task_with_defaults(project, Vec::new()).await });
        cx.spawn(async move |this, cx| {
            let created = created.await;
            let _gone = this.update(cx, |this, cx| {
                this.creating = false;
                match created {
                    Some(Ok(task)) => {
                        let id = task.id;
                        this.tasks.changed(task);
                        this.share_to_task(id, share, cx);
                    }
                    Some(Err(error)) => {
                        Self::return_share(
                            share,
                            failed(tr("app-couldnt-start-a-task"), &error),
                            cx,
                        );
                    }
                    // The runtime is shutting down with the app.
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Takes the Share waiting for `task`'s Composer.
    pub(crate) fn take_draft(&mut self, task: TaskId) -> Option<Share> {
        self.shares.remove(&task)
    }

    /// The draft `owner`'s composer left, if any.
    pub(crate) fn composer_draft(&self, owner: DraftFor) -> Option<&Draft> {
        self.composer_drafts.get(owner)
    }

    /// Keeps what `owner`'s composer holds now; an empty one clears it.
    pub(crate) fn save_composer_draft(&mut self, owner: DraftFor, draft: Draft) {
        self.composer_drafts.save(owner, draft);
    }

    /// Every file a composer's draft holds, so a pasted picture one still
    /// holds isn't cleared away.
    pub(crate) fn draft_files(&self) -> Vec<PathBuf> {
        self.composer_drafts.files().cloned().collect()
    }

    /// Puts the message `task` couldn't send back into its draft, whether
    /// or not a composer for it is open (ADR 0043).
    pub(crate) fn give_back_draft(&mut self, task: TaskId, text: String, files: Vec<PathBuf>) {
        self.composer_drafts
            .give_back(DraftFor::Task(task), text, files);
    }

    /// Puts a message `task` couldn't send, which no box holds any more,
    /// into its draft after what the draft holds. A Composer open on the
    /// Task takes the draft up again, so its next save keeps the message
    /// (ADR 0052).
    pub(crate) fn add_back_to_draft(
        &mut self,
        task: TaskId,
        text: &str,
        files: Vec<PathBuf>,
        cx: &mut Context<'_, Self>,
    ) {
        self.composer_drafts
            .add_back(DraftFor::Task(task), text, files);
        cx.emit(DraftReturned(task));
    }

    /// Why no new Task can start now, if one can't.
    pub(crate) fn new_task_refusal(&self) -> Option<&'static str> {
        if self.new_work_held_back() {
            Some(HELD_BACK.get())
        } else if self.is_busy() {
            Some(ALREADY_STARTING.get())
        } else {
            None
        }
    }

    /// Places what waited for the daemon, once it has answered: the new
    /// Task a Share asked for starts, and a Share for a Task the daemon
    /// doesn't have goes back to the picker.
    pub(super) fn place_shares(&mut self, cx: &mut Context<'_, Self>) {
        let unknown: Vec<TaskId> = self
            .shares
            .keys()
            .copied()
            .filter(|task| self.tasks.get(*task).is_none())
            .collect();
        for task in unknown {
            if self.selection == Some(Selection::Task(task)) {
                self.open(None, cx);
            }
            if let Some(share) = self.shares.remove(&task) {
                Self::return_share(share, no_such_task(task), cx);
            }
        }
        if let Some((project, share)) = self.waiting_new_task.take() {
            self.share_to_new_task(project, share, cx);
        }
    }

    /// Hands `share` back for the Share picker to show again, saying why.
    fn return_share(share: Share, problem: String, cx: &mut Context<'_, Self>) {
        tracing::warn!(%problem, "a Share went back to the Share picker");
        cx.emit(ShareReturned { share, problem });
        cx.notify();
    }
}

/// What the picker says about a Share for a Task the daemon doesn't have.
fn no_such_task(task: TaskId) -> String {
    tr_with("app-no-such-task", &[("task", task.to_string().into())])
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use concierge_client::{TaskInfo, TaskListEvent, TaskStatus};
    use concierge_core::{AccessLevel, ApprovalMode, Share, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};
    use tokio::runtime::Runtime;

    use crate::model::draft::{Draft, DraftFor};
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, DraftWaiting, ListFeed, ShareReturned};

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

    fn connected(app: &Entity<AppState>, cx: &mut TestAppContext) {
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![task(1)])),
                cx,
            );
        });
    }

    /// The Shares `app` hands back to the picker, as they come.
    fn returned(
        app: &Entity<AppState>,
        cx: &mut TestAppContext,
    ) -> Rc<RefCell<Vec<ShareReturned>>> {
        let heard = Rc::new(RefCell::new(Vec::new()));
        let hearing = heard.clone();
        cx.update(|cx| {
            cx.subscribe(app, move |_, returned: &ShareReturned, _| {
                hearing.borrow_mut().push(returned.clone());
            })
            .detach();
        });
        heard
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
    fn an_archived_tasks_draft_stays_and_a_deleted_ones_goes(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx);
        let owner = DraftFor::Task(task(1).id);
        app.update(cx, |app, cx| {
            app.save_composer_draft(owner, Draft::new("half done".to_owned(), 4, Vec::new()));
            let archived = TaskInfo {
                archived: true,
                ..task(1)
            };
            app.receive(ListFeed::Event(TaskListEvent::Changed(archived)), cx);
        });
        app.read_with(cx, |app, _| {
            assert_eq!(
                app.composer_draft(owner).map(Draft::text),
                Some("half done")
            );
        });

        app.update(cx, |app, cx| {
            app.receive(ListFeed::Event(TaskListEvent::Deleted(task(1).id)), cx);
        });

        app.read_with(cx, |app, _| assert_eq!(app.composer_draft(owner), None));
    }

    #[gpui::test]
    fn a_share_for_a_task_the_daemon_doesnt_have_goes_back_to_the_picker(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        connected(&app, cx);
        let heard = returned(&app, cx);
        let unknown = task(9).id;

        app.update(cx, |app, cx| {
            app.share_to_task(unknown, Share::new().with_text("x"), cx);
        });

        assert_eq!(heard.borrow().len(), 1);
        assert_eq!(heard.borrow()[0].share.text(), "x");
        app.update(cx, |app, _| {
            assert_eq!(app.selected(), None);
            assert_eq!(app.take_draft(unknown), None);
        });
    }

    #[gpui::test]
    fn a_share_sent_before_the_daemon_answers_waits_and_then_finds_its_task_or_not(
        cx: &mut TestAppContext,
    ) {
        let (app, _runtime) = app(cx);
        let heard = returned(&app, cx);
        let (known, unknown) = (task(1).id, task(9).id);
        app.update(cx, |app, cx| {
            app.share_to_task(known, Share::new().with_text("kept"), cx);
            app.share_to_task(unknown, Share::new().with_text("lost?"), cx);
        });
        assert_eq!(heard.borrow().len(), 0);

        connected(&app, cx);

        assert_eq!(heard.borrow().len(), 1);
        assert_eq!(heard.borrow()[0].share.text(), "lost?");
        app.update(cx, |app, _| {
            assert_eq!(app.take_draft(known).unwrap().text(), "kept");
        });
    }

    #[gpui::test]
    fn a_new_task_share_waits_for_the_daemon_instead_of_failing(cx: &mut TestAppContext) {
        let (app, _runtime) = app(cx);
        let heard = returned(&app, cx);

        app.update(cx, |app, cx| {
            app.share_to_new_task(None, Share::new().with_text("one"), cx);
            app.share_to_new_task(None, Share::new().with_text("two"), cx);
        });

        assert_eq!(heard.borrow().len(), 0);
        app.update(cx, |app, _| {
            let (project, share) = app.waiting_new_task.clone().expect("the Share waits");
            assert_eq!(project, None);
            assert_eq!(share.text(), "one\n\ntwo");
            assert_eq!(app.error(), None);
        });
    }

    #[gpui::test]
    fn a_new_task_share_goes_back_to_the_picker_while_a_task_is_being_started(
        cx: &mut TestAppContext,
    ) {
        let (app, _runtime) = app(cx);
        connected(&app, cx);
        let heard = returned(&app, cx);

        app.update(cx, |app, cx| {
            app.creating = true;
            app.share_to_new_task(None, Share::new().with_text("x"), cx);
        });

        assert_eq!(heard.borrow().len(), 1);
        assert!(heard.borrow()[0].problem.contains("already starting"));
    }
}
