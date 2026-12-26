//! What a Project's repository can be linked to (ADR 0276): the Linear and
//! Kaneo accounts of the Environment that holds it, as that Environment's
//! integrations feed says they are, and each one's teams and projects, asked
//! for apart so a slow account holds up nobody. The links themselves are in
//! [`RepoSettings`](super::repo_settings::RepoSettings).

use std::collections::HashMap;

use ensemblr_client::integrations::{IntegrationsEvent, IntegrationsInfo};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{LinkTracker, TrackerAccountRef};
use gpui::{Context, Entity, SharedString, Subscription, Task};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::settings::issue_links::{AccountList, Listed, Offers};
use crate::state::app::AppState;
use crate::state::ask::{ask_with, said};

/// What the pane shows in a snapshot or a view test, which ask no daemon.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone)]
pub(crate) struct Fixture {
    /// The accounts and their lists; `None` while they load.
    pub(crate) accounts: Option<Vec<AccountList>>,
    /// Whether the Environment is in a Fleet.
    pub(crate) fleet: bool,
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for Fixture {}

/// The accounts and their lists, while Repository › Issues shows.
#[derive(Debug)]
pub(crate) struct IssueLists {
    app: Entity<AppState>,
    project: Option<ProjectId>,
    /// `None` until the feed has named the accounts.
    accounts: Option<Vec<AccountList>>,
    /// Whether the Environment is in a Fleet, which a pick is shared with.
    fleet: bool,
    /// Why the accounts couldn't be read.
    failure: Option<SharedString>,
    /// The client of the Environment that holds the Project, and the task that
    /// follows its feed.
    feed: Option<(Client, Task<()>)>,
    /// How many times the feed has said something.
    heard: u64,
    /// The number of the last request for each account's list: the answer to an
    /// earlier one, or to one from before the account needed another sign-in,
    /// is dropped.
    asks: HashMap<TrackerAccountRef, u64>,
    /// How many requests for a list there have been.
    asked: u64,
    _followed: Subscription,
}

impl IssueLists {
    /// The lists for `project` over `app`, asked for through `cx`; in snapshots
    /// and view tests, the [`Fixture`] instead.
    pub(crate) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut lists = Self {
            project,
            accounts: None,
            fleet: false,
            failure: None,
            feed: None,
            heard: 0,
            asks: HashMap::new(),
            asked: 0,
            _followed: cx.observe(&app, |lists, _, cx| lists.follow(cx)),
            app,
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            lists.accounts.clone_from(&fixture.accounts);
            lists.fleet = fixture.fleet;
            return lists;
        }
        lists.follow(cx);
        lists
    }

    /// What `tracker`'s accounts offer.
    pub(crate) fn offers(&self, tracker: LinkTracker) -> Offers<'_> {
        Offers::new(self.accounts.as_deref(), tracker)
    }

    /// Whether the Environment is in a Fleet.
    pub(crate) const fn fleet(&self) -> bool {
        self.fleet
    }

    /// Why the accounts couldn't be read, if they couldn't.
    pub(crate) const fn failure(&self) -> Option<&SharedString> {
        self.failure.as_ref()
    }

    /// How many times the feed has said that something changed, the links
    /// included.
    pub(crate) const fn heard(&self) -> u64 {
        self.heard
    }

    /// Follows, through `cx`, the integrations feed of the Environment that
    /// holds the Project, unless it already does. A connection made again has
    /// another client, and its feed starts from how things stand by then. A
    /// [`Fixture`] follows nothing.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if cx.has_global::<Fixture>() {
            return;
        }
        let found = {
            let app = self.app.read(cx);
            self.project
                .and_then(|project| app.client_of_project(project).cloned())
                .zip(app.io().cloned())
        };
        let Some((client, io)) = found else {
            self.feed = None;
            if self.accounts.is_none() && self.failure.is_none() {
                self.failure = Some(crate::strings::repo_settings::NOT_CONNECTED.into());
                cx.notify();
            }
            return;
        };
        if self
            .feed
            .as_ref()
            .is_some_and(|(held, _)| held.same(&client))
        {
            return;
        }
        let followed = client.clone();
        let mut feed = io.forward(move |sender| pump(followed, sender));
        let task = cx.spawn(async move |lists, cx| {
            while let Some(said) = feed.recv().await {
                if lists.update(cx, |lists, cx| lists.hear(said, cx)).is_err() {
                    return;
                }
            }
        });
        self.feed = Some((client, task));
        self.failure = None;
        cx.notify();
    }

    /// Takes in what the feed `said`: how things stand, asking through `cx` for
    /// the lists that may have changed, or why it ended.
    fn hear(&mut self, said: Result<IntegrationsInfo, ClientError>, cx: &mut Context<'_, Self>) {
        match said {
            Ok(info) => {
                self.failure = None;
                self.heard += 1;
                self.take(&info, cx);
            }
            Err(error) => self.failure = Some(self::said(&error)),
        }
        cx.notify();
    }

    /// Asks again, through `cx`, as the dialog opens: for the accounts when they
    /// couldn't be read, else for every list, since one may have been changed in
    /// the tracker. What an account listed stays until it answers. A
    /// [`Fixture`]'s stay as they are.
    pub(crate) fn retry(&mut self, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if cx.has_global::<Fixture>() {
            return;
        }
        if self.failure.is_some() {
            self.feed = None;
            self.follow(cx);
            return;
        }
        let again: Vec<TrackerAccountRef> = self
            .accounts
            .iter()
            .flatten()
            .filter(|account| matches!(account.listed, Listed::Failed(_) | Listed::Ready { .. }))
            .map(|account| account.account)
            .collect();
        for account in again {
            self.list(account, cx);
        }
    }

    /// Keeps the accounts of `info`, each with the list it already has unless it
    /// was reconnected or has to be, and asks through `cx` for those it doesn't
    /// have and for those that may have changed.
    ///
    /// # Remarks
    ///
    /// One that failed isn't asked again, nor one that listed nothing: asking
    /// may be what the feed speaks of, and it would go on for ever.
    fn take(&mut self, info: &IntegrationsInfo, cx: &mut Context<'_, Self>) {
        self.fleet = info.fleet.is_some();
        let before = self.accounts.take().unwrap_or_default();
        let mut asked = Vec::new();
        let accounts: Vec<AccountList> = info
            .linear
            .iter()
            .map(AccountList::linear)
            .chain(info.kaneo.iter().map(AccountList::kaneo))
            .map(|now| {
                let held = before.iter().find(|held| held.account == now.account);
                let kept = held.filter(|held| {
                    now.listed == Listed::Loading && held.listed != Listed::Reconnect
                });
                let ask = match kept.map(|held| &held.listed) {
                    None => now.listed == Listed::Loading,
                    Some(Listed::Ready { choices, .. }) => !choices.is_empty(),
                    Some(_) => false,
                };
                if ask {
                    asked.push(now.account);
                }
                AccountList {
                    listed: kept.map_or(now.listed, |held| held.listed.clone()),
                    ..now
                }
            })
            .collect();
        self.asks.retain(|account, _| {
            accounts
                .iter()
                .any(|now| now.account == *account && now.listed != Listed::Reconnect)
        });
        self.accounts = Some(accounts);
        for account in asked {
            self.list(account, cx);
        }
    }

    /// Asks `account` for its teams and projects through `cx`. It shows as
    /// loading unless it lists something already.
    fn list(&mut self, account: TrackerAccountRef, cx: &mut Context<'_, Self>) {
        self.asked += 1;
        let ask = self.asked;
        self.asks.insert(account, ask);
        self.set(account, |held| match &held.listed {
            Listed::Ready { .. } => held.listed.clone(),
            _ => Listed::Loading,
        });
        self.ask(
            move |client| async move { client.linear_metadata_with_refresh(account, false).await },
            move |lists, answer| {
                if lists.asks.get(&account) != Some(&ask) {
                    return;
                }
                lists.set(account, |held| match answer {
                    Ok(metadata) => held.offers(&metadata),
                    Err(message) => Listed::Failed(message.to_string()),
                });
            },
            cx,
        );
    }

    /// Sets where the list of `account` stands to what `listed` makes of it.
    fn set(&mut self, account: TrackerAccountRef, listed: impl FnOnce(&AccountList) -> Listed) {
        if let Some(held) = self
            .accounts
            .iter_mut()
            .flatten()
            .find(|held| held.account == account)
        {
            held.listed = listed(held);
        }
    }

    /// Runs `work` with the client of the Environment that holds the Project,
    /// then `done` with its answer, or with why there is none.
    fn ask<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, Result<T, SharedString>) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let Some(project) = self.project else {
            return;
        };
        let app = self.app.clone();
        if app.read(cx).client_of_project(project).is_none() {
            let gone = crate::strings::repo_settings::NOT_CONNECTED.into();
            done(self, Err(gone));
            cx.notify();
            return;
        }
        let lists = cx.entity().downgrade();
        ask_with(
            &app,
            |app| app.client_of_project(project),
            work,
            cx,
            move |answer, cx| {
                let _gone = lists.update(cx, |lists, cx| {
                    done(lists, answer.map_err(|error| said(&error)));
                    cx.notify();
                });
            },
        );
        cx.notify();
    }
}

/// Hands `sender` how the integrations of `client`'s daemon stand, now and at
/// each change, then why the feed ended, unless nobody listens any more.
async fn pump(client: Client, sender: UnboundedSender<Result<IntegrationsInfo, ClientError>>) {
    let mut feed = match client.subscribe_integrations().await {
        Ok(feed) => feed,
        Err(error) => {
            let _gone = sender.send(Err(error));
            return;
        }
    };
    let mut said = Ok(feed.info().clone());
    loop {
        let ended = said.is_err();
        if sender.send(said).is_err() || ended {
            return;
        }
        said = loop {
            match feed.next().await {
                Ok(IntegrationsEvent::Changed(info) | IntegrationsEvent::Resubscribed(info)) => {
                    break Ok(info);
                }
                Ok(_) => {}
                Err(error) => break Err(error),
            }
        };
    }
}

#[cfg(test)]
mod tests;
