//! Reads, on a connection of their own.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use concierge_core::{
    Access, Automation, AutomationId, ConnectorChoices, MachineId, Output, Project, ProjectId, Run,
    SkillName, TaskId,
};
use concierge_event::Replicated;
use rusqlite::{Connection, OpenFlags};

use crate::catalog::{self, CatalogEntry};
use crate::error::StoreError;
use crate::hashes::{self, KnownHash};
use crate::places::{self, FolderPlace, Owner};
use crate::projection::key;
use crate::query::{
    self, Cursor, DeletedTask, HistoryPage, RecordedOutput, RunSummary, SearchHit, SkillEntry,
    TaskSummary,
};
use crate::replication;
use crate::sharing::{self, SharingAccount, TaskSharing};
use crate::store::{read_meta, read_meta_with_prefix};

mod files;
mod streams;
mod wire;

/// A read-only view of the history database.
///
/// Each `Reader` has its own SQLite connection, so it can live on another
/// thread from the [`Store`](crate::Store) and read while the store writes:
/// WAL lets readers carry on through a commit. Every call sees the latest
/// committed state. Get one from [`Store::reader`](crate::Store::reader),
/// which makes sure the schema is ready first.
#[derive(Debug)]
pub struct Reader {
    connection: Connection,
}

impl Reader {
    pub(crate) fn open(path: &Path) -> Result<Self, StoreError> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(Self { connection })
    }

    /// The value [`Store::append_with_meta`](crate::Store::append_with_meta)
    /// last set for `key`, or `None` if none did.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        read_meta(&self.connection, key)
    }

    /// Lists non-reserved metadata pairs whose keys start with `prefix`, ordered by key.
    ///
    /// # Errors
    ///
    /// Returns the database error if the metadata cannot be read.
    pub fn meta_with_prefix(&self, prefix: &str) -> Result<Vec<(String, String)>, StoreError> {
        read_meta_with_prefix(&self.connection, prefix)
    }

    /// Runs `read` on one state of the log: no commit of the store lands
    /// between its reads, as one between [`Reader::meta`] and
    /// [`Reader::unsent`] could pair a mark with a stream it isn't about.
    ///
    /// # Errors
    ///
    /// What `read` returns, and [`StoreError::Database`] when SQLite fails.
    pub fn snapshot<T>(
        &self,
        read: impl FnOnce(&Self) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let transaction = self.connection.unchecked_transaction()?;
        let value = read(self)?;
        transaction.commit()?;
        Ok(value)
    }

    /// Every Connector in the catalog, in name order.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn catalog(&self) -> Result<Vec<CatalogEntry>, StoreError> {
        catalog::entries(&self.connection)
    }

    /// What the defaults every Task starts from say about Connectors; see
    /// [`defaults_meta`](crate::defaults_meta).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn connector_defaults(&self) -> Result<ConnectorChoices, StoreError> {
        catalog::defaults(&self.connection)
    }

    /// What the Project says about Connectors, or `None` when the store
    /// doesn't know it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn project_connectors(
        &self,
        project: ProjectId,
    ) -> Result<Option<ConnectorChoices>, StoreError> {
        catalog::of_row(&self.connection, "projects", key(project.uuid()))
    }

    /// What the Automation says about Connectors, or `None` when the store
    /// doesn't know it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn automation_connectors(
        &self,
        automation: AutomationId,
    ) -> Result<Option<ConnectorChoices>, StoreError> {
        catalog::of_row(&self.connection, "automations", key(automation.uuid()))
    }

    /// What the Task says about Connectors, or `None` when the store
    /// doesn't know it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn task_connectors(&self, task: TaskId) -> Result<Option<ConnectorChoices>, StoreError> {
        catalog::of_row(&self.connection, "tasks", key(task.uuid()))
    }

    /// Every Project but the deleted ones, in the user's order: those the
    /// user placed by rank, then the rest by name.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn projects(&self) -> Result<Vec<Project>, StoreError> {
        query::projects(&self.connection)
    }

    /// Each Project of [`Reader::projects`], in the same order, with the
    /// rank the user placed it at, or `None` for one never placed.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn project_ranks(&self) -> Result<Vec<(ProjectId, Option<i64>)>, StoreError> {
        query::project_ranks(&self.connection)
    }

    /// Every Project there has been, deleted ones too: the places a Task's
    /// transcript may have been left in.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn every_project(&self) -> Result<Vec<Project>, StoreError> {
        query::every_project(&self.connection)
    }

    /// The Project `project`, or `None` if the store doesn't know it or it
    /// was deleted.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn project(&self, project: ProjectId) -> Result<Option<Project>, StoreError> {
        query::project(&self.connection, project)
    }

    /// Every Task, the most recently active first.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn tasks(&self) -> Result<Vec<TaskSummary>, StoreError> {
        query::tasks(&self.connection)
    }

    /// The Task `task`, or `None` if the store doesn't know it or it was
    /// deleted.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn task(&self, task: TaskId) -> Result<Option<TaskSummary>, StoreError> {
        query::task(&self.connection, task)
    }

    /// Every Task the user deleted, the most recently deleted first, with
    /// the record it had then (ADR 0051).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn deleted_tasks(&self) -> Result<Vec<DeletedTask>, StoreError> {
        query::deleted_tasks(&self.connection)
    }

    /// Every Automation: the ones the user placed by rank, then the rest by
    /// name.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn automations(&self) -> Result<Vec<Automation>, StoreError> {
        query::automations(&self.connection)
    }

    /// The Automation `automation`, or `None` if the store doesn't know it
    /// or it was deleted.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn automation(&self, automation: AutomationId) -> Result<Option<Automation>, StoreError> {
        query::automation(&self.connection, automation)
    }

    /// Every Concierge Skill, by name (ADR 0090).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn skills(&self) -> Result<Vec<SkillEntry>, StoreError> {
        query::skills(&self.connection)
    }

    /// The Concierge Skill called `name`, or `None` if the store doesn't
    /// know it or it was deleted.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn skill(&self, name: &SkillName) -> Result<Option<SkillEntry>, StoreError> {
        query::skill(&self.connection, name)
    }

    /// The Run that the Task `task` is, or `None` when no Automation
    /// started it. It stays after its Automation is deleted.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn run_of_task(&self, task: TaskId) -> Result<Option<Run>, StoreError> {
        query::run_of_task(&self.connection, task)
    }

    /// [`Reader::run_of_task`] as the Automation's history lists it: with how
    /// it ended and whether its Task is gone.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn run_summary_of_task(&self, task: TaskId) -> Result<Option<RunSummary>, StoreError> {
        query::run_summary_of_task(&self.connection, task)
    }

    /// Each Automation of [`Reader::automations`], in the same order, with
    /// the rank the user placed it at, or `None` for one never placed.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn automation_ranks(&self) -> Result<Vec<(AutomationId, Option<i64>)>, StoreError> {
        query::automation_ranks(&self.connection)
    }

    /// The latest `limit` Runs of `automation` (at most
    /// [`MAX_PAGE`](crate::MAX_PAGE)), newest first, each with how it ended.
    /// They stay after the Automation is deleted.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn run_history(
        &self,
        automation: AutomationId,
        limit: usize,
    ) -> Result<Vec<RunSummary>, StoreError> {
        query::run_history(&self.connection, automation, limit)
    }

    /// The newest Run of `automation` that `machine` started, ended or not.
    /// Each of an Automation's Run machines asks this about its own Runs
    /// before a Trigger starts another (ADR 0092).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn newest_run_on(
        &self,
        automation: AutomationId,
        machine: MachineId,
    ) -> Result<Option<Run>, StoreError> {
        query::newest_run_on(&self.connection, automation, machine)
    }

    /// Every Run, of any Automation, that `machine` started and nothing has
    /// recorded the end of yet, oldest first. The daemon marks the ones whose
    /// Task isn't running as interrupted when it starts. A Run another
    /// Machine started is that Machine's to close.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn unfinished_runs(&self, machine: MachineId) -> Result<Vec<Run>, StoreError> {
        query::unfinished_runs(&self.connection, machine)
    }

    /// The Outputs of `task`, by path. A deleted Task keeps its Outputs.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn outputs(&self, task: TaskId) -> Result<Vec<Output>, StoreError> {
        query::outputs(&self.connection, task)
    }

    /// [`Reader::outputs`], each with the Machine whose activity last made
    /// or changed the file, which is where it is (ADR 0076).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn outputs_with_machines(&self, task: TaskId) -> Result<Vec<RecordedOutput>, StoreError> {
        query::outputs_with_machines(&self.connection, task)
    }

    /// The Folders `project` has attached, in the order they were attached,
    /// each with where `machine` has it (ADR 0076). Empty for a Project the
    /// store doesn't know.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn project_folder_places(
        &self,
        project: ProjectId,
        machine: MachineId,
    ) -> Result<Vec<FolderPlace>, StoreError> {
        places::of(&self.connection, Owner::Project(project.uuid()), machine)
    }

    /// The Folders `task` attached itself, in the order they were attached,
    /// each with where `machine` has it (ADR 0076). The Folders of its
    /// Project aren't here. Empty for a Task the store doesn't know.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn task_folder_places(
        &self,
        task: TaskId,
        machine: MachineId,
    ) -> Result<Vec<FolderPlace>, StoreError> {
        places::of(&self.connection, Owner::Task(task.uuid()), machine)
    }

    /// The highest sequence number held of each Machine's events; see
    /// [`Store::holds`](crate::Store::holds).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn holds(&self) -> Result<Vec<(MachineId, u64)>, StoreError> {
        replication::holds(&self.connection)
    }

    /// The sequence number of the last event this Machine wrote, 0 before
    /// the first. What the Sync server holds of them is subtracted from it
    /// to say how many are still unsent.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] when SQLite fails.
    pub fn last_own_sequence(&self) -> Result<u64, StoreError> {
        replication::last_sequence(&self.connection, self.local()?)
    }

    /// The events of This Machine only's stream with a sequence number above
    /// `after`, in sequence order: at most `max_events` (none for 0), and as
    /// many as fit in `max_bytes` of payload. An event bigger than
    /// `max_bytes` is still given when it is the first, so a batch never
    /// stalls on one. Empty when there are none.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn own_events_after(
        &self,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Replicated>, StoreError> {
        replication::own_events_after(
            &self.connection,
            self.local()?,
            after,
            max_events,
            max_bytes,
        )
    }

    /// What this Machine remembers of `directory` and of every file under
    /// it, by path: what it read, and when the file was last changed then
    /// (ADR 0074).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn known_hashes_under(&self, directory: &Path) -> Result<Vec<KnownHash>, StoreError> {
        hashes::under(&self.connection, directory)
    }

    /// A page of `task`'s history, newest first: up to `limit` events
    /// (at most [`MAX_PAGE`](crate::MAX_PAGE)) from just before `before`,
    /// or from the newest when `before` is `None`. An event this version
    /// can't read, such as one from a newer Concierge, is left out.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn history(
        &self,
        task: TaskId,
        before: Option<Cursor>,
        limit: usize,
    ) -> Result<HistoryPage, StoreError> {
        query::history(&self.connection, task, before, limit)
    }

    /// The Access level and Grants `task` had just before the event at
    /// `before`: what the newest of its creation and Access changes ordered
    /// before that event set, on this Account's Machines. `None` when the
    /// store holds neither, as when another Machine's events arrived before
    /// the Task's creation, or another Account started the Task.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`].
    pub fn access_before(
        &self,
        task: TaskId,
        before: Cursor,
    ) -> Result<Option<Access>, StoreError> {
        query::access_before(&self.connection, task, before)
    }

    /// What `task` said about Connectors just before the event at
    /// `before`: what the newest of its Connector changes ordered before
    /// that event set, on this Account's Machines. `None` when there is
    /// none, as for a Task that never changed them.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`].
    pub fn connectors_before(
        &self,
        task: TaskId,
        before: Cursor,
    ) -> Result<Option<ConnectorChoices>, StoreError> {
        query::connectors_before(&self.connection, task, before)
    }

    /// What the user allowed to delete for the rest of `task`, on any of
    /// this Account's Machines: the deleter of every permission prompt
    /// answered "Allow for the rest of this Task" (ADR 0084). A
    /// Collaborator's answers are theirs (ADR 0086).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`].
    pub fn allowed_for_task(&self, task: TaskId) -> Result<BTreeSet<String>, StoreError> {
        query::allowed_for_task(&self.connection, task)
    }

    /// How many times an agent of `task`'s agent was set to work, on any
    /// Machine (ADR 0326). Returns the count.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`].
    pub fn agents_started(&self, task: TaskId) -> Result<u32, StoreError> {
        query::agents_started(&self.connection, task)
    }

    /// Who shares `task`: the Account that started it, when that is
    /// another Account, and every Collaborator it invited, removed ones
    /// included (ADR 0086).
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn sharing(&self, task: TaskId) -> Result<TaskSharing, StoreError> {
        sharing::of_task(&self.connection, task)
    }

    /// Every other Account's Machine whose events this log holds, because
    /// a Task is shared, with its Account.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn other_accounts_machines(&self) -> Result<Vec<(MachineId, SharingAccount)>, StoreError> {
        sharing::other_machines(&self.connection)
    }

    /// The messages and tool output that contain every word of `query`,
    /// best match first, up to `limit` of them (at most
    /// [`MAX_PAGE`](crate::MAX_PAGE)). The last word also matches longer
    /// words it starts, so results come while the user types.
    ///
    /// Only the 2,000 most recent matches are ranked, which keeps a search
    /// for a common word fast. A rarer query is ranked over all of history.
    /// A hit can belong to a Task the store hasn't seen created, when its
    /// events arrived first, so [`Reader::task`] may return `None` for it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Database`] or [`StoreError::Corrupt`].
    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>, StoreError> {
        query::search(&self.connection, query, limit)
    }
}
