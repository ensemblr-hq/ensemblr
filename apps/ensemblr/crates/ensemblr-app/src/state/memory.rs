//! What Settings › Memory shows (ADR 0318): the list of the one daemon a page
//! asks, followed over its subscription, and the changes its dialogs ask for.

use std::future::Future;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::{Client, ClientError, MemoryEvent, MemoryList};
use ensemblr_core::memory::MemoryPlace;
use ensemblr_core::{EnvironmentId, ProjectId};
use gpui::{App, Context, Entity, SharedString, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::memory::place_of;
use crate::state::app::AppState;
use crate::state::ask::said;
use crate::state::environments::Slot;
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
    /// You → Memory.
    You,
    /// Repository → Memory of the picked Project.
    Project(Option<ProjectId>),
}

/// The daemon a page asks, which a dialog it opened keeps.
#[derive(Debug, Clone)]
pub(crate) struct Daemon {
    app: Entity<AppState>,
    /// The Environment whose daemon it is; `None` is this Machine's.
    env: Option<EnvironmentId>,
}

impl Daemon {
    /// Its client, while it is connected, read through `cx`.
    fn client<'a>(&self, cx: &'a App) -> Option<&'a Client> {
        let app = self.app.read(cx);
        match self.env {
            Some(env) => app.client_for(env),
            None => app.client(),
        }
    }

    /// The Projects whose repositories it can keep memories for, as (id, name,
    /// `origin`, folder), read through `cx`. This Machine's daemon serves its
    /// own and every repository of the Fleet's members.
    pub(crate) fn projects(&self, cx: &App) -> Vec<(ProjectId, String, Option<String>, PathBuf)> {
        let app = self.app.read(cx);
        let held: Vec<_> = match self.env {
            Some(env) => app.store_for(env).into_iter().map(|s| (s, true)).collect(),
            None => app
                .environments
                .all()
                .filter(|(_, conn)| conn.duplicate_of.is_none())
                .filter(|(slot, conn)| *slot == Slot::Own || app.member_key(*slot, conn).is_some())
                .map(|(slot, conn)| (&conn.store, slot == Slot::Own))
                .collect(),
        };
        held.into_iter()
            .flat_map(|(store, all)| {
                store
                    .projects()
                    .filter(move |project| all || project.origin.is_some())
            })
            .map(|project| {
                let name = project.name.to_string();
                (
                    project.id,
                    name,
                    project.origin.clone(),
                    project.path.clone(),
                )
            })
            .collect()
    }

    /// Asks it what `call` asks, through `cx`, and answers with what it said,
    /// or why it refused in the words a dialog shows. The request goes on
    /// when the answer is no longer awaited.
    pub(crate) fn ask<T, F>(
        &self,
        cx: &mut App,
        call: impl FnOnce(Client) -> F + Send + 'static,
    ) -> Task<Result<T, SharedString>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let connected = self
            .client(cx)
            .cloned()
            .zip(self.app.read(cx).io().cloned());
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
}

/// The shared memory's list, while a Memory page shows.
#[derive(Debug)]
pub(crate) struct MemoryModel {
    app: Entity<AppState>,
    scope: Scope,
    list: Option<Rc<MemoryList>>,
    /// Why the list couldn't be read, until it is.
    failure: Option<SharedString>,
    /// The daemon `list` is of.
    env: Option<EnvironmentId>,
    /// The place the page lists, which a Project's new `origin` changes.
    place: Option<MemoryPlace>,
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
            env: None,
            place: None,
            followed: None,
            _app_changed: cx.observe(&app, |memory, _, cx| memory.follow(cx)),
            app,
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            memory.list = fixture.list.clone().map(Rc::new);
            memory.failure.clone_from(&fixture.failure);
            return memory;
        }
        memory.follow(cx);
        memory
    }

    /// The list as last read.
    pub(crate) const fn list(&self) -> Option<&Rc<MemoryList>> {
        self.list.as_ref()
    }

    /// Why the list couldn't be read, if it couldn't.
    pub(crate) const fn failure(&self) -> Option<&SharedString> {
        self.failure.as_ref()
    }

    /// The app it is read over, for a test.
    #[cfg(test)]
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// Whose memories these are.
    pub(crate) const fn scope(&self) -> Scope {
        self.scope
    }

    /// The daemon asked and the place listed, read through `cx`. A repository
    /// with an `origin` on this Machine or a Fleet member is in this Machine's
    /// copy; any other is only where it is held.
    ///
    /// Returns `None` while no repository is picked, and for a Project no
    /// Environment lists.
    pub(crate) fn home(&self, cx: &App) -> Option<(Daemon, MemoryPlace)> {
        let daemon = |env| Daemon {
            app: self.app.clone(),
            env,
        };
        let id = match self.scope {
            Scope::You => return Some((daemon(None), MemoryPlace::All)),
            Scope::Project(project) => project?,
        };
        let app = self.app.read(cx);
        let origin = app.retained_project(id)?.origin.as_deref();
        let env = app.project_key(id).env;
        let own = env == app.environments.own_key();
        let member = app
            .environments
            .slot_of(env)
            .and_then(|slot| Some((slot, app.environments.slot(slot)?)))
            .is_some_and(|(slot, conn)| app.member_key(slot, conn).is_some());
        let env = (!own && (origin.is_none() || !member)).then_some(env);
        Some((daemon(env), place_of(id, origin)))
    }

    /// Whether the daemon answers, so a memory can be added.
    pub(crate) const fn answers(&self) -> bool {
        self.list.is_some() && self.failure.is_none()
    }

    /// Follows the list of the page's daemon through `cx`, unless it already
    /// does. A connection made again has another client, and another daemon's
    /// list is never shown for it. A [`Fixture`] follows nothing.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if cx.has_global::<Fixture>() {
            return;
        }
        if self.scope == Scope::Project(None) {
            return;
        }
        let (home, place) = self.home(cx).unzip();
        if place != self.place {
            self.place = place;
            cx.notify();
        }
        let env = home.as_ref().and_then(|daemon| daemon.env);
        if env != self.env {
            self.env = env;
            self.list = None;
            self.failure = None;
            self.followed = None;
            cx.notify();
        }
        let found = home
            .and_then(|daemon| daemon.client(cx).cloned())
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
                self.list = Some(Rc::new(list));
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
