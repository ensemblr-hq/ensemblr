//! The I/O of GitHub and GitLab issues in the Issues view (ADR 0314): each
//! ready Environment's list, and the open issue with its pictures, which stay
//! with the Environment that listed it. Its edits are in [`super::forge_write`].

use ensemblr_client::integrations::{ForgeIssueDetail, ForgeIssueRefusal, IntegrationsFailure};
use ensemblr_client::{BlobPlace, Client, ClientError, Failure};
use ensemblr_core::EnvironmentId;
use gpui::Context;

use super::{AppState, View, asset_urls, failures, refresh::merge_comments};
use crate::model::issues::forge_open::ForgeRef;
use crate::model::issues::reads::ListRead;
use crate::model::issues::{IssueTarget, OpenIssue};
use crate::state::blobs::Blobs;
use crate::strings::integrations::forge_issues as words;

/// Why the daemon refused a forge issue's request, if `error` is such a
/// refusal.
pub(super) fn refusal(error: &ClientError) -> Option<&ForgeIssueRefusal> {
    match error {
        ClientError::Daemon(Failure::Integrations(IntegrationsFailure::ForgeIssue { refusal })) => {
            Some(refusal)
        }
        _ => None,
    }
}

/// How an Environment's list is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ForgeRead {
    /// What is held, with what is due read.
    Fresh,
    /// Every repository read now.
    Forced,
    /// What differs from this revision, while a repository is being read.
    After(u64),
}

/// An issue being read to show in the pane.
struct Opening {
    /// What was asked for.
    issue: ForgeRef,
    /// It was followed from a chip or the title band, so the Issues view
    /// shows only once it was read, and the browser takes what no
    /// Environment serves.
    link: bool,
    /// The detail request it belongs to.
    request: u64,
}

impl AppState {
    /// Returns whether the Issues view has anything to list: an account, or a
    /// Project with a GitHub or GitLab repository on a connected Environment.
    pub(crate) fn has_issue_sources(&self) -> bool {
        self.issues.connected() || self.has_forge_projects()
    }

    /// Returns whether a Project of a connected Environment has a GitHub or
    /// GitLab repository. Without one the view shows nothing of the forges.
    pub(crate) fn has_forge_projects(&self) -> bool {
        self.environments
            .stores()
            .any(|(_, store)| store.projects().any(|project| project.forge.is_some()))
    }

    /// Opens `target` in the Issues view's detail pane, pinned to the
    /// Environment that lists it when it is a forge's.
    pub(crate) fn open_target(&mut self, target: IssueTarget, cx: &mut Context<'_, Self>) {
        match target {
            IssueTarget::Tracker { account, reference } => {
                self.open_linear_issue(account, reference, cx);
            }
            IssueTarget::Forge(issue) => self.open_forge_issue(issue, cx),
        }
    }

    /// Ends what an Environment that no longer follows its daemon answered:
    /// its rows and hits go, and the issue it listed can't be written.
    pub(in crate::state) fn drop_forge_environments(&mut self) {
        let ready: Vec<_> = self.environments.ready_clients().map(|(e, _)| e).collect();
        for env in self.issues.forges.retain(&ready) {
            self.issues.lose_forge_env(env);
        }
    }

    /// Returns whether every Environment follows its daemon: until then a
    /// repository only one of them has may still be on its way.
    fn every_environment_ready(&self) -> bool {
        self.environments
            .all()
            .all(|(_, conn)| conn.is_ready() || conn.duplicate_of.is_some())
    }

    /// Takes the Environments that may be asked now.
    fn take_forge_environments(&mut self) -> Vec<EnvironmentId> {
        self.drop_forge_environments();
        let ready: Vec<_> = self.environments.ready_clients().map(|(e, _)| e).collect();
        let own = self.environments.own_key();
        self.issues.forges.admit(&ready, own)
    }

    /// Follows a change of the Environments: a new one is listed while the
    /// Issues view shows, and searched when the box holds words, and the open
    /// issue of one that is back is read again before it can be written.
    pub(in crate::state) fn sync_forge_environments(&mut self, cx: &mut Context<'_, Self>) {
        let arrived = self.take_forge_environments();
        if arrived.is_empty() {
            return;
        }
        if self.view() == View::Issues {
            self.read_forge_envs(&arrived, (ForgeRead::Fresh, false), cx);
            for &env in &arrived {
                self.search_forge_again(env, cx);
            }
        }
        let back = self
            .issues
            .forge_open
            .as_ref()
            .is_some_and(|open| open.block.is_some() && arrived.contains(&open.env));
        if back {
            self.refresh_open_forge_issue(cx);
        }
    }

    /// Asks every ready Environment for its forge issues, each answer folded
    /// as it arrives; `force` reads every repository now, and `shown` says
    /// the user waits for it.
    pub(super) fn read_forge_lists(
        &mut self,
        (force, shown): (bool, bool),
        cx: &mut Context<'_, Self>,
    ) {
        self.take_forge_environments();
        let envs: Vec<_> = self.environments.ready_clients().map(|(e, _)| e).collect();
        let read = if force {
            ForgeRead::Forced
        } else {
            ForgeRead::Fresh
        };
        self.read_forge_envs(&envs, (read, shown), cx);
    }

    /// [`Self::read_forge_lists`] for `envs`, asking as `read` says. An
    /// answer that says a repository is still being read is followed at once,
    /// naming its revision, while the Issues view shows.
    fn read_forge_envs(
        &mut self,
        envs: &[EnvironmentId],
        (read, shown): (ForgeRead, bool),
        cx: &mut Context<'_, Self>,
    ) {
        let Some(io) = self.io.clone() else {
            return;
        };
        for &env in envs {
            let Some(client) = self.environments.client(env).cloned() else {
                continue;
            };
            let Some(number) = self.issues.forges.begin_read(env, shown) else {
                continue;
            };
            let asked = io.run(async move {
                match read {
                    ForgeRead::Fresh => client.forge_issues(false).await,
                    ForgeRead::Forced => client.forge_issues(true).await,
                    ForgeRead::After(seen) => client.forge_issues_since(seen).await,
                }
            });
            cx.spawn(async move |this, cx| {
                let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
                let _gone = this.update(cx, |app, cx| {
                    let answer = answer.map_err(|error| {
                        tracing::warn!(%error, "forge issues could not be listed");
                        failures::of(&error)
                    });
                    let taken = app.issues.forges.take_list(env, number, answer);
                    if app.every_environment_ready() {
                        app.issues.prune_forge_filters();
                    }
                    if taken.retired {
                        app.search_forge_again(env, cx);
                    }
                    if let Some(seen) = taken.reread
                        && app.view() == View::Issues
                    {
                        app.read_forge_envs(&[env], (ForgeRead::After(seen), false), cx);
                    }
                    if taken.changed {
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    /// Ends a detail read on its way, so its answer replaces nothing: the
    /// pane keeps what it holds.
    pub(super) fn drop_pending_detail(&mut self) {
        if !self.issues.loading {
            return;
        }
        self.issues.detail_request = self.issues.detail_request.wrapping_add(1);
        self.issues.loading = false;
        self.keep_held_open();
    }

    /// Highlights in the list what the pane holds.
    fn keep_held_open(&mut self) {
        self.issues.open = self.issues.detail.as_ref().map(|detail| OpenIssue {
            account: detail.issue.account,
            identifier: OpenIssue::reference(&detail.issue),
        });
    }

    /// Opens `issue`, as a row names it: from the Environment that lists it,
    /// else one with its repository. While its draft is open it is read from
    /// the Environment it is pinned to alone. Nothing is opened while a text
    /// save of another is on its way.
    pub(crate) fn open_forge_issue(&mut self, issue: ForgeRef, cx: &mut Context<'_, Self>) {
        if self.issues.forge_save_pending() {
            return;
        }
        self.take_forge_environments();
        let pinned = self
            .issues
            .forge_open
            .as_ref()
            .filter(|_| self.issues.editing && self.issues.holds_forge(&issue))
            .map(|open| open.env);
        let envs = pinned.map_or_else(|| self.issues.forges.candidates(&issue), |env| vec![env]);
        self.issues.open = Some(OpenIssue {
            account: None,
            identifier: issue.url.clone(),
        });
        self.issues.failure = None;
        self.issues.detail_request = self.issues.detail_request.wrapping_add(1);
        self.issues.loading = !envs.is_empty();
        let opening = Opening {
            issue,
            link: false,
            request: self.issues.detail_request,
        };
        self.read_forge_detail(envs, opening, cx);
        cx.notify();
    }

    /// Follows `issue` from a chip or the title band: asks the connected
    /// Environments for it, whether or not the Issues view was ever opened,
    /// and shows it there once read. The browser opens the page when none
    /// serves it.
    pub(super) fn follow_forge_link(&mut self, issue: ForgeRef, cx: &mut Context<'_, Self>) {
        if self.issues.forge_save_pending() {
            self.show(View::Issues, cx);
            return;
        }
        self.take_forge_environments();
        self.drop_pending_detail();
        self.issues.detail_request = self.issues.detail_request.wrapping_add(1);
        let envs = self.issues.forges.candidates(&issue);
        if envs.is_empty() {
            cx.open_url(&issue.url);
            return;
        }
        let opening = Opening {
            issue,
            link: true,
            request: self.issues.detail_request,
        };
        self.read_forge_detail(envs, opening, cx);
    }

    /// Reads `opening`'s issue from the first of `envs` that has its
    /// repository.
    fn read_forge_detail(
        &mut self,
        mut envs: Vec<EnvironmentId>,
        opening: Opening,
        cx: &mut Context<'_, Self>,
    ) {
        if envs.is_empty() {
            return;
        }
        let env = envs.remove(0);
        let (Some(client), Some(io)) = (self.environments.client(env).cloned(), &self.io) else {
            self.issues.loading = false;
            return;
        };
        let url = opening.issue.url.clone();
        let asked = io.run(async move { client.forge_issue(&url).await });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                app.answer_forge_detail(env, envs, opening, answer, cx);
            });
        })
        .detach();
    }

    /// Takes `env`'s `answer` to `opening`, unless something else was asked
    /// for since; `rest` are the Environments still to try.
    fn answer_forge_detail(
        &mut self,
        env: EnvironmentId,
        rest: Vec<EnvironmentId>,
        opening: Opening,
        answer: Result<ForgeIssueDetail, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.issues.detail_request != opening.request {
            return;
        }
        let refused = answer.as_ref().err().and_then(refusal);
        let unknown = matches!(refused, Some(ForgeIssueRefusal::UnknownRepository));
        if unknown && !rest.is_empty() {
            self.read_forge_detail(rest, opening, cx);
            return;
        }
        let not_served = unknown || matches!(refused, Some(ForgeIssueRefusal::NotAnIssue));
        if opening.link && not_served {
            cx.open_url(&opening.issue.url);
            return;
        }
        self.issues.loading = false;
        match answer {
            Ok(detail) if self.forge_client(env).is_some() => {
                self.show_forge_detail(env, &detail, &opening, cx);
            }
            Ok(_) => {}
            Err(error) => self.refuse_opening(&opening, failures::of(&error), cx),
        }
        cx.notify();
    }

    /// Says why `opening`'s issue did not open, over what the pane holds. A
    /// followed link shows the Issues view for it, and loads the list quietly:
    /// the answer of a read the user waits for would erase the words.
    fn refuse_opening(&mut self, opening: &Opening, why: String, cx: &mut Context<'_, Self>) {
        if opening.link {
            self.show(View::Issues, cx);
            self.read_lists(ListRead::Quiet, cx);
        }
        self.keep_held_open();
        self.issues.failure = Some(why);
    }

    /// Shows `detail`, which `env` read for `opening`. Another issue at the
    /// page asked for is said, and never shown in its place.
    fn show_forge_detail(
        &mut self,
        env: EnvironmentId,
        detail: &ForgeIssueDetail,
        opening: &Opening,
        cx: &mut Context<'_, Self>,
    ) {
        if opening.issue.conflicts(detail.row.id.as_ref()) {
            if self.issues.holds_forge(&opening.issue) {
                self.issues.replace_forge_open();
            }
            self.refuse_opening(opening, words::REPLACED.get().to_owned(), cx);
            return;
        }
        if opening.link {
            self.show_issues(cx);
        }
        let listed = self
            .issues
            .forges
            .row_of(&opening.issue)
            .filter(|row| row.env == env)
            .and_then(|row| row.issue.viewer.clone());
        if self.issues.editing && self.issues.holds_forge(&opening.issue) {
            self.issues.reread_forge_detail(env, detail);
        } else {
            self.issues.take_forge_detail(env, detail);
            self.issues.bind_forge_viewer(listed.as_ref());
        }
        self.load_forge_assets(cx);
    }

    /// The client of `env` while it follows its daemon.
    pub(super) fn forge_client(&self, env: EnvironmentId) -> Option<Client> {
        self.environments
            .ready_clients()
            .find(|(held, _)| *held == env)
            .map(|(_, client)| client.clone())
    }

    /// Reads the open forge issue again from its Environment, quietly. Nothing
    /// replaces it under an open editor, except to make a blocked one
    /// writable: the edit is made against what the editor was filled with,
    /// not this.
    pub(super) fn refresh_open_forge_issue(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(open), Some(detail), Some(io)) =
            (&self.issues.forge_open, &self.issues.detail, &self.io)
        else {
            return;
        };
        let (env, blocked) = (open.env, open.block.is_some());
        if open.writing.is_some() || self.issues.loading || (self.issues.editing && !blocked) {
            return;
        }
        let url = detail.issue.url.clone();
        let Some(client) = self.forge_client(env) else {
            return;
        };
        let asked = io.run(async move { client.forge_issue(&url).await });
        self.issues.quiet_detail_request = self.issues.quiet_detail_request.wrapping_add(1);
        let quiet = self.issues.quiet_detail_request;
        let request = self.issues.detail_request;
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                let unchanged = app.issues.quiet_detail_request == quiet
                    && app.issues.detail_request == request
                    && app.issues.forge_open.as_ref().is_some_and(|open| {
                        open.env == env
                            && open.writing.is_none()
                            && (open.block.is_some() || !app.issues.editing)
                    });
                if !unchanged || app.forge_client(env).is_none() {
                    return;
                }
                match answer {
                    Ok(mut fresh) => {
                        let held = app.issues.detail.clone();
                        if fresh.detail.comments_incomplete
                            && let Some(held) = &held
                        {
                            fresh.detail.comments =
                                merge_comments(&held.comments, fresh.detail.comments);
                        }
                        let was = app.issues.forge_open.clone();
                        app.issues.reread_forge_detail(env, &fresh);
                        if app.issues.detail != held || app.issues.forge_open != was {
                            app.load_forge_assets(cx);
                            cx.notify();
                        }
                    }
                    Err(error) => tracing::debug!(%error, "a forge issue could not be read again"),
                }
            });
        })
        .detach();
    }

    /// Reads the pictures the open forge issue shows, from its Environment,
    /// this Machine's included, since no daemon path names one. Those read
    /// already are not read again.
    pub(super) fn load_forge_assets(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(open), Some(detail)) = (&self.issues.forge_open, &self.issues.detail) else {
            return;
        };
        let (Some(client), url) = (self.forge_client(open.env), detail.issue.url.clone()) else {
            return;
        };
        let addresses = asset_urls(detail);
        let Some(io) = self.io.clone() else {
            return;
        };
        let request = self.issues.detail_request;
        let blobs = Blobs::get(cx);
        for address in addresses {
            if matches!(self.issues.assets.get(&address), Some(Ok(_))) {
                continue;
            }
            let asked = io.run({
                let (blobs, client) = (blobs.clone(), client.clone());
                let place = BlobPlace::ForgeAsset {
                    url: url.clone(),
                    address: address.clone(),
                };
                async move { blobs.read(&client, place).await }
            });
            let url = url.clone();
            cx.spawn(async move |this, cx| {
                let answer = asked.await;
                let _gone = this.update(cx, |app, cx| {
                    let held = app.issues.detail.as_ref();
                    if app.issues.detail_request != request
                        || held.is_none_or(|detail| detail.issue.url != url)
                    {
                        return;
                    }
                    let read = answer.map_or_else(
                        || Err(failures::of(&ClientError::Disconnected)),
                        |read| read.map_err(|error| error.to_string()),
                    );
                    if let Err(error) = &read {
                        tracing::warn!(%error, "an issue's picture could not be read");
                    }
                    app.issues.assets.insert(address, read);
                    cx.notify();
                });
            })
            .detach();
        }
    }
}
