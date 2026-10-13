//! The order the user gives the lists by dragging: Tasks among the
//! unpinned ones of their list, Projects (ADR 0030) and Automations.
//!
//! An unpinned Task's place is a number, the highest first: when it
//! started or when the user last wrote in it, or one between its new
//! neighbours' once the user drags it. A Project or an Automation the user
//! placed has a rank, the lowest first, and comes before every one never
//! placed. All are given the way pinned Tasks' ranks are, by
//! [`pins::place`].

use concierge_core::{AutomationId, ProjectId, TaskId};
use concierge_event::{AutomationEvent, Event, ProjectEvent};
use concierge_protocol::{Failure, FailureKind};
use concierge_store::{Reader, StoreError};

use crate::pins;
use crate::registry::{Registry, internal, unknown_task};

impl Registry {
    /// Puts `task` just above `next_to`, or just below it with `below`,
    /// among the unpinned Tasks of `next_to`'s list: the Tasks of its
    /// Project, or those in none. On the way it leaves the pinned Tasks,
    /// and moves into `next_to`'s Project or out of its own, as a move
    /// does.
    pub(crate) async fn place_task(
        &self,
        task: TaskId,
        next_to: TaskId,
        below: bool,
    ) -> Result<(), Failure> {
        if task == next_to {
            return Ok(());
        }
        // Fails for a Task the store doesn't know.
        let handle = self.task(task).await?;
        let project = self.list_of(next_to).await?;
        // A move winds down a turn in progress, so it goes first, without
        // holding up the other pins and places.
        handle.move_to(project).reply().await?;
        let _order = self.pins.lock().await;
        handle.set_pinned(None).reply().await?;
        let summaries = self
            .shared
            .store
            .read(Reader::tasks)
            .await
            .map_err(|error| internal(&error))?;
        // Ranked the way `pins::place` reads them: the highest place first.
        let mut list: Vec<(TaskId, i64)> = summaries
            .iter()
            .filter(|summary| summary.task.id() != task)
            .filter(|summary| !summary.archived && summary.pinned.is_none())
            .filter(|summary| summary.task.project() == project)
            .map(|summary| (summary.task.id(), summary.place.saturating_neg()))
            .collect();
        list.sort_by_key(|&(id, rank)| (rank, id));
        let before = if below {
            list.iter()
                .position(|(id, _)| *id == next_to)
                .and_then(|at| list.get(at + 1))
                .map(|(id, _)| *id)
        } else {
            Some(next_to)
        };
        // Every new place is given even when one fails, so new places never
        // sit among old ones out of order; the first failure is reported.
        let mut failed = None;
        for (id, rank) in pins::place(&list, task, before) {
            let placed = if id == task {
                Ok(handle.clone())
            } else {
                self.task(id).await
            };
            let given = match placed {
                Ok(placed) => placed.set_place(rank.saturating_neg()).reply().await,
                Err(failure) => Err(failure),
            };
            if let Err(failure) = given {
                tracing::warn!(task = %id, %failure, "couldn't give a Task its new place");
                failed.get_or_insert(failure);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// The Project of the list `next_to` is in, refusing a Task that's in
    /// no list: a pinned or an archived one.
    async fn list_of(&self, next_to: TaskId) -> Result<Option<ProjectId>, Failure> {
        let target = self
            .shared
            .store
            .read(move |reader| reader.task(next_to))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(next_to))?;
        if target.pinned.is_some() || target.archived {
            return Err(Failure::new(
                FailureKind::InvalidRequest,
                "A Task goes next to an unpinned Task in the list, not a pinned or archived one.",
            ));
        }
        Ok(target.task.project())
    }

    /// Puts `project` just above `before` among the Projects, or below them
    /// all when `before` is `None` or isn't a Project. The first time a
    /// Project is placed among Projects never placed, every one gets a
    /// rank, in the order they're listed in.
    pub(crate) async fn place_project(
        &self,
        project: ProjectId,
        before: Option<ProjectId>,
    ) -> Result<(), Failure> {
        let list = Placing {
            guard: &self.projects,
            ranks: Reader::project_ranks,
            placed: |project, rank| Event::Project(ProjectEvent::Placed { project, rank }),
        };
        // Fails for a Project the store doesn't know.
        self.place(list, self.project(project), project, before)
            .await
    }

    /// Puts `automation` just above `before` among the Automations, or
    /// below them all when `before` is `None` or isn't an Automation, as
    /// [`Registry::place_project`] places a Project.
    pub(crate) async fn place_automation(
        &self,
        automation: AutomationId,
        before: Option<AutomationId>,
    ) -> Result<(), Failure> {
        let list = Placing {
            guard: &self.automations,
            ranks: Reader::automation_ranks,
            placed: |automation, rank| {
                Event::Automation(AutomationEvent::Placed { automation, rank })
            },
        };
        // Fails for an Automation the store doesn't know.
        self.place(list, self.automation(automation), automation, before)
            .await
    }

    /// Puts `item` just above `before` in `list`, once `known` says the
    /// item is there, holding the list's lock throughout.
    async fn place<Id: Copy + PartialEq + Send + 'static, T>(
        &self,
        list: Placing<'_, Id>,
        known: impl Future<Output = Result<T, Failure>>,
        item: Id,
        before: Option<Id>,
    ) -> Result<(), Failure> {
        if before == Some(item) {
            return Ok(());
        }
        let _changing = list.guard.lock().await;
        known.await?;
        let others: Vec<(Id, Option<i64>)> = self
            .shared
            .store
            .read(list.ranks)
            .await
            .map_err(|error| internal(&error))?
            .into_iter()
            .filter(|(id, _)| *id != item)
            .collect();
        let events = ranks_after_placing(&others, item, before)
            .into_iter()
            .map(|(id, rank)| (list.placed)(id, rank))
            .collect();
        self.shared
            .store
            .append(events)
            .await
            .map_err(|error| internal(&error))?;
        Ok(())
    }
}

/// Reads a list in order, with the rank of each item the user placed.
type ReadRanks<Id> = fn(&Reader) -> Result<Vec<(Id, Option<i64>)>, StoreError>;

/// A list the user orders by dragging, ranked the way Projects are.
struct Placing<'a, Id> {
    /// The lock every change to the list holds.
    guard: &'a tokio::sync::Mutex<()>,
    /// Reads the list in order, with the rank of each item the user placed.
    ranks: ReadRanks<Id>,
    /// The event that gives an item its rank.
    placed: fn(Id, i64) -> Event,
}

/// The ranks that change when `item` goes just above `before` among
/// `others`, listed in order with their ranks, or below them all. While
/// every one has a rank, only `item` gets a new one, between its new
/// neighbours'; otherwise all of them are ranked in the order they're
/// listed in, `item` in its new place.
fn ranks_after_placing<Id: Copy + PartialEq>(
    others: &[(Id, Option<i64>)],
    item: Id,
    before: Option<Id>,
) -> Vec<(Id, i64)> {
    let ranked: Option<Vec<(Id, i64)>> = others
        .iter()
        .map(|(id, rank)| rank.map(|rank| (*id, rank)))
        .collect();
    if let Some(ranked) = ranked {
        pins::place(&ranked, item, before)
    } else {
        let index = before
            .and_then(|before| others.iter().position(|(id, _)| *id == before))
            .unwrap_or(others.len());
        pins::renumber(others.iter().map(|(id, _)| *id), item, index)
    }
}
