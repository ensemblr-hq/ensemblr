//! The setup checks in the app (phase 15, Builder B): [`Setup`] subscribes
//! once the app is connected, and asks for a recheck on the wizard's step
//! entry, on Check again, and when the window comes back while the wizard
//! or Diagnostics shows (the user ran a fix in a terminal). Never on a
//! timer (ADR 0108).
//!
//! The wizard and Diagnostics (Builder C) read [`Setup::report`] and call
//! [`Setup::recheck`]; they know when they show, so they recheck on step
//! entry and on the window's activation.

use ensemblr_client::settings::Followed;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::setup::{CheckId, SetupReport};
use gpui::{Context, Entity, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::Connection;
use crate::runtime::Io;
use crate::state::app::AppState;

/// The setup report as the daemon last said.
pub(crate) struct Setup {
    app: Entity<AppState>,
    io: Option<Io>,
    report: Option<SetupReport>,
    /// The subscription's pump, while it follows.
    pump: Option<Task<()>>,
    _connection: Option<Subscription>,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("report", &self.report)
            .field("following", &self.pump.is_some())
            .finish_non_exhaustive()
    }
}

impl Setup {
    /// Follows the checks through `app`'s client on `io`; with no `io`, it
    /// follows nothing and shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let connection = io
            .is_some()
            .then(|| cx.observe(&app, |this, _, cx| this.follow(cx)));
        let mut setup = Self {
            app,
            io,
            report: None,
            pump: None,
            _connection: connection,
        };
        setup.follow(cx);
        setup
    }

    /// The checks, once the daemon said.
    pub(crate) const fn report(&self) -> Option<&SetupReport> {
        self.report.as_ref()
    }

    /// Takes `report` as the daemon's latest: the one way it changes, so
    /// snapshots and tests feed it as the daemon does.
    pub(crate) fn receive(&mut self, report: SetupReport, cx: &mut Context<'_, Self>) {
        if self.report.as_ref() != Some(&report) {
            self.report = Some(report);
            cx.notify();
        }
    }

    /// Runs the checks again, all or `only` these; the results come on the
    /// subscription.
    pub(crate) fn recheck(&self, only: Option<Vec<CheckId>>, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), &self.io) else {
            return;
        };
        let asked = io.run(async move { client.recheck_setup(only).await });
        cx.background_executor()
            .spawn(async move {
                if let Some(Err(error)) = asked.await {
                    tracing::warn!(%error, "couldn't ask for the setup checks again");
                }
            })
            .detach();
    }

    /// Writes `changes` through the daemon's one writer, then runs `check`
    /// again: a program chosen for a Harness.
    pub(crate) fn patch_then_recheck(
        &self,
        changes: Vec<ConfigChange>,
        check: CheckId,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), &self.io) else {
            return;
        };
        let asked = io.run(async move {
            client.patch_config(changes).await?;
            client.recheck_setup(Some(vec![check])).await
        });
        cx.background_executor()
            .spawn(async move {
                if let Some(Err(error)) = asked.await {
                    tracing::warn!(%error, "couldn't keep the program chosen for a Harness");
                }
            })
            .detach();
    }

    /// Starts following once connected, unless it does already.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        if self.pump.is_some() {
            return;
        }
        let app = self.app.read(cx);
        let (Some(client), Some(io), Connection::Ready) =
            (app.client().cloned(), &self.io, app.connection())
        else {
            return;
        };
        let mut feed = io.forward(move |sender| pump(client, sender));
        self.pump = Some(cx.spawn(async move |this, cx| {
            while let Some(report) = feed.recv().await {
                if this
                    .update(cx, |this, cx| this.receive(report, cx))
                    .is_err()
                {
                    return;
                }
            }
            // It ended: the next connection starts it again.
            let _gone = this.update(cx, |this, _| this.pump = None);
        }));
    }
}

/// Follows the checks on `client`, handing each report to `sender`, until
/// nobody listens or the daemon speaks another version.
async fn pump(client: ensemblr_client::Client, sender: UnboundedSender<SetupReport>) {
    let Ok(mut subscription) = client.subscribe_setup().await else {
        return;
    };
    if sender.send(subscription.current().clone()).is_err() {
        return;
    }
    loop {
        match subscription.next().await {
            Ok(Followed::Changed(report) | Followed::Resubscribed(report)) => {
                if sender.send(report).is_err() {
                    return;
                }
            }
            Ok(Followed::Disconnected) => {}
            Err(error) => {
                tracing::warn!(%error, "the setup checks' subscription ended");
                return;
            }
        }
    }
}
