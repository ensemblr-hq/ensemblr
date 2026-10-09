//! The order the user gives the sidebar's lists by dragging: Tasks among
//! the unpinned ones of their list, and Projects (ADR 0030).
//!
//! An unpinned Task's place is a number, the highest first: when it
//! started or when the user last wrote in it, or one between its new
//! neighbours' once the user drags it. A Project the user placed has a
//! rank, the lowest first, and comes before every Project never placed.
//! Both are given the way pinned Tasks' ranks are, by [`pins::place`].

use concierge_core::{ProjectId, TaskId};
use concierge_protocol::{Failure, FailureKind};
use concierge_store::{Event, ProjectEvent, Reader};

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
        if before == Some(project) {
            return Ok(());
        }
        let _changing = self.projects.lock().await;
        // Fails for a Project the store doesn't know.
        self.project(project).await?;
        let others: Vec<(ProjectId, Option<i64>)> = self
            .shared
            .store
            .read(Reader::project_ranks)
            .await
            .map_err(|error| internal(&error))?
            .into_iter()
            .filter(|(id, _)| *id != project)
            .collect();
        let ranked: Option<Vec<(ProjectId, i64)>> = others
            .iter()
            .map(|(id, rank)| rank.map(|rank| (*id, rank)))
            .collect();
        let placed = if let Some(ranked) = ranked {
            pins::place(&ranked, project, before)
        } else {
            let index = before
                .and_then(|before| others.iter().position(|(id, _)| *id == before))
                .unwrap_or(others.len());
            pins::renumber(others.iter().map(|(id, _)| *id), project, index)
        };
        let events = placed
            .into_iter()
            .map(|(project, rank)| Event::Project(ProjectEvent::Placed { project, rank }))
            .collect();
        self.shared
            .store
            .append(events)
            .await
            .map_err(|error| internal(&error))?;
        Ok(())
    }
}
