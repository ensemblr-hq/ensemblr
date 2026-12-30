//! What Settings › Memory shows (ADR 0318): the list the daemon of the
//! edited Environment holds, followed over its subscription, and the changes
//! the dialogs ask it for.

use std::future::Future;

use ensemblr_client::{Client, ClientError, MemoryEvent, MemoryList};
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{App, Context, Entity, SharedString, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::state::app::AppState;
use crate::state::ask::said;
use crate::state::review::follow::{RETRY_FIRST, retried};
use crate::strings::memory::UNANSWERED;

/// What the pane shows in a snapshot, which asks no daemon: the list, `None`
/// before the daemon answered, and why it couldn't be read.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Default)]
pub(crate) struct Fixture {
    /// The list.
    pub(crate) list: Option<MemoryList>,
    /// The failure.
    pub(crate) failure: Option<SharedString>,
    /// The text the Edit dialog reads.
    pub(crate) text: &'static str,
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// The connection the list is read over.
#[derive(Debug)]
struct Followed {
    client: Client,
    _task: Task<()>,
}

/// Whose memories a page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// You → Memory: the Environment's daemon, this Machine's for `None`.
    Environment(Option<EnvironmentId>),
    /// Repository → Memory: the daemon that holds the Project.
    Project(Option<ProjectId>),
}

/// The shared memory's list, while a Memory page shows.
#[derive(Debug)]
pub(crate) struct MemoryModel {
    app: Entity<AppState>,
    scope: Scope,
    list: Option<MemoryList>,
    /// Why the list couldn't be read, until it is.
    failure: Option<SharedString>,
    followed: Option<Followed>,
    _app_changed: Subscription,
}

impl MemoryModel {
    /// The memories `scope` names over `app`, followed through `cx`; in
    /// snapshots, the [`Fixture`] instead.
    pub(crate) fn new(app: Entity<AppState>, scope: Scope, cx: &mut Context<'_, Self>) -> Self {
        let mut memory = Self {
            scope,
            list: None,
            failure: None,
            followed: None,
            _app_changed: cx.observe(&app, |memory, _, cx| memory.follow(cx)),
            app,
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            memory.list.clone_from(&fixture.list);
            memory.failure.clone_from(&fixture.failure);
            return memory;
        }
        memory.follow(cx);
        memory
    }

    /// The list as last read.
    pub(crate) const fn list(&self) -> Option<&MemoryList> {
        self.list.as_ref()
    }

    /// Why the list couldn't be read, if it couldn't.
    pub(crate) const fn failure(&self) -> Option<&SharedString> {
        self.failure.as_ref()
    }

    /// Whose memories these are.
    pub(crate) const fn scope(&self) -> Scope {
        self.scope
    }

    /// The Environment whose daemon it asks; `None` is this Machine's.
    fn env(&self, cx: &App) -> Option<EnvironmentId> {
        match self.scope {
            Scope::Environment(env) => env,
            Scope::Project(project) => {
                let app = self.app.read(cx);
                app.project_stores()
                    .into_iter()
                    .find(|(_, store)| project.is_some_and(|id| store.project(id).is_some()))
                    .map(|(env, _)| env)
            }
        }
    }

    /// The Projects of this daemon, as (id, name, `origin`), read through `cx`.
    pub(crate) fn projects(&self, cx: &App) -> Vec<(ProjectId, String, Option<String>)> {
        self.app
            .read(cx)
            .store_of(self.env(cx))
            .into_iter()
            .flat_map(crate::model::workspaces::Store::projects)
            .map(|project| (project.id, project.name.to_string(), project.origin.clone()))
            .collect()
    }

    /// The client of that daemon, while it is connected.
    fn client<'a>(&self, cx: &'a App) -> Option<&'a Client> {
        let app = self.app.read(cx);
        match self.env(cx) {
            Some(env) => app.client_for(env),
            None => app.client(),
        }
    }

    /// Asks the daemon of `memory` what `call` asks, through `cx`, and answers
    /// with what it said, or why it refused in the words a dialog shows.
    pub(crate) fn ask<T, F>(
        memory: &Entity<Self>,
        cx: &mut App,
        call: impl FnOnce(Client) -> F + Send + 'static,
    ) -> Task<Result<T, SharedString>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let held = memory.read(cx);
        let connected = held
            .client(cx)
            .cloned()
            .zip(held.app.read(cx).io().cloned());
        let Some((client, io)) = connected else {
            return Task::ready(Err(UNANSWERED.get().into()));
        };
        let made = io.run(async move { call(client).await });
        cx.spawn(async move |_| {
            made.await
                .unwrap_or(Err(ClientError::Disconnected))
                .map_err(|error| said(&error))
        })
    }

    /// Follows the list over the Environment's connection through `cx`, unless
    /// it already does. A connection made again has another client. A
    /// [`Fixture`] follows nothing.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if cx.has_global::<Fixture>() {
            return;
        }
        let found = self
            .client(cx)
            .cloned()
            .zip(self.app.read(cx).io().cloned());
        let Some((client, io)) = found else {
            self.followed = None;
            if self.failure.is_none() {
                self.failure = Some(UNANSWERED.get().into());
                cx.notify();
            }
            return;
        };
        if self
            .followed
            .as_ref()
            .is_some_and(|held| held.client.same(&client))
        {
            return;
        }
        let asking = client.clone();
        let mut answers = io.forward(move |answers| pump(asking, answers));
        let task = cx.spawn(async move |memory, cx| {
            while let Some(answer) = answers.recv().await {
                if memory
                    .update(cx, |memory, cx| memory.take(answer, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        self.followed = Some(Followed {
            client,
            _task: task,
        });
        self.failure = None;
        cx.notify();
    }

    /// Shows `answer` through `cx`. After a failure what was read before stays.
    fn take(&mut self, answer: Answer, cx: &mut Context<'_, Self>) {
        match answer {
            Ok(list) => {
                self.list = Some(list);
                self.failure = None;
            }
            Err(failure) => self.failure = Some(failure),
        }
        cx.notify();
    }
}

/// The list, or why it couldn't be read.
type Answer = Result<MemoryList, SharedString>;

/// Hands `answers` the list of `client`'s daemon, now and after each change,
/// until nobody listens or the subscription ends, which it says.
async fn pump(client: Client, answers: UnboundedSender<Answer>) {
    let failed = |error: &ClientError| {
        let _gone = answers.send(Err(said(error)));
    };
    let open = || client.subscribe_memory();
    let mut feed = match retried(open, RETRY_FIRST, |error, _| failed(error)).await {
        Ok(feed) => feed,
        Err(error) => return failed(&error),
    };
    if answers.send(Ok(feed.list().clone())).is_err() {
        return;
    }
    loop {
        let answer = match feed.next().await {
            Ok(MemoryEvent::Changed(list)) => Ok(list),
            Ok(MemoryEvent::Disconnected) => Err(UNANSWERED.get().into()),
            Err(error) => return failed(&error),
        };
        if answers.send(answer).is_err() {
            return;
        }
    }
}
