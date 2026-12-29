//! The search box: the loaded rows match it at once, and once the typing
//! pauses each source the filters pick is asked, and no other.

use std::time::Duration;

use ensemblr_client::ClientError;
use ensemblr_core::EnvironmentId;
use ensemblr_core::integrations::ContainerId;
use gpui::Context;

use super::{AppState, View, failures};

/// How long typing pauses before the sources are asked.
const SEARCH_DELAY: Duration = Duration::from_millis(250);

impl AppState {
    /// The Find shortcut: the Issues view's search box takes the keyboard.
    pub(crate) fn find_issues(&mut self, cx: &mut Context<'_, Self>) {
        if self.view() == View::Issues {
            self.issues.find = self.issues.find.wrapping_add(1);
            cx.notify();
        }
    }

    /// Takes what the search box holds and searches once the typing pauses.
    pub(crate) fn set_issues_search(&mut self, text: &str, cx: &mut Context<'_, Self>) {
        self.issues.set_search(text);
        self.search_issues(SEARCH_DELAY, cx);
        cx.notify();
    }

    /// The Environments whose repositories the filters pick, when they pick
    /// forge issues at all.
    fn forge_search_environments(&self) -> Vec<EnvironmentId> {
        let issues = &self.issues;
        if issues.filter.account.is_some() || issues.filter.team.is_some() {
            return Vec::new();
        }
        issues.forges.searchable(|repository| {
            issues
                .forge_filter
                .is_none_or(|forge| repository.forge == forge)
                && issues
                    .repository
                    .as_ref()
                    .is_none_or(|picked| picked.as_str() == repository.container.id)
        })
    }

    /// Searches for the box's words after `delay`, unless another keystroke
    /// or filter came first: Linear when the filters pick a Tracker account,
    /// each Environment when they pick a forge.
    pub(super) fn search_issues(&mut self, delay: Duration, cx: &mut Context<'_, Self>) {
        self.drop_forge_environments();
        self.issues.search_request = self.issues.search_request.wrapping_add(1);
        let request = self.issues.search_request;
        let query = self.issues.search.clone();
        let tracker = !query.is_empty()
            && self.issues.forge_filter.is_none()
            && self.issues.repository.is_none()
            && (self.issues.info.is_none() || self.issues.connected())
            && self.client().is_some()
            && self.io.is_some();
        let envs = if query.is_empty() || self.io.is_none() {
            Vec::new()
        } else {
            self.forge_search_environments()
        };
        self.issues.linear_searching = tracker;
        self.issues.forges.begin_search(&envs);
        self.issues.settle_search();
        if !tracker && envs.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _gone = this.update(cx, |app, cx| {
                if app.issues.search_request != request {
                    return;
                }
                if tracker {
                    app.search_trackers(query.clone(), request, cx);
                }
                for env in envs {
                    app.search_forge(env, cx);
                }
            });
        })
        .detach();
    }

    /// Asks Linear's search for `query`, for search `request`.
    fn search_trackers(&mut self, query: String, request: u64, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (self.client().cloned(), &self.io) else {
            return;
        };
        let (account, team) = (self.issues.filter.account, self.issues.filter.team.clone());
        let asked = io.run({
            let query = query.clone();
            async move { client.linear_search(&query, account, team, false).await }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if app.issues.search_request != request {
                    return;
                }
                match answer {
                    Ok(list) => app.issues.set_found(&query, list.issues),
                    Err(error) => {
                        tracing::warn!(%error, "Linear's search could not be read");
                        app.issues.linear_searching = false;
                        app.issues.settle_search();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Searches `env` for the box's words anew, when the filters pick it:
    /// after it arrived, or after what it found may no longer be shown.
    pub(super) fn search_forge_again(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if !self.issues.search.is_empty() && self.forge_search_environments().contains(&env) {
            self.resend_search(env, cx);
        }
    }

    /// Sends the box's words to `env` and shows it as being searched. Words
    /// that waited go even when the filters no longer pick `env`: only an
    /// answer ends the search they show.
    fn resend_search(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        self.issues.forges.mark_searching(env);
        self.issues.settle_search();
        self.search_forge(env, cx);
    }

    /// Asks `env` to search its repositories for the box's words. One search
    /// runs per Environment: while one is on its way, the newest words wait
    /// for it and replace any that waited.
    fn search_forge(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (self.environments.client(env).cloned(), self.io.clone())
        else {
            return;
        };
        let request = self.issues.search_request;
        if !self.issues.forges.start_search(env) {
            return;
        }
        let query = self.issues.search.clone();
        let forge = self.issues.forge_filter;
        let repository: Option<ContainerId> = self.issues.repository.clone();
        let asked =
            io.run(async move { client.search_forge_issues(&query, forge, repository).await });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                let again = app.issues.forges.end_search(env);
                if app.issues.search_request == request {
                    let answer = answer.map_err(|error| {
                        tracing::warn!(%error, "forge issues could not be searched");
                        failures::of(&error)
                    });
                    if app.issues.forges.take_hits(env, answer) {
                        app.read_forge_again(env, cx);
                    }
                    app.issues.settle_search();
                    cx.notify();
                }
                if again {
                    app.resend_search(env, cx);
                }
            });
        })
        .detach();
    }
}
