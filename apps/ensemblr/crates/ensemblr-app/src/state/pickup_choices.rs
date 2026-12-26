//! What the Issue pickup pane offers, read once while the section is open
//! from the Project's own Environment: the connected Linear and Kaneo
//! accounts, each one's teams, statuses and projects, and the forge's labels.
//! An account that can't be read only takes its own choices away.

use std::future::Future;

use ensemblr_client::integrations::{IntegrationsInfo, IssueMetadata};
use ensemblr_client::{Client, ClientError, ForgeLabels};
use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::TrackerAccountRef;
use gpui::{Context, Entity};

use crate::model::pickup_choices::{Labels, Sources, Table, Tracker};
use crate::state::app::AppState;

/// What the pane shows in a snapshot or a view test, which run no daemon.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Default)]
pub(crate) struct Fixture(pub(crate) Sources);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// The trackers' choices of one Project.
#[derive(Debug)]
pub(crate) struct PickupChoices {
    sources: Sources,
    /// Account reads on their way, Linear's then Kaneo's.
    pending: [u32; 2],
}

/// Which status tracker an account belongs to.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Linear,
    Kaneo,
}

impl PickupChoices {
    /// The choices for `project`, asked for at once; in snapshots and view
    /// tests, the [`Fixture`] instead.
    pub(crate) fn new(
        app: &Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            return Self {
                sources: fixture.0.clone(),
                pending: [0, 0],
            };
        }
        let state = app.read(cx);
        let forge = project
            .and_then(|project| state.store().project(project))
            .and_then(|info| info.forge.as_ref())
            .map(|info| info.forge);
        let mut choices = Self {
            sources: Sources {
                reading_accounts: true,
                forge: forge.map(|forge| (forge, Labels::Reading)),
                ..Sources::default()
            },
            pending: [0, 0],
        };
        let client = project.and_then(|project| state.client_of_project(project).cloned());
        let (Some(project), Some(client)) = (project, client) else {
            choices.accounts(&Err(ClientError::Disconnected), app, None, cx);
            return choices;
        };
        let (asked, labelled) = (client.clone(), client.clone());
        let held = app.clone();
        choices.ask(
            app,
            async move { asked.integrations_info().await },
            move |this, info, cx| this.accounts(&info, &held, Some(&client), cx),
            cx,
        );
        if let Some(forge) = forge {
            choices.ask(
                app,
                async move { labelled.automation_forge_labels(project).await },
                move |this, labels, _| this.labels(forge, labels),
                cx,
            );
        }
        choices
    }

    /// What can be offered.
    pub(crate) const fn sources(&self) -> &Sources {
        &self.sources
    }

    /// Takes the accounts and asks each for its tables.
    fn accounts(
        &mut self,
        info: &Result<IntegrationsInfo, ClientError>,
        app: &Entity<AppState>,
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
            self.pending[kind as usize] += 1;
            let Some(client) = client.cloned() else {
                continue;
            };
            self.ask(
                app,
                async move { client.linear_metadata(account).await },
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

    /// Takes one account's tables, or notes that it couldn't be read.
    fn table(
        &mut self,
        kind: Kind,
        organization: String,
        metadata: Result<IssueMetadata, ClientError>,
    ) {
        self.pending[kind as usize] = self.pending[kind as usize].saturating_sub(1);
        let reading = self.pending[kind as usize] > 0;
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
        app: &Entity<AppState>,
        work: F,
        done: impl FnOnce(&mut Self, Result<T, ClientError>, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let Some(io) = app.read(cx).io().cloned() else {
            done(self, Err(ClientError::Disconnected), cx);
            return;
        };
        let running = io.run(work);
        cx.spawn(async move |this, cx| {
            let answer = running.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                done(this, answer, cx);
                cx.notify();
            });
        })
        .detach();
    }
}
