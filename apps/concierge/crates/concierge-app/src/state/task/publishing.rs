//! A Task's Published copies, on [`TaskModel`]: whether this Machine can
//! publish at all, the copies the Task has, and the requests that make or
//! remove one (ADR 0095). A failure is kept for the Publish panel, which
//! stays open to show it.

use std::future::Future;

use concierge_client::{ClientError, PublishedCopy};
use gpui::Context;

use super::TaskModel;
use crate::model::publishing::STILL_RUNNING;
use crate::state::app::NOT_CONNECTED;

/// What the Publish panel shows and waits on.
#[derive(Debug, Default)]
pub(super) struct Publishing {
    /// The Task's copies, newest first.
    copies: Vec<PublishedCopy>,
    /// Whether this Machine is signed in to a Sync server, once the daemon
    /// has said: set by a read's answer alone, which tests wait on.
    pub(super) signed_in: Option<bool>,
    /// Whether a publish or an unpublish is on its way.
    busy: bool,
    /// How many publishes and unpublishes have started: a read begun before
    /// the last one answers with copies older than its.
    started: u64,
    /// Why the last request failed, until the next one.
    error: Option<String>,
}

impl TaskModel {
    /// The Task's Published copies, newest first.
    pub(crate) fn published_copies(&self) -> &[PublishedCopy] {
        &self.publishing.copies
    }

    /// Whether publishing is off because this Machine isn't signed in to a
    /// Sync server. Until the daemon has said, it isn't.
    pub(crate) fn publishing_needs_sign_in(&self) -> bool {
        self.publishing.signed_in == Some(false)
    }

    /// Whether a publish or an unpublish is on its way.
    pub(crate) const fn is_publishing(&self) -> bool {
        self.publishing.busy
    }

    /// Why the last publish or unpublish failed, as the daemon said.
    pub(crate) fn publishing_error(&self) -> Option<&str> {
        self.publishing.error.as_deref()
    }

    /// Takes in what the daemon would have said, for the snapshot scenes,
    /// which run without one.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_published_copies(
        &mut self,
        signed_in: bool,
        copies: Vec<PublishedCopy>,
        cx: &mut Context<'_, Self>,
    ) {
        self.publishing = Publishing {
            copies,
            signed_in: Some(signed_in),
            ..Publishing::default()
        };
        cx.notify();
    }

    /// Asks whether this Machine is signed in and, if it is, for the Task's
    /// copies. Done when the Task opens and each time its panel does.
    pub(crate) fn refresh_publishing(&mut self, cx: &mut Context<'_, Self>) {
        let Some(client) = self.app.read(cx).client().cloned() else {
            return;
        };
        let task = self.id;
        // A read begun during a publish or unpublish may miss what it does.
        let (begun, begun_busy) = (self.publishing.started, self.publishing.busy);
        let read = self.app.read(cx).io().run(async move {
            let signed_in = !client.accounts().await?.accounts.is_empty();
            let copies = if signed_in {
                client.published_copies(task).await?
            } else {
                Vec::new()
            };
            Ok::<_, ClientError>((signed_in, copies))
        });
        cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                // A publish's or unpublish's answer, or one on its way, is
                // newer than this read, and its error stays.
                let outdated =
                    begun_busy || this.publishing.busy || this.publishing.started != begun;
                match read {
                    Ok((signed_in, copies)) => {
                        this.publishing.signed_in = Some(signed_in);
                        if !outdated {
                            this.publishing.error = None;
                            this.publishing.copies = copies;
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read the Task's Published copies");
                        if !outdated {
                            this.publishing.error = Some(error.to_string());
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Publishes the Task as a new copy.
    pub(crate) fn publish(&mut self, cx: &mut Context<'_, Self>) {
        let task = self.id;
        self.publish_with(move |client| async move { client.publish(task).await }, cx);
    }

    /// Unpublishes the copy `id`.
    pub(crate) fn unpublish(&mut self, id: String, cx: &mut Context<'_, Self>) {
        let task = self.id;
        self.publish_with(
            move |client| async move { client.unpublish(task, id).await },
            cx,
        );
    }

    /// Runs a request that answers with the Task's copies afterwards.
    fn publish_with<F>(
        &mut self,
        call: impl FnOnce(concierge_client::Client) -> F,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<Vec<PublishedCopy>, ClientError>> + Send + 'static,
    {
        if self.publishing.busy {
            self.publishing.error = Some(STILL_RUNNING.to_string());
            cx.notify();
            return;
        }
        let Some(client) = self.app.read(cx).client().cloned() else {
            self.publishing.error = Some(NOT_CONNECTED.to_string());
            cx.notify();
            return;
        };
        self.publishing.error = None;
        self.publishing.busy = true;
        self.publishing.started += 1;
        let finished = self.app.read(cx).io().run(call(client));
        cx.spawn(async move |this, cx| {
            let finished = finished.await;
            let _gone = this.update(cx, |this, cx| {
                this.publishing.busy = false;
                match finished {
                    Some(Ok(copies)) => {
                        this.publishing.copies = copies;
                        this.publishing.error = None;
                    }
                    Some(Err(error)) => this.publishing.error = Some(error.to_string()),
                    None => {}
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
