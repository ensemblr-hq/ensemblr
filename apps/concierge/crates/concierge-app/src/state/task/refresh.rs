//! Reading again what a Folder's mapping or a file that arrived changes, on
//! [`TaskModel`] (ADR 0076): which of the Task's files are only on another
//! Machine, and, when the history shows Outputs, the history itself, whose
//! paths the daemon translates for this Machine as it reads it.
//!
//! Each read runs one at a time. A burst of changes makes one read after the
//! one on its way, not one each.

use std::path::PathBuf;

use concierge_client::{FolderPlace, ProjectInfo};
use gpui::Context;

use super::TaskModel;

/// Where one kind of read stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refresh {
    /// None is on its way.
    Idle,
    /// One is on its way.
    Reading,
    /// One is on its way, and what it reads changed since it started.
    Stale,
}

impl Refresh {
    /// Asks for a read. Returns whether to start it now: not while one is on
    /// its way, which only gets another after it.
    fn ask(&mut self) -> bool {
        self.move_on(Self::Idle, Self::Reading, Self::Stale)
    }

    /// A read ended. Returns whether another is due at once.
    fn end(&mut self) -> bool {
        self.move_on(Self::Stale, Self::Reading, Self::Idle)
    }

    /// Moves to `taken` when it stands at `from`, to `otherwise` when it
    /// doesn't, and says which.
    fn move_on(&mut self, from: Self, taken: Self, otherwise: Self) -> bool {
        let hit = *self == from;
        *self = if hit { taken } else { otherwise };
        hit
    }
}

/// The Folders of a Project and where this Machine has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ProjectPlaces {
    folders: Vec<PathBuf>,
    places: Vec<FolderPlace>,
}

impl ProjectPlaces {
    /// The Folders of `project` and where this Machine has them.
    pub(super) fn of(project: &ProjectInfo) -> Self {
        Self {
            folders: project.folders.clone(),
            places: project.places.clone(),
        }
    }
}

impl TaskModel {
    /// Reads which of the Task's files are only on another Machine. One read
    /// runs at a time; one that fails leaves what is shown.
    pub(super) fn read_outputs_elsewhere(&mut self, cx: &mut Context<'_, Self>) {
        if self.outputs_read.ask() {
            self.start_outputs_read(cx);
        }
    }

    fn start_outputs_read(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.outputs_read = Refresh::Idle;
            return;
        };
        let task = self.id;
        let finished = self
            .app
            .read(cx)
            .io()
            .run(async move { client.outputs(task).await });
        cx.spawn(async move |this, cx| {
            let outputs = match finished.await {
                Some(Ok(outputs)) => Some(outputs),
                Some(Err(error)) => {
                    tracing::debug!(%error, "couldn't tell which Outputs are on another Machine");
                    None
                }
                // The runtime is shutting down with the app.
                None => return,
            };
            let _gone = this.update(cx, |this, cx| {
                if let Some(outputs) = outputs {
                    this.elsewhere_files = outputs
                        .into_iter()
                        .filter_map(|output| output.elsewhere.map(|machine| (output.path, machine)))
                        .collect();
                    this.elsewhere_reads += 1;
                    cx.notify();
                }
                if this.outputs_read.end() {
                    this.start_outputs_read(cx);
                }
            });
        })
        .detach();
    }

    /// Reads again what a mapping or a file that arrived changes: which
    /// files are only on another Machine and, with `history`, the history,
    /// when it shows Outputs. Reading the history is following the Task
    /// afresh, as after a reconnect.
    pub(super) fn refresh_files(&mut self, history: bool, cx: &mut Context<'_, Self>) {
        if history && self.timeline.has_outputs() {
            if self.history_read.ask() {
                self.reattach(cx);
            }
        } else {
            self.read_outputs_elsewhere(cx);
        }
    }

    /// Follows the Task afresh, which reads its history again, and the files
    /// only another Machine has once it is attached.
    fn reattach(&mut self, cx: &mut Context<'_, Self>) {
        if self.app.read(cx).client().is_none() {
            self.history_read = Refresh::Idle;
            return;
        }
        self.follow(cx);
    }

    /// The history was read: reads it again if what it shows changed
    /// meanwhile.
    pub(super) fn attached_again(&mut self, cx: &mut Context<'_, Self>) {
        if self.history_read.end() {
            self.reattach(cx);
        }
    }

    /// Reads the Task's files again when its Project's Folders, or where
    /// this Machine has them, changed.
    pub(super) fn check_project_places(&mut self, cx: &mut Context<'_, Self>) {
        let project = self
            .info
            .as_ref()
            .and_then(|info| info.project)
            .and_then(|id| self.app.read(cx).projects().get(id));
        let same = match (&self.project_places, project) {
            (Some(seen), Some(project)) => {
                seen.folders == project.folders && seen.places == project.places
            }
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.project_places = project.map(ProjectPlaces::of);
        self.refresh_files(true, cx);
    }
}
