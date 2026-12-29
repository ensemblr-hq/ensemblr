//! The I/O of GitHub and GitLab issues in the Issues view (ADR 0314): each
//! ready Environment's list, and the open issue's quiet rereads and pictures,
//! which stay with the Environment that listed it. Opening one is in
//! [`super::forge_opening`] and its edits are in [`super::forge_write`].

use ensemblr_client::integrations::{ForgeIssueDetail, ForgeIssueRefusal, IntegrationsFailure};
use ensemblr_client::{BlobPlace, Client, ClientError, Failure};
use ensemblr_core::EnvironmentId;
use gpui::Context;

use super::{AppState, View, asset_urls, failures, refresh::merge_comments};
use crate::model::issues::IssueTarget;
use crate::state::blobs::Blobs;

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
    pub(super) fn take_forge_environments(&mut self) -> Vec<EnvironmentId> {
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

    /// Reads `env`'s list because an answer named a user it doesn't.
    pub(super) fn read_forge_again(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        self.read_forge_envs(&[env], (ForgeRead::Fresh, false), cx);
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
                    if taken.search {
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
        if open.writing.is_some() || self.issues.loading() || (self.issues.editing && !blocked) {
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
                    Ok(fresh) => app.take_fresh_forge_detail(env, fresh, cx),
                    Err(error) => tracing::debug!(%error, "a forge issue could not be read again"),
                }
            });
        })
        .detach();
    }

    /// Shows `fresh`, a quiet read of the open issue through `env`, where it
    /// differs. Comments a long issue left out stay.
    fn take_fresh_forge_detail(
        &mut self,
        env: EnvironmentId,
        mut fresh: ForgeIssueDetail,
        cx: &mut Context<'_, Self>,
    ) {
        let held = self.issues.detail.clone();
        if fresh.detail.comments_incomplete
            && let Some(held) = &held
        {
            fresh.detail.comments = merge_comments(&held.comments, fresh.detail.comments);
        }
        if self.issues.forges.doubts(env, &fresh.row.issue) {
            self.read_forge_again(env, cx);
        }
        let was = self.issues.forge_open.clone();
        self.issues.reread_forge_detail(env, &fresh);
        if self.issues.detail != held || self.issues.forge_open != was {
            self.load_forge_assets(cx);
            cx.notify();
        }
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
                    if held.is_none_or(|detail| detail.issue.url != url) {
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
