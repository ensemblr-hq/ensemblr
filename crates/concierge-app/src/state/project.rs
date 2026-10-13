//! [`ProjectModel`]: what the Project screen reads from the daemon on top
//! of what the app already knows about the Project: the Outputs of its
//! Tasks, the start of its Instructions and the files in its Memory, and
//! its Connectors. Each is read when the screen opens, when the daemon
//! comes back, and on [`ProjectModel::refresh`], which the Main window
//! calls when it comes back to the front: the user may have edited the
//! Instructions in their editor meanwhile.

use std::future::Future;

use concierge_client::{
    Client, ClientError, ConnectorScope, InstructionsPreview, ProjectMemory, ProjectOutput,
};
use concierge_core::ProjectId;
use gpui::{AppContext as _, Context, Entity, Subscription, Task};

use crate::state::app::AppState;
use crate::state::connectors::{ConnectorsModel, Target};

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

/// What the Project screen reads about one Project.
pub(crate) struct ProjectModel {
    app: Entity<AppState>,
    project: ProjectId,
    outputs: Read<Vec<ProjectOutput>>,
    instructions: Read<InstructionsPreview>,
    memory: Read<ProjectMemory>,
    /// What the Project's Tasks get, inline on the Instructions tab.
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
    /// read before stays on screen until the answer comes.
    pub(crate) fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        self.generation = self.app.read(cx).generation();
        self.read_outputs(cx);
        self.read_instructions(cx);
        self.read_memory(cx);
    }

    /// Reads the Outputs again, as the Outputs tab does when it shows.
    pub(crate) fn read_outputs(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.project;
        self.reading_outputs = self.read(
            move |client| async move { client.project_outputs(project).await },
            |this, read| this.outputs = read,
            cx,
        );
    }

    fn read_instructions(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.project;
        self.reading_instructions = self.read(
            move |client| async move { client.preview_instructions(project).await },
            |this, read| this.instructions = read,
            cx,
        );
    }

    fn read_memory(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.project;
        self.reading_memory = self.read(
            move |client| async move { client.project_memory(project).await },
            |this, read| this.memory = read,
            cx,
        );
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
    #[cfg(test)]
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
