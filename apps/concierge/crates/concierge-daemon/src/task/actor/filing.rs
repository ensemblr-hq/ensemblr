//! How the Task is filed: its title, its place among the pinned Tasks or
//! in its list, and the Project it is in (ADR 0028, 0030).
//!
//! The first message gives the Task a title from its first line at once,
//! and asks Claude Code for a better one, made the way Claude Code titles
//! its own sessions. That one replaces the first line when it arrives,
//! unless the user named the Task in the meantime.

use std::fmt;
use std::future::pending;
use std::mem;
use std::sync::Arc;

use concierge_core::{Name, ProjectId, TaskId};
use concierge_event::TaskEvent;
use concierge_protocol::{Failure, WaitingChange};
use ensemblr_harness::{PendingTitle, SessionError};

use super::{Actor, Slot, describe};
use crate::projects::unknown_project;
use crate::registry::{Registry, internal, unknown_task};
use crate::sync;
use crate::task::{Command, Filing, record};

impl Registry {
    /// Validates and files a Task while its effective links cannot change.
    pub(crate) async fn move_task(
        &self,
        task: TaskId,
        project: Option<ProjectId>,
    ) -> Result<(), Failure> {
        // Lock before queuing: link changes hold this lock while awaiting
        // the same actor, so the actor must never acquire it itself.
        let _changing = self.projects.lock().await;
        let current = self
            .shared
            .store
            .read(move |reader| reader.task(task))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?
            .task;
        let target = match project {
            Some(id) => Some(self.project(id).await?),
            None => None,
        };
        crate::ensemblr::validate_scope(&current.moved_to(project), target.as_ref())?;
        self.task(task).await?.move_to(project).reply().await
    }
}

/// Where the Task stands with the title Claude Code makes for it.
#[derive(Default)]
pub(super) enum Titling {
    /// It wants none: it has the title it keeps, or no message yet.
    #[default]
    Settled,
    /// Its first message is in: the running `claude` is asked for a title
    /// after this description as soon as there is one.
    Wanted(String),
    /// Claude Code is making the title after this description.
    Waiting {
        title: PendingTitle,
        description: String,
    },
}

impl fmt::Debug for Titling {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Settled => f.write_str("Settled"),
            Self::Wanted(description) => f.debug_tuple("Wanted").field(description).finish(),
            Self::Waiting { description, .. } => f
                .debug_struct("Waiting")
                .field("description", description)
                .finish_non_exhaustive(),
        }
    }
}

/// The title Claude Code is making, once it's ready. Cancel safe, so the
/// actor can wait on it beside everything else.
pub(super) async fn next_title(titling: &mut Titling) -> Result<Option<String>, SessionError> {
    match titling {
        Titling::Waiting { title, .. } => title.await,
        Titling::Settled | Titling::Wanted(_) => pending().await,
    }
}

impl Actor {
    /// Carries out a command about where the Task is filed and whether it
    /// is kept.
    pub(super) async fn handle_filing(&mut self, command: Command) {
        // A client that hung up before its answer doesn't need it.
        match command {
            Command::File { change, reply } => {
                let _gone = reply.send(self.file(change).await);
            }
            Command::Archive { reply } => {
                let _gone = reply.send(self.archive().await);
            }
            Command::Unarchive { reply } => {
                let _gone = reply.send(self.unarchive().await);
            }
            other => {
                tracing::error!(task = %self.task.id(), command = ?other, "not a command about filing; ignored");
            }
        }
    }

    /// Files the Task as `change` says.
    pub(super) async fn file(&mut self, change: Filing) -> Result<(), Failure> {
        match change {
            Filing::Rename(title) => self.rename(title).await,
            Filing::Pin(rank) => self.set_pinned(rank).await,
            Filing::Place(place) => self.set_place(place).await,
            Filing::Move(project) => self.move_to(project).await,
            Filing::Account(account) => self.set_account(account).await,
        }
    }

    /// Gives the Task the title the user chose. A title Claude Code is
    /// still making for it is dropped.
    async fn rename(&mut self, title: Name) -> Result<(), Failure> {
        self.titling = Titling::Settled;
        if self.title.as_deref() == Some(title.as_str()) {
            return Ok(());
        }
        let task = self.task.id();
        self.record(vec![TaskEvent::Renamed { task, title }.into()])
            .await
    }

    /// Asks the running `claude` for a title, if the Task wants one and a
    /// `claude` runs.
    pub(super) fn ask_for_title(&mut self) {
        let Titling::Wanted(description) = &mut self.titling else {
            return;
        };
        let Slot::Running(session) = &mut self.session else {
            return;
        };
        match session.request_title(description) {
            Ok(title) => {
                let description = mem::take(description);
                self.titling = Titling::Waiting { title, description };
            }
            // It has exited, which arrives as the end of its events. The
            // Task still wants a title from the next `claude`.
            Err(error) => {
                tracing::debug!(task = %self.task.id(), error = %describe(&error), "couldn't ask claude for a title");
            }
        }
    }

    /// Takes the title Claude Code made. Without one, the Task keeps the
    /// title from its first message. A `claude` that stopped before it
    /// answered, because the Task moved or changed level, say, leaves the
    /// question to the next one.
    pub(super) async fn titled(&mut self, title: Result<Option<String>, SessionError>) {
        let titling = mem::take(&mut self.titling);
        let title = match title {
            Ok(title) => title,
            Err(SessionError::Exited) => {
                if let Titling::Waiting { description, .. } = titling {
                    self.titling = Titling::Wanted(description);
                    // A message may already have reached the next one.
                    self.ask_for_title();
                }
                return;
            }
            Err(error) => {
                tracing::info!(task = %self.task.id(), error = %describe(&error), "Claude Code made no title; keeping the first line");
                None
            }
        };
        let Some(title) = title.as_deref().and_then(record::title_from) else {
            return;
        };
        if self.title.as_deref() == Some(title.as_str()) {
            return;
        }
        let task = self.task.id();
        if let Err(failure) = self
            .record(vec![TaskEvent::Renamed { task, title }.into()])
            .await
        {
            tracing::error!(task = %task, %failure, "the Task's title wasn't saved");
        }
    }

    /// Pins the Task at `rank`, or unpins it with `None`.
    async fn set_pinned(&mut self, rank: Option<i64>) -> Result<(), Failure> {
        if self.pinned == rank {
            return Ok(());
        }
        let task = self.task.id();
        let event = match rank {
            Some(rank) => TaskEvent::Pinned { task, rank },
            None => TaskEvent::Unpinned { task },
        };
        self.record(vec![event.into()]).await?;
        self.pinned = rank;
        self.changed();
        Ok(())
    }

    /// Puts the Task at `place` among the unpinned Tasks of its list.
    async fn set_place(&mut self, place: i64) -> Result<(), Failure> {
        if self.place == place {
            return Ok(());
        }
        let task = self.task.id();
        // Recording it sets the place and tells the Task list.
        self.record(vec![TaskEvent::Placed { task, place }.into()])
            .await
    }

    /// Moves the Task into `project`, or out of its Project with `None`.
    /// A Task moving into a Project that lives in another Account, or on
    /// This Machine only, goes there with it in the same step (ADR 0133).
    /// The next message starts `claude` again in its new place, resuming
    /// the session. Moving in from no Project widens what the Task reaches,
    /// so a turn at work finishes where it began; moving out, or to another
    /// Project, takes the old Project's Folders away and stops it at once
    /// (ADR 0083). Open Connector reports ask again, since a Task inherits
    /// its Project's choices.
    async fn move_to(&mut self, project: Option<ProjectId>) -> Result<(), Failure> {
        if self.task.project() == project {
            return Ok(());
        }
        // A Project's Folders widen what the Task reaches.
        if project.is_some() {
            self.refuse_shared_into_project()?;
            self.shared.computer_use.refuse_widening()?;
        }
        let widens = self.task.project().is_none();
        let stopped = !widens && self.stop_for_narrowing().await;
        // The Project, checked again where no deletion can slip in.
        let shared = Arc::clone(&self.shared);
        let _alive = shared.project_deletions.read().await;
        let name = match project {
            Some(project) => {
                let known = shared
                    .store
                    .read(move |reader| reader.project(project))
                    .await
                    .map_err(|error| internal(&error))?
                    .ok_or_else(|| unknown_project(project))?;
                Some(known.name().to_string())
            }
            None => None,
        };
        let task = self.task.id();
        let recorded = sync::move_task_into(&shared, task, project).await?;
        self.take_recorded(Ok(recorded)).await?;
        self.task = self.task.clone().moved_to(project);
        self.shared.publish_connectors();
        match (project, name) {
            (Some(project), _) if widens => {
                self.widened(WaitingChange::Project { project }).await;
            }
            (_, Some(name)) => {
                self.narrowed(stopped, &format!("the Task moved into {name}"))
                    .await;
            }
            (_, None) => {
                self.narrowed(stopped, "the Task moved out of its Project")
                    .await;
            }
        }
        self.changed();
        Ok(())
    }
}
