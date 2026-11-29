//! [`ProjectModel`]: what the Project screen reads from the daemon on top
//! of what the app already knows about the Project: the Outputs of its
//! Tasks, the start of its Instructions and the files in its Memory (which
//! the user can delete from there), and its Connectors. Each is read when the screen opens, when the daemon
//! comes back, and on [`ProjectModel::refresh`], which the Main window
//! calls when it comes back to the front: the user may have edited the
//! Instructions in their editor meanwhile.

use std::collections::HashSet;
use std::future::Future;

use concierge_client::{
    Client, ClientError, ConnectorScope, InstructionsPreview, ProjectMemory, ProjectOutput,
};
use concierge_core::ProjectId;
use gpui::{AppContext as _, Context, Entity, Subscription, Task};

use crate::state::app::{AppState, NOT_CONNECTED};
use crate::state::connectors::{ConnectorsModel, Target};
use crate::words::tr_with;

/// Something the screen reads from the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Read<T> {
    /// The first read is on its way.
    Loading,
    /// The daemon answered.
    Loaded(T),
    /// The daemon couldn't answer, and why.
    Failed(String),
}

impl<T> Read<T> {
    /// Takes in what the daemon answered. A failure doesn't replace what an
    /// earlier read loaded: that stays on screen.
    fn take(&mut self, answer: Self) {
        if !(matches!(answer, Self::Failed(_)) && matches!(self, Self::Loaded(_))) {
            *self = answer;
        }
    }

    /// Goes back to waiting for an answer if the last read failed, so that
    /// trying again shows a spinner instead of the old failure.
    fn retry(&mut self) {
        if matches!(self, Self::Failed(_)) {
            *self = Self::Loading;
        }
    }
}

/// What the Project screen reads about one Project.
pub(crate) struct ProjectModel {
    app: Entity<AppState>,
    project: ProjectId,
    outputs: Read<Vec<ProjectOutput>>,
    instructions: Read<InstructionsPreview>,
    memory: Read<ProjectMemory>,
    /// The Memory files whose deletion is on its way, by name.
    deleting_memory: HashSet<String>,
    /// Why the daemon refused the last deletion.
    memory_refusal: Option<String>,
    /// What the Project's Tasks get, inline on the Connectors tab.
    connectors: Entity<ConnectorsModel>,
    /// Whether the Tasks tab lists the archived Tasks too.
    show_archived: bool,
    /// The connection the reads were made on.
    generation: u64,
    reading_outputs: Option<Task<()>>,
    reading_instructions: Option<Task<()>>,
    reading_memory: Option<Task<()>>,
    _following: Subscription,
}

impl ProjectModel {
    /// Reads what the screen shows of `project` now, and again whenever the
    /// daemon comes back.
    pub(crate) fn new(
        app: Entity<AppState>,
        project: ProjectId,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let target = Target::Scope(ConnectorScope::Project { project });
        let connectors = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
        let following = cx.observe(&app, |this: &mut Self, app, cx| {
            if app.read(cx).generation() != this.generation {
                this.refresh(cx);
            }
        });
        let mut this = Self {
            app,
            project,
            outputs: Read::Loading,
            instructions: Read::Loading,
            memory: Read::Loading,
            deleting_memory: HashSet::new(),
            memory_refusal: None,
            connectors,
            show_archived: false,
            generation: 0,
            reading_outputs: None,
            reading_instructions: None,
            reading_memory: None,
            _following: following,
        };
        this.refresh(cx);
        this
    }

    /// The Project the screen shows.
    pub(crate) const fn project(&self) -> ProjectId {
        self.project
    }

    /// The Outputs of the Project's Tasks, newest first.
    pub(crate) const fn outputs(&self) -> &Read<Vec<ProjectOutput>> {
        &self.outputs
    }

    /// The start of the Project's Instructions.
    pub(crate) const fn instructions(&self) -> &Read<InstructionsPreview> {
        &self.instructions
    }

    /// The files in the Project's Memory.
    pub(crate) const fn memory(&self) -> &Read<ProjectMemory> {
        &self.memory
    }

    /// Why the daemon refused the last deletion of a Memory file.
    pub(crate) fn memory_refusal(&self) -> Option<&str> {
        self.memory_refusal.as_deref()
    }

    /// Whether the deletion of the Memory file `name` is on its way.
    pub(crate) fn is_deleting_memory(&self, name: &str) -> bool {
        self.deleting_memory.contains(name)
    }

    /// The Project's Connectors.
    pub(crate) const fn connectors(&self) -> &Entity<ConnectorsModel> {
        &self.connectors
    }

    /// Whether the Tasks tab lists the archived Tasks too.
    pub(crate) const fn shows_archived(&self) -> bool {
        self.show_archived
    }

    /// Lists the archived Tasks too, or stops.
    pub(crate) fn set_show_archived(&mut self, show: bool, cx: &mut Context<'_, Self>) {
        if self.show_archived != show {
            self.show_archived = show;
            cx.notify();
        }
    }

    /// Reads the Outputs, the Instructions and the Memory again. What was
    /// read before stays on screen until the answer comes, and stays if the
    /// read fails; a read that had failed shows as loading again.
    pub(crate) fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        self.generation = self.app.read(cx).generation();
        self.memory_refusal = None;
        if self.app.read(cx).client().is_some() {
            self.outputs.retry();
            self.instructions.retry();
            self.memory.retry();
        }
        self.read_outputs(cx);
        self.read_instructions(cx);
        self.read_memory(cx);
    }

    /// Reads the Outputs again, as the Outputs tab does when it shows.
    pub(crate) fn read_outputs(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.project;
        self.reading_outputs = self.read(
            move |client| async move { client.project_outputs(project).await },
            |this, read| this.outputs.take(read),
            cx,
        );
    }

    fn read_instructions(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.project;
        self.reading_instructions = self.read(
            move |client| async move { client.preview_instructions(project).await },
            |this, read| this.instructions.take(read),
            cx,
        );
    }

    fn read_memory(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.project;
        self.reading_memory = self.read(
            move |client| async move { client.project_memory(project).await },
            |this, read| this.memory.take(read),
            cx,
        );
    }

    /// Deletes the file `name` of the Memory, and the index lines that link
    /// to it, unless that is on its way already. The Memory the daemon
    /// answers with takes the list's place; a refusal shows above it.
    pub(crate) fn delete_memory_file(&mut self, name: &str, cx: &mut Context<'_, Self>) {
        if !self.deleting_memory.insert(name.to_owned()) {
            return;
        }
        self.memory_refusal = None;
        // A read still on its way holds the list as it was before: its
        // answer must not bring the deleted row back.
        self.reading_memory = None;
        let (project, file) = (self.project, name.to_owned());
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.deleting_memory.remove(name);
            self.memory_refusal = Some(NOT_CONNECTED.to_string());
            cx.notify();
            return;
        };
        let answer = self
            .app
            .read(cx)
            .io()
            .run(async move { client.delete_memory_file(project, file).await });
        let name = name.to_owned();
        cx.spawn(async move |this, cx| {
            let Some(answer) = answer.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.deleting_memory.remove(&name);
                match answer {
                    Ok(memory) => this.memory = Read::Loaded(memory),
                    Err(error) => {
                        tracing::warn!(%error, "couldn't delete a Memory file");
                        this.memory_refusal = Some(tr_with(
                            "app-couldnt-delete-memory-file",
                            &[
                                ("name", name.as_str().into()),
                                ("error", error.to_string().into()),
                            ],
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Asks the daemon with `ask` and hands its answer to `keep`. Nothing
    /// is asked while the daemon isn't there; what was read stays.
    fn read<T, F>(
        &self,
        ask: impl FnOnce(Client) -> F,
        keep: fn(&mut Self, Read<T>),
        cx: &mut Context<'_, Self>,
    ) -> Option<Task<()>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let app = self.app.read(cx);
        let client = app.client().cloned()?;
        let answer = app.io().run(ask(client));
        Some(cx.spawn(async move |this, cx| {
            let Some(answer) = answer.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                keep(
                    this,
                    match answer {
                        Ok(value) => Read::Loaded(value),
                        Err(error) => {
                            tracing::warn!(%error, "couldn't read the Project's screen");
                            Read::Failed(error.to_string())
                        }
                    },
                );
                cx.notify();
            });
        }))
    }

    /// Takes in what the daemon would have answered, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded(
        &mut self,
        outputs: Vec<ProjectOutput>,
        instructions: InstructionsPreview,
        memory: ProjectMemory,
        cx: &mut Context<'_, Self>,
    ) {
        self.outputs = Read::Loaded(outputs);
        self.instructions = Read::Loaded(instructions);
        self.memory = Read::Loaded(memory);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::Read;

    #[test]
    fn a_failed_read_leaves_what_an_earlier_one_loaded() {
        let mut read = Read::Loaded(1);

        read.take(Read::Failed("it didn't answer".to_owned()));
        assert_eq!(read, Read::Loaded(1));

        read.take(Read::Loaded(2));
        assert_eq!(read, Read::Loaded(2));
    }

    #[test]
    fn a_read_with_nothing_loaded_yet_can_fail() {
        let mut read: Read<u8> = Read::Loading;

        read.take(Read::Failed("it didn't answer".to_owned()));

        assert_eq!(read, Read::Failed("it didn't answer".to_owned()));
    }

    #[test]
    fn trying_again_turns_a_failure_back_into_loading_and_nothing_else() {
        let mut failed: Read<u8> = Read::Failed("it didn't answer".to_owned());
        let mut loaded = Read::Loaded(1);

        failed.retry();
        loaded.retry();

        assert_eq!(failed, Read::Loading);
        assert_eq!(loaded, Read::Loaded(1));
    }
}
