//! Recording what happens and telling subscribers.

use std::mem;
use std::sync::Arc;

use concierge_core::{Access, Harness, RunOutcome, Task, TaskId};
use concierge_event::{
    AutomationEvent, Event, NoticeRemedy, PermissionOutcome, Recorded, TaskActivity, TaskEvent,
};
use concierge_protocol::{
    AnswerId, Author, Entry, EntryKind, Failure, FailureKind, PermissionPrompt, PromptAgent,
    QuestionPrompt, QuestionResolution, RequestId, Resolution, TaskInfo, TaskState, TaskStatus,
    TurnOutcome, Update, turn_failed_notice,
};

use concierge_store::SealedKey;

use super::gate::WITHDRAWN;
use super::{Actor, Asking, Waiting, describe};
use crate::config::RUN_IDLE;
use crate::connection::ConnectionId;
use crate::notify::{Need, Notice};
use crate::registry::Shared;
use crate::sync::files;
use crate::task::failed::Failed;
use crate::task::outputs::Roots;
use crate::task::record;

impl Actor {
    /// Appends `events` to the store and tells subscribers about them.
    pub(super) async fn record(&mut self, events: Vec<Event>) -> Result<(), Failure> {
        let recorded = self.shared.store.append(events).await;
        self.take_recorded(recorded).await
    }

    /// Appends `event`, an invitation or a removal, with the Task keys it
    /// carries sealed (ADR 0098), and tells subscribers about it.
    pub(super) async fn record_sealed(
        &mut self,
        event: Event,
        sealed: Vec<SealedKey>,
    ) -> Result<(), Failure> {
        let recorded = self.shared.store.append_sealed(event, sealed).await;
        self.take_recorded(recorded).await
    }

    /// The Task's roots, read only when `recorded` holds an Output, else
    /// none, as nothing else is judged by them. Returns them.
    pub(super) async fn roots_of(&mut self, recorded: &[Recorded]) -> Roots {
        let outputs = recorded.iter().any(|recorded| {
            matches!(
                recorded.event,
                Event::Activity(TaskActivity::OutputRecorded { .. })
            )
        });
        if outputs {
            roots(Arc::clone(&self.shared), self.task.clone()).await
        } else {
            Roots::default()
        }
    }

    /// Folds what an append recorded, `recorded`, into the actor and tells
    /// subscribers.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when the append failed.
    pub(super) async fn take_recorded(
        &mut self,
        recorded: Result<Vec<Recorded>, crate::store::StoreFailure>,
    ) -> Result<(), Failure> {
        let recorded = recorded.map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't save this Task's history. ({})", describe(&error)),
            )
        })?;
        let roots = self.roots_of(&recorded).await;
        let accesses = accesses_before(&self.shared, self.task.id(), &recorded).await;
        self.fold_recorded(&recorded, &accesses, &roots, Origin::Here);
        Ok(())
    }

    /// Takes `recorded` into what the actor knows of the Task and tells
    /// subscribers, as the events came: written here, or written by another
    /// Machine and taken in by the store. The calls `claude` left open are
    /// followed only for what was written here: another Machine's calls
    /// are its own to close, and so are its answers. `accesses` holds the
    /// Task's Access just before each of `recorded`, as [`accesses_before`]
    /// reads it. `roots` tell the Task's Work files from its Outputs, and
    /// `origin` says who wrote the events. What another Account allowed is its
    /// own (ADR 0066).
    pub(super) fn fold_recorded(
        &mut self,
        recorded: &[Recorded],
        accesses: &[Option<Access>],
        roots: &Roots,
        origin: Origin,
    ) {
        let mut renamed = false;
        for (index, recorded) in recorded.iter().enumerate() {
            match origin {
                Origin::Here => self.note_recorded(recorded),
                Origin::Elsewhere => self.last_at = self.last_at.max(recorded.at),
            }
            if recorded.event.is_activity() {
                self.last_activity = recorded.at.wall_millis();
            }
            if let Some(place) = recorded.event.place(recorded.at) {
                self.place = place;
            }
            if let Event::Activity(TaskActivity::PermissionAsked {
                deleter: Some(deleter),
                outcome: PermissionOutcome::AllowedForTask,
                ..
            }) = &recorded.event
                && !self.company.senders.is_other(recorded.id.machine)
            {
                self.allowed_for_task.insert(deleter.clone());
            }
            if let Event::Task(TaskEvent::Renamed { title, .. }) = &recorded.event {
                self.title = Some(title.to_string());
                renamed = true;
            }
            let before = accesses.get(index).copied().flatten();
            if let Some(entry) = record::entry(recorded, before, roots) {
                let entry = self.company.senders.name(entry, recorded);
                let entry = record::failed_here(entry, origin == Origin::Here);
                self.last_entry = Some(entry.id);
                if origin == Origin::Here && is_own_answer(&entry) {
                    self.answers.recorded(entry.id);
                }
                self.broadcast(&Update::Entry { entry });
            }
        }
        if renamed {
            self.changed();
        } else {
            self.shared.publish(&self.info());
        }
    }

    /// Tells the user something about the Task, in its history and to its
    /// subscribers.
    pub(super) async fn notice(&mut self, text: String) {
        self.notice_with(text, None).await;
    }

    /// [`Actor::notice`], with where it sends the user to deal with it.
    pub(super) async fn notice_with(&mut self, text: String, remedy: Option<NoticeRemedy>) {
        let task = self.task.id();
        self.record_activities(vec![TaskActivity::Notice {
            task,
            text,
            remedy,
            cause: None,
        }])
        .await;
    }

    /// Records what Claude did. A store that fails is logged; the Task goes
    /// on.
    pub(super) async fn record_activities(&mut self, activities: Vec<TaskActivity>) {
        if activities.is_empty() {
            return;
        }
        let events = activities.into_iter().map(Event::from).collect();
        if let Err(failure) = self.record(events).await {
            tracing::error!(task = %self.task.id(), %failure, "Claude's activity wasn't saved");
        }
    }

    /// Records the files that appeared or changed in the Scratch since the
    /// last look.
    pub(super) async fn settle_outputs(&mut self) {
        let task = self.task.id();
        let activities = self
            .outputs
            .settle()
            .await
            .into_iter()
            .map(|output| TaskActivity::OutputRecorded { task, output })
            .collect();
        self.record_activities(activities).await;
    }

    /// The turn failed, as `failed` says: the history gets why, and then the
    /// turn ends as [`Actor::finish_turn`] has it.
    pub(super) async fn fail_turn(&mut self, failed: Failed) {
        self.answers.end();
        self.record_activities(vec![TaskActivity::Notice {
            task: self.task.id(),
            text: turn_failed_notice(&failed.message),
            remedy: None,
            cause: Some(failed.cause),
        }])
        .await;
        self.finish_turn(TurnOutcome::Failed {
            message: failed.message,
        })
        .await;
    }

    /// Tells subscribers a turn ended as `outcome`. One that failed goes
    /// through [`Actor::fail_turn`]. The caller settles the status.
    ///
    /// When the Task is a Run, its first turn ending is the Run's end. A
    /// Computer use session lasts one turn; the next asks again. Nobody waits
    /// to write to a Run, so its Harness stops once the Task has nothing left
    /// to do; a Chat's waits for a reply (ADR 0168).
    pub(super) async fn finish_turn(&mut self, outcome: TurnOutcome) {
        self.answers.end();
        self.shared.computer_use.turn_ended(self.task.id());
        self.idle_stop = if self.run.is_some() {
            RUN_IDLE
        } else {
            self.shared.chat_idle
        };
        self.end_run(&outcome).await;
        self.broadcast(&Update::TurnFinished { outcome });
        self.turn_ended();
    }

    /// Records how the Run this Task is ended, once: the Task's first turn
    /// is the Run. Later turns are the user's.
    pub(super) async fn end_run(&mut self, turn: &TurnOutcome) {
        let Some(run) = self.run.take() else {
            return;
        };
        let outcome = match turn {
            TurnOutcome::Completed => RunOutcome::Completed,
            TurnOutcome::Failed { .. } => RunOutcome::Failed,
            TurnOutcome::Interrupted => RunOutcome::Interrupted,
        };
        let event = AutomationEvent::RunEnded { run, outcome };
        if let Err(failure) = self.record(vec![event.into()]).await {
            tracing::error!(task = %self.task.id(), %failure, "a Run's end wasn't saved");
        }
    }

    /// Whether the Task is at work: Claude has a turn to work on, or a
    /// Subagent runs, which it can after Claude's turn ended, or an agent it
    /// started on any Harness does or ended with an answer it has yet to get.
    pub(super) fn is_working(&self) -> bool {
        self.has_turn() || self.subagents.is_busy() || self.agents.is_busy()
    }

    /// Whether Claude has a turn to work on: one it's on, an answer it
    /// owes, or a message waiting for it to start.
    pub(super) fn has_turn(&self) -> bool {
        self.turn.is_running() || !self.queued.is_empty() || !self.turn.held.is_empty()
    }

    /// Sets the status from what goes on: a request or Questions waiting
    /// for a client, a turn, or nothing.
    pub(super) fn settle_status(&mut self) {
        let status = if !self.prompts.is_empty() {
            TaskStatus::AwaitingApproval
        } else if !self.questions.is_empty() {
            TaskStatus::AwaitingAnswer
        } else if self.is_working() {
            TaskStatus::Working
        } else if let Some(elsewhere) = self.shared.elsewhere(self.task.id()) {
            elsewhere
        } else {
            TaskStatus::Idle
        };
        self.set_status(status);
    }

    pub(super) fn resolved(&mut self, request: String, resolution: Resolution) {
        self.broadcast(&Update::PermissionResolved {
            request,
            resolution,
        });
        if self.prompts.is_empty() && self.status.awaits_user() {
            self.settle_status();
        }
    }

    pub(super) fn question_resolved(&mut self, request: String, resolution: QuestionResolution) {
        self.broadcast(&Update::QuestionResolved {
            request,
            resolution,
        });
        if self.questions.is_empty() && self.status.awaits_user() {
            self.settle_status();
        }
    }

    /// Withdraws every request and Question that waits. The caller settles
    /// the status.
    pub(super) async fn withdraw_prompts(&mut self) {
        let prompts = mem::take(&mut self.prompts);
        self.withdraw(prompts, WITHDRAWN).await;
        self.withdraw_questions(|_| true);
    }

    /// Withdraws what waits from the turn that just ended: Claude's own
    /// Questions, and every request but those of a Subagent or an agent still
    /// at work, whose Harness still waits on it. The caller settles the
    /// status.
    pub(super) async fn withdraw_turn_prompts(&mut self) {
        let (kept, ended): (Vec<Waiting>, Vec<Waiting>) = mem::take(&mut self.prompts)
            .into_iter()
            .partition(|waiting| {
                waiting
                    .agent
                    .as_deref()
                    .is_some_and(|agent| self.is_at_work(agent))
            });
        self.prompts = kept;
        self.withdraw(ended, WITHDRAWN).await;
        self.withdraw_questions(|asking| asking.agent.is_none());
    }

    /// Withdraws the Questions of `agent`, one the Task's agent started, now
    /// that it ended. The caller settles the status.
    pub(super) fn withdraw_questions_of(&mut self, agent: &str) {
        self.withdraw_questions(|asking| asking.agent.as_deref() == Some(agent));
    }

    /// Withdraws the requests the Subagents Claude Code knows as `agents`
    /// asked, now that they ended. The caller settles the status.
    pub(super) async fn withdraw_prompts_of(&mut self, agents: &[&str]) {
        let (ended, kept): (Vec<Waiting>, Vec<Waiting>) = mem::take(&mut self.prompts)
            .into_iter()
            .partition(|waiting| {
                waiting
                    .agent
                    .as_deref()
                    .is_some_and(|agent| agents.contains(&agent))
            });
        self.prompts = kept;
        self.withdraw(ended, WITHDRAWN).await;
    }

    /// Tells clients `prompts` were withdrawn, and history keeps them. A
    /// call the hook still holds is refused first, with `message`.
    pub(super) async fn withdraw(&mut self, prompts: Vec<Waiting>, message: &str) {
        let mut asked = Vec::with_capacity(prompts.len());
        for waiting in prompts {
            self.release_hook(&waiting, message).await;
            asked.push(self.permission_asked(&waiting, Resolution::Withdrawn));
            self.broadcast(&Update::PermissionResolved {
                request: waiting.prompt.request,
                resolution: Resolution::Withdrawn,
            });
        }
        self.record_activities(asked).await;
    }

    /// Withdraws the Questions that `which` picks.
    fn withdraw_questions(&mut self, which: impl Fn(&Asking) -> bool) {
        let (withdrawn, kept): (Vec<Asking>, Vec<Asking>) = mem::take(&mut self.questions)
            .into_iter()
            .partition(|asking| which(asking));
        self.questions = kept;
        for asking in withdrawn {
            self.broadcast(&Update::QuestionResolved {
                request: asking.prompt.request,
                resolution: QuestionResolution::Withdrawn,
            });
        }
    }

    pub(super) fn set_status(&mut self, status: TaskStatus) {
        // Whether the Task works decides whether changes wait for its turn.
        self.tell_waiting();
        if self.status != status {
            self.status = status.clone();
            self.broadcast(&Update::Status { status });
            self.shared.publish(&self.info());
        }
        // A free Task takes the next message from Ensemblr (ADR 0124).
        self.ensemblr_free();
    }

    /// The title, Approval mode or archive state changed.
    pub(super) fn changed(&mut self) {
        let task = self.info();
        self.broadcast(&Update::TaskChanged { task: task.clone() });
        self.shared.publish(&task);
    }

    /// Sends `update` to live subscribers and restores notifications when the last watcher leaves.
    pub(super) fn broadcast(&mut self, update: &Update) {
        let watched = !self.subscribers.is_empty();
        self.subscribers.retain(|subscriber| {
            subscriber.send(update.clone()) == ensemblr_socket::server::Delivery::Sent
        });
        if watched {
            self.unwatched();
        }
    }

    pub(super) fn unsubscribe(&mut self, connection: ConnectionId, subscription: RequestId) {
        let watched = !self.subscribers.is_empty();
        self.subscribers
            .retain(|subscriber| !subscriber.is(connection, subscription));
        if watched {
            self.unwatched();
        }
    }

    /// Raises a notification for the oldest waiting request, or else the
    /// oldest Questions, if the last subscriber just left: nobody else
    /// would see them.
    fn unwatched(&self) {
        if !self.subscribers.is_empty() {
            return;
        }
        if let Some(oldest) = self.prompts.first() {
            self.notify(&oldest.prompt);
        } else if let Some(oldest) = self.questions.first() {
            self.notify_question(&oldest.prompt);
        }
    }

    /// Tells the user `prompt` waits, unless the daemon is stopping and
    /// it's about to be withdrawn.
    pub(super) fn notify(&self, prompt: &PermissionPrompt) {
        self.raise(
            Need::Approval,
            self.asks(prompt.agent.as_ref()),
            record::prompt_summary(prompt),
        );
    }

    /// Tells the user Claude's Questions wait, unless the daemon is
    /// stopping and they're about to be withdrawn.
    pub(super) fn notify_question(&self, prompt: &QuestionPrompt) {
        let harness = self.asks(prompt.agent.as_ref());
        self.raise(
            Need::Answer,
            harness,
            record::questions::summary(prompt, harness.agent()),
        );
    }

    /// The Harness that asks: that of `agent`, or the Task's own when nobody
    /// else does.
    fn asks(&self, agent: Option<&PromptAgent>) -> Harness {
        agent.map_or_else(|| self.task.harness(), |agent| agent.harness)
    }

    /// Tells the user that `harness` needs them, as `need` and `action` say,
    /// unless the daemon is stopping.
    fn raise(&self, need: Need, harness: Harness, action: String) {
        if self.shared.is_stopping() {
            return;
        }
        self.shared.notifier.user_needed(Notice {
            task: self.task.id(),
            title: self.title.clone(),
            harness,
            need,
            action,
        });
    }

    pub(super) fn has_subscribers(&mut self) -> bool {
        self.subscribers
            .retain(|subscriber| !subscriber.is_closed());
        !self.subscribers.is_empty()
    }

    /// The Task as the Task list shows it. Returns it.
    pub(super) fn info(&self) -> TaskInfo {
        TaskInfo {
            id: self.task.id(),
            title: self.title.clone(),
            archived: self.archived,
            pinned: self.pinned,
            place: self.place,
            project: self.task.project(),
            folders: record::folder_paths(self.task.own_folders()),
            read_only: record::folder_paths(self.task.read_only_marks()),
            places: files::task_places_now(&self.shared, &self.task),
            access: self.task.access().level(),
            grants: self.task.access().grants().iter().collect(),
            approval_mode: self.task.approval_mode(),
            model: self.task.model().map(ToString::to_string),
            thinking_level: self.task.thinking_level(),
            harness: self.task.harness(),
            harness_missing: self.shared.lacks_harness(self.task.harness()),
            can_change_harness: self.can_change_harness(),
            account: self.account(),
            can_change_account: self.can_change_account(),
            status: self.status.clone(),
            created: self.created,
            last_activity: self.last_activity,
            ensemblr_projects: crate::ensemblr::link_infos(self.task.own_ensemblr_projects()),
        }
    }

    /// The Task as a subscriber is first told of it, one that was `showing`
    /// that answer when it was cut off, if any. Returns it.
    pub(super) fn state(&self, showing: Option<AnswerId>) -> TaskState {
        TaskState {
            task: self.info(),
            last_entry: self.last_entry,
            partial: self.answers.partial(),
            answers: self.answers.told(showing),
            prompts: self
                .prompts
                .iter()
                .map(|waiting| waiting.prompt.clone())
                .collect(),
            questions: self
                .questions
                .iter()
                .map(|asking| asking.prompt.clone())
                .collect(),
            options: self.current_options(),
            context_window: self.context_window.usage(),
            subagents: self.running_subagents(),
            held: self.held_messages(),
            waiting: self.waiting(),
            sharing: self.sharing(),
            typing: self.company.typing_now(),
        }
    }
}

/// Returns whether `entry` is a message of Claude's own, not a Subagent's.
const fn is_own_answer(entry: &Entry) -> bool {
    entry.subagent.is_none()
        && matches!(
            entry.kind,
            EntryKind::Message {
                author: Author::Claude,
                ..
            }
        )
}

/// Where events an actor takes in came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    /// This Machine wrote them.
    Here,
    /// Another Machine did (ADR 0073).
    Elsewhere,
}

/// The Task's Access just before each of `recorded` that changes it, read
/// from the store, which holds them already; `None` for the rest. A store
/// that fails is logged, and those changes say the Access level.
pub(super) async fn accesses_before(
    shared: &Shared,
    task: TaskId,
    recorded: &[Recorded],
) -> Vec<Option<Access>> {
    let changes = record::access::changes(recorded);
    if changes.iter().all(Option::is_none) {
        return Vec::new();
    }
    shared
        .store
        .read(move |reader| record::access::accesses_before(reader, task, &changes))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%task, %error, "couldn't read the Task's Access before it changed");
            Vec::new()
        })
}

/// What tells `task`'s Work files from its Outputs (ADR 0057), with its
/// Project's Folders as the store has them now. A store that can't be read
/// leaves the Project's out.
pub(super) async fn roots(shared: Arc<Shared>, task: Task) -> Roots {
    let project = match task.project() {
        Some(project) => shared
            .store
            .read(move |reader| reader.project(project))
            .await
            .unwrap_or_else(|error| {
                tracing::warn!(task = %task.id(), %error, "couldn't read the Task's Project");
                None
            }),
        None => None,
    };
    Roots::of(&shared.layout, &task, project.as_ref())
}
