//! The I/O of GitHub and GitLab issues in the Issues view (ADR 0314): each
//! ready Environment's list, and the open issue with its edits and pictures,
//! which stay with the Environment that listed it.

use ensemblr_client::integrations::{
    AssigneeTick, ForgeIssuePatch, ForgeIssueRefusal, IntegrationsFailure,
};
use ensemblr_client::{BlobPlace, Client, ClientError, Failure};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::parse_issue_url;
use gpui::Context;

use super::{AppState, View, asset_urls, failures, refresh::merge_comments};
use crate::model::issues::{IssueTarget, OpenIssue};
use crate::state::blobs::Blobs;

/// Whether the connection was lost with the request on its way, so the daemon
/// may or may not have carried it out.
fn lost(error: &ClientError) -> bool {
    matches!(error, ClientError::Disconnected | ClientError::Protocol(_))
}

impl AppState {
    /// Returns whether the Issues view has anything to list: an account, or a
    /// Project with a GitHub or GitLab repository on a connected Environment.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the sidebar row and empty state read it")
    )]
    pub(crate) fn has_issue_sources(&self) -> bool {
        self.issues.connected()
            || self
                .environments
                .stores()
                .any(|(_, store)| store.projects().any(|project| project.forge.is_some()))
    }

    /// Returns whether an Environment lists the repository of the issue page
    /// `url`, so the Issues view can open it and no browser is needed.
    #[cfg_attr(not(test), expect(dead_code, reason = "issue chips read it"))]
    pub(crate) fn lists_issue_page(&self, url: &str) -> bool {
        let Some(page) = parse_issue_url(url) else {
            return false;
        };
        let id = format!("{}/{}", page.host, page.path).to_lowercase();
        let repositories = self.issues.forges.repositories();
        repositories.iter().any(|held| held.container.id == id)
    }

    /// Opens `target` in the Issues view's detail pane, pinned to the
    /// Environment that lists it when it is a forge's.
    pub(crate) fn open_target(&mut self, target: IssueTarget, cx: &mut Context<'_, Self>) {
        match target {
            IssueTarget::Tracker { account, reference } => {
                self.open_linear_issue(account, reference, cx);
            }
            IssueTarget::Forge { url } => self.open_forge_issue(url, cx),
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
    /// Issues view shows, and the open issue of one that is back is read
    /// again before it can be written.
    pub(in crate::state) fn sync_forge_environments(&mut self, cx: &mut Context<'_, Self>) {
        let arrived = self.take_forge_environments();
        if arrived.is_empty() {
            return;
        }
        if self.view() == View::Issues {
            self.read_forge_envs(&arrived, false, cx);
        }
        let back = self
            .issues
            .forge_open
            .as_ref()
            .is_some_and(|open| open.stale && arrived.contains(&open.env));
        if back {
            self.refresh_open_forge_issue(cx);
        }
    }

    /// Asks every ready Environment for its forge issues, each answer folded
    /// as it arrives; `force` reads every repository now.
    pub(super) fn read_forge_lists(&mut self, force: bool, cx: &mut Context<'_, Self>) {
        self.take_forge_environments();
        let envs: Vec<_> = self.environments.ready_clients().map(|(e, _)| e).collect();
        self.read_forge_envs(&envs, force, cx);
    }

    /// [`Self::read_forge_lists`] for `envs`.
    fn read_forge_envs(&mut self, envs: &[EnvironmentId], force: bool, cx: &mut Context<'_, Self>) {
        let Some(io) = self.io.clone() else {
            return;
        };
        for &env in envs {
            let Some(client) = self.environments.client(env).cloned() else {
                continue;
            };
            let Some(number) = self.issues.forges.begin_read(env) else {
                continue;
            };
            let asked = io.run(async move { client.forge_issues(force).await });
            cx.spawn(async move |this, cx| {
                let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
                let _gone = this.update(cx, |app, cx| {
                    let answer = answer.map_err(|error| {
                        tracing::warn!(%error, "forge issues could not be listed");
                        failures::of(&error)
                    });
                    let changed = app.issues.forges.take_list(env, number, answer);
                    if app.every_environment_ready() {
                        app.issues.prune_forge_filters();
                    }
                    if changed || force {
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    /// Opens the forge issue whose page is `url`: from the Environment that
    /// listed it, else one with its repository. While its draft is open it is
    /// read from the Environment it is pinned to alone.
    pub(super) fn open_forge_issue(&mut self, url: String, cx: &mut Context<'_, Self>) {
        self.take_forge_environments();
        let pinned = self
            .issues
            .forge_open
            .as_ref()
            .filter(|_| {
                let held = self.issues.detail.as_ref();
                self.issues.editing && held.is_some_and(|detail| detail.issue.url == url)
            })
            .map(|open| open.env);
        let envs = pinned.map_or_else(|| self.issues.forges.candidates(&url), |env| vec![env]);
        self.issues.open = Some(OpenIssue {
            account: None,
            identifier: url.clone(),
        });
        self.issues.failure = None;
        self.issues.detail_request = self.issues.detail_request.wrapping_add(1);
        let request = self.issues.detail_request;
        self.issues.loading = !envs.is_empty();
        self.read_forge_detail(envs, url, request, cx);
        cx.notify();
    }

    /// Reads the issue at `url` for detail request `request` from the first of
    /// `envs` that has its repository.
    fn read_forge_detail(
        &mut self,
        mut envs: Vec<EnvironmentId>,
        url: String,
        request: u64,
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
        let asked = io.run({
            let url = url.clone();
            async move { client.forge_issue(&url).await }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if app.issues.detail_request != request {
                    return;
                }
                let unknown = matches!(
                    &answer,
                    Err(ClientError::Daemon(Failure::Integrations(
                        IntegrationsFailure::ForgeIssue {
                            refusal: ForgeIssueRefusal::UnknownRepository,
                        }
                    )))
                );
                if unknown && !envs.is_empty() {
                    app.read_forge_detail(envs, url, request, cx);
                    return;
                }
                app.issues.loading = false;
                match answer {
                    Ok(detail) if app.forge_client(env).is_some() => {
                        app.issues.take_forge_detail(env, &detail);
                        app.load_forge_assets(cx);
                    }
                    Ok(_) => {}
                    Err(error) => {
                        app.issues.open = app.issues.detail.as_ref().map(|detail| OpenIssue {
                            account: detail.issue.account,
                            identifier: OpenIssue::reference(&detail.issue),
                        });
                        app.issues.failure = Some(failures::of(&error));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The client of `env` while it follows its daemon.
    fn forge_client(&self, env: EnvironmentId) -> Option<Client> {
        self.environments
            .ready_clients()
            .find(|(held, _)| *held == env)
            .map(|(_, client)| client.clone())
    }

    /// Reads the open forge issue again from its Environment, quietly. Nothing
    /// replaces it under an open editor, except to make a stale one writable:
    /// the edit is made against what the editor was filled with, not this.
    pub(super) fn refresh_open_forge_issue(&mut self, cx: &mut Context<'_, Self>) {
        let (Some(open), Some(detail), Some(io)) =
            (&self.issues.forge_open, &self.issues.detail, &self.io)
        else {
            return;
        };
        let (env, stale) = (open.env, open.stale);
        if open.writing.is_some() || self.issues.loading || (self.issues.editing && !stale) {
            return;
        }
        let url = detail.issue.url.clone();
        let Some(client) = self.forge_client(env) else {
            return;
        };
        let asked = io.run({
            let url = url.clone();
            async move { client.forge_issue(&url).await }
        });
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
                            && (open.stale || !app.issues.editing)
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
                        app.issues.take_forge_detail(env, &fresh);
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

    /// Writes what the editor's `patch` changed of the title and description,
    /// and closes the editor when nothing differs from what it opened with.
    pub(super) fn save_forge_text(
        &mut self,
        patch: &ensemblr_client::integrations::IssuePatch,
        cx: &mut Context<'_, Self>,
    ) {
        let patch = self.issues.forge_patch(patch);
        if patch == ForgeIssuePatch::default() {
            self.edit_linear(false, cx);
            return;
        }
        let draft = self.issues.draft;
        self.write_forge_issue(patch, Some(draft), cx);
    }

    /// Opens or closes the open forge issue; closing it means completed.
    #[cfg_attr(not(test), expect(dead_code, reason = "the state picker calls it"))]
    pub(crate) fn set_forge_issue_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        let patch = ForgeIssuePatch {
            open: Some(open),
            ..ForgeIssuePatch::default()
        };
        self.write_forge_issue(patch, None, cx);
    }

    /// Gives the open forge issue to the person `id`, or takes it off them;
    /// nobody else is touched.
    #[cfg_attr(not(test), expect(dead_code, reason = "the assignee picker calls it"))]
    pub(crate) fn tick_forge_assignee(
        &mut self,
        id: String,
        assigned: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let patch = ForgeIssuePatch {
            assignee: Some(AssigneeTick { id, assigned }),
            ..ForgeIssuePatch::default()
        };
        self.write_forge_issue(patch, None, cx);
    }

    /// Writes `patch` to the open forge issue through the Environment it is
    /// pinned to, if it can be written and the user may. Nothing on screen
    /// changes before the answer. `draft` is the editor's draft number, for an
    /// edit of the text.
    fn write_forge_issue(
        &mut self,
        patch: ForgeIssuePatch,
        draft: Option<u64>,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.issues.forge_writable() {
            return;
        }
        let (Some(open), Some(detail), Some(io)) =
            (&self.issues.forge_open, &self.issues.detail, &self.io)
        else {
            return;
        };
        let may = open.may;
        if ((patch.title.is_some() || patch.description.is_some()) && !may.text)
            || (patch.open.is_some() && !may.state)
            || (patch.assignee.is_some() && !may.assignees)
        {
            return;
        }
        let env = open.env;
        let (url, id) = (detail.issue.url.clone(), open.id.clone());
        let Some(client) = self.forge_client(env) else {
            return;
        };
        let asked = io.run({
            let patch = patch.clone();
            async move { client.update_forge_issue(&url, id, patch).await }
        });
        self.issues.edit_request = self.issues.edit_request.wrapping_add(1);
        let number = self.issues.edit_request;
        self.issues.begin_forge_write(number);
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                let waiting = app.issues.forge_open.as_ref().and_then(|open| open.writing);
                if waiting != Some(number) {
                    return;
                }
                match answer {
                    Ok(saved) => {
                        app.issues
                            .take_forge_saved(saved.outcome, &saved.detail, &patch, draft);
                        if app.forge_client(env).is_none() {
                            app.issues.lose_forge_env(env);
                        }
                        app.load_forge_assets(cx);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "a forge issue could not be saved");
                        app.issues.fail_forge_write(patch, draft, lost(&error));
                        app.issues.failure = Some(failures::of(&error));
                        app.refresh_open_forge_issue(cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Reads the pictures the open forge issue shows, from its Environment,
    /// this Machine's included, since no daemon path names one. Those read
    /// already are not read again.
    fn load_forge_assets(&mut self, cx: &mut Context<'_, Self>) {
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
