//! What Repository › Issues shows (ADR 0276): the finished answer of the daemon
//! that holds the Project, asked for again after each thing that may change it.
//!
//! One task per connection asks and listens in turn: the next question isn't
//! sent before the last is answered, so no answer arrives out of order, and
//! replacing the connection drops the task with whatever was still on its way,
//! the answer to a change included.

use ensemblr_client::integrations::{IntegrationsEvent, IntegrationsFeed, IssueLinksInfo};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{LinkChange, LinkTracker};
use gpui::{Context, Entity, SharedString, Subscription, Task};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::state::app::AppState;
use crate::state::ask::said;
use crate::state::review::follow::{RETRY_FIRST, retried};

/// What the pane shows in a snapshot, which asks no daemon; `None` before it
/// has answered.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone)]
pub(crate) struct Fixture(pub(crate) Option<IssueLinksInfo>);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// The connection the links are read over.
#[derive(Debug)]
struct Followed {
    client: Client,
    /// Asks for the links again.
    nudge: UnboundedSender<()>,
    /// The change on its way over it. Dropped with the connection, it says
    /// nothing any more: what became of it shows in the links the next
    /// connection reads.
    change: Option<Task<()>>,
    _task: Task<()>,
}

/// A Project's Issue links, while Repository › Issues shows.
#[derive(Debug)]
pub(crate) struct IssueLinks {
    app: Entity<AppState>,
    project: Option<ProjectId>,
    /// The last answer; `None` before the first.
    info: Option<IssueLinksInfo>,
    /// Why the links couldn't be read, until they are.
    failure: Option<SharedString>,
    /// Why the last change was refused, until the next one.
    refused: Option<SharedString>,
    followed: Option<Followed>,
    _app_changed: Subscription,
}

impl IssueLinks {
    /// The links of `project` over `app`, asked for through `cx`; in snapshots,
    /// the [`Fixture`] instead.
    pub(crate) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut links = Self {
            project,
            info: None,
            failure: None,
            refused: None,
            followed: None,
            _app_changed: cx.observe(&app, |links, _, cx| links.follow(cx)),
            app,
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            links.info.clone_from(&fixture.0);
            return links;
        }
        links.follow(cx);
        links
    }

    /// The links as last read.
    pub(crate) const fn info(&self) -> Option<&IssueLinksInfo> {
        self.info.as_ref()
    }

    /// Why the links couldn't be read, if they couldn't.
    pub(crate) const fn failure(&self) -> Option<&SharedString> {
        self.failure.as_ref()
    }

    /// Why the last change was refused, if it was.
    pub(crate) const fn refused(&self) -> Option<&SharedString> {
        self.refused.as_ref()
    }

    /// Whether a change is on its way.
    pub(crate) fn pending(&self) -> bool {
        let followed = self.followed.as_ref();
        followed.is_some_and(|followed| followed.change.is_some())
    }

    /// The app, which holds the Project's Environment.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The Project; `None` before one is picked.
    pub(crate) const fn project(&self) -> Option<ProjectId> {
        self.project
    }

    /// Asks for the links again through `cx`, as the dialog opens and once a
    /// change is made: a team may have been added in the tracker, and what
    /// couldn't be read may be by now. A task that ended starts anew.
    pub(crate) fn nudge(&mut self, cx: &mut Context<'_, Self>) {
        let followed = self.followed.as_ref();
        if followed.is_some_and(|followed| followed.nudge.send(()).is_err()) {
            self.followed = None;
            self.follow(cx);
        }
    }

    /// Follows the links through `cx` over the connection to the Environment
    /// that holds the Project, unless it already does. A connection made again
    /// has another client. A [`Fixture`] follows nothing.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if cx.has_global::<Fixture>() {
            return;
        }
        let Some(project) = self.project else {
            return;
        };
        let found = {
            let app = self.app.read(cx);
            app.client_of_project(project)
                .cloned()
                .zip(app.io().cloned())
        };
        let Some((client, io)) = found else {
            self.followed = None;
            if self.info.is_none() && self.failure.is_none() {
                self.failure = Some(crate::strings::repo_settings::NOT_CONNECTED.into());
                cx.notify();
            }
            return;
        };
        let held = self.followed.as_ref();
        if held.is_some_and(|held| held.client.same(&client)) {
            return;
        }
        let (nudge, nudged) = unbounded_channel();
        let asking = client.clone();
        let mut answers = io.forward(move |answers| pump(asking, project, nudged, answers));
        let task = cx.spawn(async move |links, cx| {
            while let Some(answer) = answers.recv().await {
                if links
                    .update(cx, |links, cx| links.take(answer, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        self.followed = Some(Followed {
            client,
            nudge,
            change: None,
            _task: task,
        });
        self.failure = None;
        cx.notify();
    }

    /// Shows `answer` through `cx`. After a failure what was read before stays.
    fn take(&mut self, answer: Answer, cx: &mut Context<'_, Self>) {
        match answer {
            Ok(info) => {
                self.info = Some(info);
                self.failure = None;
            }
            Err(failure) => self.failure = Some(failure),
        }
        cx.notify();
    }

    /// Has the daemon make `change` to the links of `tracker` through `cx`, then
    /// asks for them again. One change is on its way at a time, and only the
    /// connection it went over says how it ended.
    pub(crate) fn change(
        &mut self,
        tracker: LinkTracker,
        change: LinkChange,
        cx: &mut Context<'_, Self>,
    ) {
        if self.pending() {
            return;
        }
        self.refused = None;
        cx.notify();
        let io = self.app.read(cx).io().cloned();
        let (Some(project), Some(followed), Some(io)) = (self.project, &mut self.followed, io)
        else {
            self.refused = Some(crate::strings::repo_settings::NOT_CONNECTED.into());
            return;
        };
        let client = followed.client.clone();
        let made = io.run(async move { client.change_issue_links(project, tracker, change).await });
        followed.change = Some(cx.spawn(async move |links, cx| {
            let made = made.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = links.update(cx, |links, cx| {
                if let Some(followed) = &mut links.followed {
                    followed.change = None;
                }
                links.refused = made.err().map(|error| said(&error));
                links.nudge(cx);
                cx.notify();
            });
        }));
    }
}

/// The links, or why they couldn't be read.
type Answer = Result<IssueLinksInfo, SharedString>;

/// Hands `answers` the links of `project` over `client`: now, and again after
/// each thing the daemon says may have changed them and each of `nudged`, until
/// nobody listens or the feed ends, which it says. A feed that doesn't open
/// because the daemon can't be reached is tried again, as an open one
/// reconnects by itself.
async fn pump(
    client: Client,
    project: ProjectId,
    mut nudged: UnboundedReceiver<()>,
    answers: UnboundedSender<Answer>,
) {
    let failed = |error: &ClientError| {
        let _gone = answers.send(Err(said(error)));
    };
    let open = || client.subscribe_integrations();
    let mut feed = match retried(open, RETRY_FIRST, |error, _| failed(error)).await {
        Ok(feed) => feed,
        Err(error) => return failed(&error),
    };
    loop {
        let links = client.issue_links(project).await;
        if answers.send(links.map_err(|error| said(&error))).is_err() {
            return;
        }
        if let Err(error) = changed(&mut feed, &mut nudged).await {
            return failed(&error);
        }
    }
}

/// Waits until `feed` says something that may change the links, or for one of
/// `nudged`, and takes what else has queued up by then, so that a burst is one
/// question.
///
/// # Errors
///
/// Why the feed ended.
async fn changed(
    feed: &mut IntegrationsFeed,
    nudged: &mut UnboundedReceiver<()>,
) -> Result<(), ClientError> {
    let mut heard = false;
    loop {
        tokio::select! {
            biased;
            event = feed.next() => {
                heard |= matches!(
                    event?,
                    IntegrationsEvent::Changed(_)
                        | IntegrationsEvent::LinearChanged(_)
                        | IntegrationsEvent::Resubscribed(_)
                );
            }
            Some(()) = nudged.recv() => heard = true,
            () = std::future::ready(()), if heard => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
