//! What a Project's repository can be linked to (ADR 0276): the Linear and
//! Kaneo accounts of the Environment that holds it, and each one's teams and
//! projects, asked for apart so a slow account holds up nobody. The links
//! themselves are in [`RepoSettings`](super::repo_settings::RepoSettings).

use ensemblr_client::Client;
use ensemblr_client::integrations::IntegrationsInfo;
use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{LinkTracker, TrackerAccountRef};
use gpui::{Context, Entity, SharedString};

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
    /// `None` until the accounts have been read once.
    accounts: Option<Vec<AccountList>>,
    /// Whether the Environment is in a Fleet, which a pick is shared with.
    fleet: bool,
    /// Why the accounts couldn't be read.
    failure: Option<SharedString>,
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
            app,
            project,
            accounts: None,
            fleet: false,
            failure: None,
        };
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(fixture) = cx.try_global::<Fixture>() {
            lists.accounts.clone_from(&fixture.accounts);
            lists.fleet = fixture.fleet;
            return lists;
        }
        lists.load(cx);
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

    /// Asks which accounts there are, through `cx`, then each new one for its
    /// list. One that failed before isn't asked again: its own failure may be
    /// what this follows.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.ask(
            |client| async move { client.integrations_overview().await },
            |lists, info, cx| {
                lists.failure = None;
                lists.take(&info, cx);
            },
            |lists, message| lists.failure = Some(message),
            cx,
        );
    }

    /// Asks again, through `cx`, for what couldn't be read: the accounts, or
    /// the lists of those that failed. A [`Fixture`]'s stay as they are.
    pub(crate) fn retry(&mut self, cx: &mut Context<'_, Self>) {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if cx.has_global::<Fixture>() {
            return;
        }
        if self.accounts.is_none() {
            self.load(cx);
            return;
        }
        let failed: Vec<TrackerAccountRef> = self
            .accounts
            .iter()
            .flatten()
            .filter(|account| matches!(account.listed, Listed::Failed(_)))
            .map(|account| account.account)
            .collect();
        for account in failed {
            self.list(account, cx);
        }
    }

    /// Keeps the accounts of `info`, each with the list it already has unless it
    /// was reconnected or has to be, and asks for the others' through `cx`.
    fn take(&mut self, info: &IntegrationsInfo, cx: &mut Context<'_, Self>) {
        self.fleet = info.fleet.is_some();
        let before = self.accounts.take().unwrap_or_default();
        let accounts: Vec<AccountList> = info
            .linear
            .iter()
            .map(AccountList::linear)
            .chain(info.kaneo.iter().map(AccountList::kaneo))
            .map(|now| {
                let held = before.iter().find(|held| held.account == now.account);
                match held {
                    Some(held)
                        if now.listed == Listed::Loading && held.listed != Listed::Reconnect =>
                    {
                        AccountList {
                            listed: held.listed.clone(),
                            ..now
                        }
                    }
                    _ => now,
                }
            })
            .collect();
        let unasked: Vec<TrackerAccountRef> = accounts
            .iter()
            .filter(|account| {
                account.listed == Listed::Loading
                    && !before.iter().any(|held| {
                        held.account == account.account && held.listed == Listed::Loading
                    })
            })
            .map(|account| account.account)
            .collect();
        self.accounts = Some(accounts);
        for account in unasked {
            self.list(account, cx);
        }
    }

    /// Asks `account` for its teams and projects through `cx`.
    fn list(&mut self, account: TrackerAccountRef, cx: &mut Context<'_, Self>) {
        self.set(account, |_| Listed::Loading);
        self.ask(
            move |client| async move { client.linear_metadata_with_refresh(account, false).await },
            move |lists, metadata, _| lists.set(account, |held| held.offers(&metadata)),
            move |lists, message| {
                lists.set(account, |_| Listed::Failed(message.to_string()));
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
    /// then `done` with its answer or `failed` with why there is none.
    fn ask<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T, &mut Context<'_, Self>) + 'static,
        failed: impl FnOnce(&mut Self, SharedString) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ensemblr_client::ClientError>> + Send + 'static,
    {
        let Some(project) = self.project else {
            return;
        };
        let app = self.app.clone();
        if app.read(cx).client_of_project(project).is_none() {
            failed(self, crate::strings::repo_settings::NOT_CONNECTED.into());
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
                    match answer {
                        Ok(answer) => done(lists, answer, cx),
                        Err(error) => failed(lists, said(&error)),
                    }
                    cx.notify();
                });
            },
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
