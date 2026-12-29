//! What the Issue pickup pane offers, read while the section is open from the
//! Environment and Project whose automations it lists, and again when that
//! changes or that Environment comes back: the connected Linear and Kaneo accounts, each one's teams, statuses
//! and projects, and the forge's labels. An account that can't be read only
//! takes its own choices away.

use std::future::Future;

use ensemblr_client::integrations::{IntegrationsInfo, IssueMetadata};
use ensemblr_client::{Client, ClientError, ForgeLabels};
use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::TrackerAccountRef;
use gpui::{Context, Entity, Subscription};

use crate::model::pickup_choices::{Labels, Sources, Table, Tracker};
use crate::state::app::AppState;
use crate::state::automations::Automations;

/// What the pane shows in a snapshot or a view test, which run no daemon.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Default)]
pub(crate) struct Fixture(pub(crate) Sources);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// The trackers' choices of the Project whose automations are listed.
pub(crate) struct PickupChoices {
    app: Entity<AppState>,
    automations: Entity<Automations>,
    /// The Project they were read for.
    project: Option<ProjectId>,
    sources: Sources,
    /// Linear account reads on their way.
    pending_linear: u32,
    /// Kaneo account reads on their way.
    pending_kaneo: u32,
    /// Counted up at each new reading, so an answer of an earlier one is
    /// dropped.
    generation: u64,
    /// The Project's Environment answered when last looked.
    ready: bool,
    _following: [Subscription; 2],
}

/// Whether the Environment holding `project` answers now.
fn answers(app: &AppState, project: Option<ProjectId>) -> bool {
    project.is_some_and(|project| {
        let env = app.project_key(project).env;
        app.ready_clients().iter().any(|(ready, _)| *ready == env)
    })
}

/// Which status tracker an account belongs to.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Linear,
    Kaneo,
}

impl PickupChoices {
    /// The choices for the Project whose list `automations` shows, asked for at
    /// once; in snapshots and view tests, the [`Fixture`] instead.
    pub(crate) fn new(
        app: &Entity<AppState>,
        automations: &Entity<Automations>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let project = automations.read(cx).project();
        let mut choices = Self {
            app: app.clone(),
            automations: automations.clone(),
            project,
            sources: Sources::default(),
            pending_linear: 0,
            pending_kaneo: 0,
            generation: 0,
            ready: answers(app.read(cx), project),
            _following: [
                cx.observe(app, |this, _, cx| this.follow(cx)),
                cx.observe(automations, |this, _, cx| this.follow(cx)),
            ],
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            choices.sources.clone_from(&fixture.0);
            return choices;
        }
        choices.read(cx);
        choices
    }

    /// Reads afresh once another Project's list is shown, or its Environment
    /// answers again.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.automations.read(cx).project();
        let ready = answers(self.app.read(cx), project);
        let moved = std::mem::replace(&mut self.project, project) != project;
        if moved || (ready && !self.ready) {
            self.read(cx);
            cx.notify();
        }
        self.ready = ready;
    }

    /// Reads everything the pane offers for the Project afresh.
    fn read(&mut self, cx: &mut Context<'_, Self>) {
        let project = self.project;
        let state = self.app.read(cx);
        let forge = project
            .and_then(|project| {
                state
                    .store_for(state.project_key(project).env)?
                    .project(project)
            })
            .and_then(|info| info.forge.as_ref())
            .map(|info| info.forge);
        let client = project.and_then(|project| state.client_of_project(project).cloned());
        self.generation += 1;
        self.pending_linear = 0;
        self.pending_kaneo = 0;
        self.sources = Sources {
            reading_accounts: true,
            forge: forge.map(|forge| (forge, Labels::Reading)),
            ..Sources::default()
        };
        let (Some(project), Some(client)) = (project, client) else {
            self.accounts(&Err(ClientError::Disconnected), None, cx);
            if let Some(forge) = forge {
                self.labels(forge, Err(ClientError::Disconnected));
            }
            return;
        };
        let (asked, labelled) = (client.clone(), client.clone());
        self.ask(
            async move { asked.integrations_overview().await },
            move |this, info, cx| this.accounts(&info, Some(&client), cx),
            cx,
        );
        if let Some(forge) = forge {
            self.ask(
                async move { labelled.automation_forge_labels(project).await },
                move |this, labels, _| this.labels(forge, labels),
                cx,
            );
        }
    }

    /// What can be offered.
    pub(crate) const fn sources(&self) -> &Sources {
        &self.sources
    }

    /// Takes the accounts and asks each for its tables.
    fn accounts(
        &mut self,
        info: &Result<IntegrationsInfo, ClientError>,
        client: Option<&Client>,
        cx: &mut Context<'_, Self>,
    ) {
        self.sources.reading_accounts = false;
        let info = match info {
            Ok(info) => info,
            Err(error) => {
                tracing::warn!(%error, "couldn't list the tracker accounts for the pickup pane");
                self.sources.linear.failed = true;
                self.sources.kaneo.failed = true;
                return;
            }
        };
        let linear = info.linear.iter().map(|account| {
            (
                Kind::Linear,
                TrackerAccountRef::Linear(account.id),
                account.organization_name.clone(),
            )
        });
        let kaneo = info.kaneo.iter().map(|account| {
            (
                Kind::Kaneo,
                TrackerAccountRef::Kaneo(account.id),
                account.address.clone(),
            )
        });
        for (kind, account, organization) in linear.chain(kaneo) {
            let tracker = self.tracker(kind);
            tracker.accounts += 1;
            tracker.reading = true;
            *self.pending(kind) += 1;
            let Some(client) = client.cloned() else {
                continue;
            };
            self.ask(
                async move { client.linear_metadata_with_refresh(account, false).await },
                move |this, metadata, _| this.table(kind, organization, metadata),
                cx,
            );
        }
    }

    /// The tracker of `kind`.
    const fn tracker(&mut self, kind: Kind) -> &mut Tracker {
        match kind {
            Kind::Linear => &mut self.sources.linear,
            Kind::Kaneo => &mut self.sources.kaneo,
        }
    }

    /// The count of `kind`'s account reads on their way.
    const fn pending(&mut self, kind: Kind) -> &mut u32 {
        match kind {
            Kind::Linear => &mut self.pending_linear,
            Kind::Kaneo => &mut self.pending_kaneo,
        }
    }

    /// Takes one account's tables, or notes that it couldn't be read.
    fn table(
        &mut self,
        kind: Kind,
        organization: String,
        metadata: Result<IssueMetadata, ClientError>,
    ) {
        let pending = self.pending(kind);
        *pending = pending.saturating_sub(1);
        let reading = *pending > 0;
        let tracker = self.tracker(kind);
        tracker.reading = reading;
        match metadata {
            Ok(metadata) => tracker.tables.push(Table {
                organization,
                metadata,
            }),
            Err(error) => {
                tracing::warn!(%error, "couldn't read a tracker's tables for the pickup pane");
                tracker.failed = true;
            }
        }
    }

    /// Takes the forge's labels.
    fn labels(&mut self, forge: Forge, labels: Result<ForgeLabels, ClientError>) {
        let labels = match labels {
            Ok(ForgeLabels { names, truncated }) => Labels::Read { names, truncated },
            Err(error) => {
                tracing::warn!(%error, "couldn't list the forge's labels");
                Labels::Failed
            }
        };
        self.sources.forge = Some((forge, labels));
    }

    /// Runs `work` on the I/O runtime and hands its answer to `done`.
    fn ask<T, F>(
        &mut self,
        work: F,
        done: impl FnOnce(&mut Self, Result<T, ClientError>, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let Some(io) = self.app.read(cx).io().cloned() else {
            done(self, Err(ClientError::Disconnected), cx);
            return;
        };
        let running = io.run(work);
        let generation = self.generation;
        cx.spawn(async move |this, cx| {
            let answer = running.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.generation != generation {
                    return;
                }
                done(this, answer, cx);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
