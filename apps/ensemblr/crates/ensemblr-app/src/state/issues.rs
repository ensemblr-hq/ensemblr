//! Linear's app-side I/O: one integrations feed, list and detail reads,
//! OAuth, disconnect and one-request optimistic edits.

use std::collections::BTreeSet;
use std::time::Duration;

use ensemblr_client::integrations::{
    IntegrationsEvent, IntegrationsInfo, IntegrationsNotice, IssueDetail, IssuePatch, IssueScope,
    LinearAccountInfo,
};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::{ContainerId, IssueAccountId, LinearIssueId, TrackerKey};
use gpui::{App, Context};
use tokio::sync::mpsc::UnboundedSender;

use super::app::AppState;
use crate::model::View;
use crate::model::issues::{
    AssigneeFilter, IssuesModel, IssuesSaved, LinkedIssue, OpenIssue, Saving, StateKey,
};
use crate::model::linear::LinearModel;
use crate::strings::failures;
use crate::strings::integrations;

/// How long typing pauses before Linear is asked.
const SEARCH_DELAY: Duration = Duration::from_millis(250);

/// Applies `patch` for `account` to `linear`’s visible detail while the request runs.
fn apply_optimistic_edit(linear: &mut IssuesModel, account: IssueAccountId, patch: &IssuePatch) {
    let assignee = match patch.assignee.as_ref() {
        Some(ensemblr_client::integrations::Assignee::Nobody) => Some(None),
        Some(ensemblr_client::integrations::Assignee::User { id }) => linear
            .metadata
            .get(&account)
            .and_then(|metadata| metadata.users.iter().find(|user| user.id.as_str() == id))
            .cloned()
            .map(Some),
        None => None,
    };
    let state = patch.state.as_ref().and_then(|id| {
        linear
            .metadata
            .get(&account)
            .into_iter()
            .flat_map(|metadata| metadata.containers.iter())
            .flat_map(|team| team.states.iter())
            .find(|state| state.id.as_str() == id)
            .cloned()
    });
    let Some(detail) = &mut linear.detail else {
        return;
    };
    if let Some(priority) = patch.priority {
        detail.issue.priority = priority;
    }
    if let Some(title) = &patch.title {
        detail.issue.title.clone_from(title);
    }
    if let Some(description) = &patch.description {
        detail.description = Some(description.clone());
    }
    if let Some(state) = state {
        detail.state_id = state.id;
        detail.issue.state_name.clone_from(&state.name);
        detail.state_name = state.name;
        if let Some(kind) = state.state {
            detail.issue.state = kind;
        }
    }
    if let Some(assignee) = assignee {
        detail.issue.assignee = assignee;
    }
}

impl AppState {
    /// The Issues view's model.
    pub(crate) const fn issues(&self) -> &IssuesModel {
        &self.issues
    }

    /// Linear's own sign-in and script row.
    pub(crate) const fn linear(&self) -> &LinearModel {
        &self.linear
    }

    /// Restores this surface's filters, then reloads it.
    pub(crate) fn reset_issues_filters(&mut self, cx: &mut Context<'_, Self>) {
        self.issues.reset_filter();
        self.refresh_issues(cx);
    }

    /// Picks this surface's Assignee filter.
    pub(crate) fn set_issues_assignee(
        &mut self,
        assignee: AssigneeFilter,
        cx: &mut Context<'_, Self>,
    ) {
        self.issues.assignee = assignee;
        cx.notify();
    }

    /// Picks this surface's state filter: one state, or every state.
    pub(crate) fn set_issues_state(&mut self, state: Option<StateKey>, cx: &mut Context<'_, Self>) {
        self.issues.state = state;
        cx.notify();
    }

    /// Picks the organization filter and reloads the merged list.
    pub(crate) fn set_issues_account(
        &mut self,
        account: Option<IssueAccountId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.issues.set_account(account);
        self.redraw_and_refresh(cx);
    }

    /// Redraws the changed filter at once, then refreshes the list.
    fn redraw_and_refresh(&mut self, cx: &mut Context<'_, Self>) {
        cx.notify();
        self.refresh_issues(cx);
    }

    /// Picks the team filter and reloads its cached scope.
    pub(crate) fn set_issues_team(
        &mut self,
        team: Option<ContainerId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.issues.set_team(team);
        self.refresh_issues(cx);
    }

    /// Picks the issue window and reloads it.
    pub(crate) fn set_issues_scope(&mut self, scope: IssueScope, cx: &mut Context<'_, Self>) {
        self.issues.filter.scope = scope;
        self.refresh_issues(cx);
    }

    /// Restores the filters kept in the app layout.
    pub(crate) fn restore_issues_filters(
        &mut self,
        saved: IssuesSaved,
        cx: &mut Context<'_, Self>,
    ) {
        (self.issues.filter, self.issues.assignee, self.issues.state) =
            (saved.filter, saved.assignee, saved.state);
        cx.notify();
    }

    /// The selected Workspace's issue, resolved to this Machine's Linear
    /// account where possible.
    ///
    /// No connected account for this organization: an unqualified
    /// lookup would search another one, and one to sign in again
    /// to is refused, so open the web page.
    pub(crate) fn linked_issue(&self, cx: &App) -> Option<LinkedIssue> {
        use ensemblr_core::{Source, Tracker};

        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(linked) = &self.issues.linked_fixture {
            return Some(linked.clone());
        }

        let detail = self.selected.and_then(|key| self.models.get(&key))?;
        let model = detail.read(cx);
        let Source::Issue {
            title,
            url,
            tracker,
        } = &model.detail()?.source
        else {
            return None;
        };
        match tracker {
            Tracker::Kaneo(issue) => Some(LinkedIssue::Web {
                label: issue.key.clone(),
                url: url.clone(),
                title: title.clone(),
            }),
            Tracker::Linear(issue) => {
                let account = self.issues.info.as_ref().and_then(|info| {
                    info.linear
                        .iter()
                        .find(|account| {
                            account.organization == issue.organization
                                && account.state
                                    == ensemblr_client::integrations::TrackerAccountState::Connected
                        })
                        .map(|account| account.id)
                });
                let Some(account) = account else {
                    return Some(LinkedIssue::Web {
                        label: issue.identifier.clone(),
                        title: title.clone(),
                        url: url.clone(),
                    });
                };
                Some(LinkedIssue::Linear {
                    account: Some(account.into()),
                    identifier: issue.identifier.clone(),
                    title: title.clone(),
                })
            }
            Tracker::Github { number } | Tracker::Gitlab { iid: number } => {
                Some(LinkedIssue::Web {
                    label: format!("#{number}"),
                    title: title.clone(),
                    url: url.clone(),
                })
            }
            Tracker::Other => Some(LinkedIssue::Web {
                label: integrations::trackers::LINKED_ISSUE_LABEL.to_string(),
                title: title.clone(),
                url: url.clone(),
            }),
        }
    }

    /// Linear's model, for deterministic scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_linear_fixture(&mut self, model: LinearModel, cx: &mut Context<'_, Self>) {
        self.linear = model;
        cx.notify();
    }

    /// The Issues view's model, for deterministic scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_issues_fixture(&mut self, model: IssuesModel, cx: &mut Context<'_, Self>) {
        self.issues = model;
        cx.notify();
    }

    /// Opens the integrations subscription once the workspace feed has a
    /// client. It reconnects inside the client feed.
    pub(super) fn follow_integrations(&mut self, cx: &mut Context<'_, Self>) {
        if self.integrations_pump.is_some() {
            return;
        }
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        let client = client.clone();
        let mut feed = io.forward(move |sender| pump(client, sender));
        self.integrations_pump = Some(cx.spawn(async move |this, cx| {
            while let Some(update) = feed.recv().await {
                if this
                    .update(cx, |app, cx| {
                        let changed = matches!(&update, IntegrationFeed::Info(_));
                        match update {
                            IntegrationFeed::LinearChanged(written) => {
                                app.linear_cache_changed(&written, cx);
                            }
                            IntegrationFeed::Info(info) => {
                                app.issues.set_info(info);
                                app.secrets_notices.clear();
                            }
                            IntegrationFeed::Notice { workspace, notice } => {
                                app.take_integrations_notice(workspace, &notice);
                            }
                        }
                        if changed && app.view() == View::Issues {
                            app.refresh_issues(cx);
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _gone = this.update(cx, |app, _| app.integrations_pump = None);
        }));
    }

    /// Loads the Issues view's cached window, synced where it is stale.
    pub(crate) fn refresh_issues(&mut self, cx: &mut Context<'_, Self>) {
        self.read_issues(false, cx);
    }

    /// Reloads the window from Linear, as the Refresh button asks: the
    /// list, each organization's choices and the open issue.
    pub(crate) fn reload_issues(&mut self, cx: &mut Context<'_, Self>) {
        self.read_issues(true, cx);
        self.refresh_open_issue(cx);
    }

    /// Reads the list for the filters, and each organization's choices;
    /// `force` syncs from Linear past the daemon's caches and resets the
    /// organization's choices already requested. `cx` applies the answers.
    ///
    /// The team filter lists every team of every organization.
    /// What was searched for follows the filters it is narrowed by.
    fn read_issues(&mut self, force: bool, cx: &mut Context<'_, Self>) {
        if force {
            self.issues.metadata_asked.clear();
        }
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        self.issues.loading = true;
        self.issues.refreshing = true;
        self.issues.failure = None;
        self.issues.list_request = self.issues.list_request.wrapping_add(1);
        let request = self.issues.list_request;
        let filter = self.issues.filter.clone();
        let asked = io.run({
            let client = client.clone();
            async move {
                if force {
                    client.linear_issues_synced(filter).await
                } else {
                    client.linear_issues(filter).await
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if app.issues.list_request != request {
                    return;
                }
                app.issues.listed = request;
                match answer {
                    Ok(list) => app.issues.set_list(list.issues, list.narrowed),
                    Err(error) => {
                        app.issues.loading = false;
                        app.issues.refreshing = false;
                        app.issues.failure = Some(failures::of(&error).clone());
                    }
                }
                cx.notify();
                app.run_pending_cache_read(cx);
            });
        })
        .detach();
        let accounts: Vec<_> = self
            .issues
            .info
            .iter()
            .flat_map(|info| {
                info.linear
                    .iter()
                    .map(|account| IssueAccountId::from(account.id))
                    .chain(
                        info.kaneo
                            .iter()
                            .map(|account| IssueAccountId::from(account.id)),
                    )
            })
            .collect();
        for account in accounts {
            self.load_issue_metadata(account, force, cx);
        }
        if !self.issues.search.is_empty() {
            self.search_issues(Duration::ZERO, cx);
        }
        cx.notify();
    }
}

/// The search box and the issue open beside the list.
impl AppState {
    /// The Find shortcut: the Issues view's search box takes the keyboard.
    pub(crate) fn find_issues(&mut self, cx: &mut Context<'_, Self>) {
        if self.view() == View::Issues {
            self.issues.find = self.issues.find.wrapping_add(1);
            cx.notify();
        }
    }

    /// Takes what the search box holds: the loaded rows match it at once,
    /// and Linear is asked once the typing pauses.
    pub(crate) fn set_issues_search(&mut self, text: &str, cx: &mut Context<'_, Self>) {
        self.issues.set_search(text);
        self.search_issues(SEARCH_DELAY, cx);
        cx.notify();
    }

    /// Asks Linear's search for the box's words after `delay`, unless
    /// another keystroke or filter came first.
    fn search_issues(&mut self, delay: Duration, cx: &mut Context<'_, Self>) {
        self.issues.search_request = self.issues.search_request.wrapping_add(1);
        let request = self.issues.search_request;
        let query = self.issues.search.clone();
        self.issues.searching = false;
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        if query.is_empty() {
            return;
        }
        self.issues.searching = true;
        let (client, io) = (client.clone(), io.clone());
        let (account, team) = (self.issues.filter.account, self.issues.filter.team.clone());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let current = this
                .update(cx, |app, _| app.issues.search_request == request)
                .unwrap_or(false);
            if !current {
                return;
            }
            let asked = io.run({
                let query = query.clone();
                async move { client.linear_search(&query, account, team, false).await }
            });
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if app.issues.search_request != request {
                    return;
                }
                match answer {
                    Ok(list) => app.issues.set_found(&query, list.issues),
                    Err(error) => {
                        tracing::warn!(%error, "Linear's search could not be read");
                        app.issues.searching = false;
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens `identifier` in the detail pane.
    pub(crate) fn open_linear_issue(
        &mut self,
        account: Option<IssueAccountId>,
        identifier: String,
        cx: &mut Context<'_, Self>,
    ) {
        self.issues.open = Some(OpenIssue {
            account,
            identifier: identifier.clone(),
        });
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        self.issues.loading = true;
        self.issues.failure = None;
        self.issues.detail_request = self.issues.detail_request.wrapping_add(1);
        self.issues.edit_request = self.issues.edit_request.wrapping_add(1);
        let request = self.issues.detail_request;
        let asked = io.run({
            let client = client.clone();
            async move { read_issue(&client, account, &identifier).await }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                if app.issues.detail_request != request {
                    return;
                }
                app.issues.loading = false;
                match answer {
                    Ok(detail) if !app.issues.allows(detail.issue.account) => {
                        app.issues.open = None;
                    }
                    Ok(detail) => {
                        app.issues.open = Some(OpenIssue {
                            account: detail.issue.account,
                            identifier: OpenIssue::reference(&detail.issue),
                        });
                        app.issues.detail = Some(detail.clone());
                        app.load_issue_assets(&detail, request, true, cx);
                        app.load_issue_metadata_of(&detail, cx);
                    }
                    Err(error) => {
                        app.issues.open = app.issues.detail.as_ref().map(|detail| OpenIssue {
                            account: detail.issue.account,
                            identifier: OpenIssue::reference(&detail.issue),
                        });
                        app.issues.failure = Some(failures::of(&error).clone());
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Opens `identifier` from elsewhere, the title band's linked issue:
    /// loads the list too, and scrolls it to the issue once it's there.
    pub(crate) fn reveal_issue(
        &mut self,
        account: Option<IssueAccountId>,
        identifier: String,
        cx: &mut Context<'_, Self>,
    ) {
        self.issues.reveal = self.issues.reveal.wrapping_add(1);
        self.refresh_issues(cx);
        self.issues.reveal_list = self.issues.list_request;
        self.open_linear_issue(account, identifier, cx);
    }

    /// Reads the pictures `detail` shows, for the detail request `request`,
    /// through `cx`. `fresh` forgets the ones held first; otherwise only
    /// those not held are read, so a quiet refresh leaves the pictures on
    /// screen.
    fn load_issue_assets(
        &mut self,
        detail: &IssueDetail,
        request: u64,
        fresh: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io), Some(account)) = (
            &self.environments.own.client,
            &self.io,
            detail.issue.account,
        ) else {
            return;
        };
        if fresh {
            self.issues.assets.clear();
        }
        for url in asset_urls(detail) {
            if self.issues.assets.contains_key(&url) {
                continue;
            }
            let asked = io.run({
                let client = client.clone();
                let url = url.clone();
                async move { client.linear_asset(account, &url).await }
            });
            cx.spawn(async move |this, cx| {
                let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
                let _gone = this.update(cx, |app, cx| {
                    if app.issues.detail_request != request {
                        return;
                    }
                    let read = answer.map_err(|error| {
                        tracing::warn!(%error, "an issue's picture could not be read");
                        failures::of(&error)
                    });
                    app.issues.assets.insert(url, read);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// Reads the open issue's account's editor choices, once.
    fn load_issue_metadata_of(&mut self, detail: &IssueDetail, cx: &mut Context<'_, Self>) {
        if let Some(account) = detail.issue.account {
            self.load_issue_metadata(account, false, cx);
        }
    }

    /// Reads `account`'s teams, users and the rest, once: the editor and
    /// the team filter both use them. `force` asks Linear, past the
    /// daemon's cache of them.
    fn load_issue_metadata(
        &mut self,
        account: IssueAccountId,
        force: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        if !self.issues.metadata_asked.insert(account) {
            return;
        }
        let asked = io.run({
            let client = client.clone();
            async move { client.linear_metadata_with_refresh(account, force).await }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                match answer {
                    Ok(metadata) => app.issues.set_metadata(account, metadata),
                    Err(error) => {
                        tracing::warn!(%error, "Linear's editor choices could not be read");
                        app.issues.metadata_asked.remove(&account);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Closes the open issue, so a narrow window shows the list again.
    pub(crate) fn close_linear_issue(&mut self, cx: &mut Context<'_, Self>) {
        self.issues.detail_request = self.issues.detail_request.wrapping_add(1);
        self.issues.detail = None;
        self.issues.open = None;
        self.issues.editing = false;
        self.issues.loading = false;
        cx.notify();
    }

    /// Shows or hides the editor rail.
    pub(crate) fn edit_linear(&mut self, editing: bool, cx: &mut Context<'_, Self>) {
        self.issues.editing = editing;
        if !editing {
            self.refresh_open_issue(cx);
        }
        cx.notify();
    }

    /// The editor's Save: writes `patch` and leaves editing once Linear
    /// took it, unless more was typed meanwhile; refused, the editor stays
    /// open with the failure.
    pub(crate) fn save_linear_issue(&mut self, patch: IssuePatch, cx: &mut Context<'_, Self>) {
        self.update_linear_issue(patch, cx);
        self.issues.saving = Some(Saving {
            request: self.issues.edit_request,
            draft: self.issues.draft,
        });
    }

    /// The editor's title or description changed.
    pub(crate) fn linear_draft_changed(&mut self) {
        self.issues.draft = self.issues.draft.wrapping_add(1);
    }

    /// Changes one field optimistically; a refusal restores the detail.
    pub(crate) fn update_linear_issue(&mut self, patch: IssuePatch, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io), Some(detail), Some(account)) = (
            &self.environments.own.client,
            &self.io,
            self.issues.detail.clone(),
            self.issues.selected_account(),
        ) else {
            return;
        };
        let issue = match &detail.issue.key {
            TrackerKey::Linear { issue, .. } => issue.clone(),
            TrackerKey::Kaneo { .. } => LinearIssueId::new(&detail.issue.url),
            TrackerKey::Github { .. } | TrackerKey::Gitlab { .. } => return,
        };
        let previous = detail;
        self.issues.edit_request = self.issues.edit_request.wrapping_add(1);
        let request = self.issues.edit_request;
        self.issues.failure = None;
        apply_optimistic_edit(&mut self.issues, account, &patch);
        let asked = io.run({
            let client = client.clone();
            async move {
                let issue =
                    if let ensemblr_core::integrations::TrackerAccountRef::Kaneo(id) = account {
                        LinearIssueId::new(
                            client
                                .resolve_kaneo_link(id, issue.to_string())
                                .await?
                                .as_str(),
                        )
                    } else {
                        issue
                    };
                client.linear_update_issue(account, issue, patch).await
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                app.answer_linear_edit(request, previous, answer, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Linear's answer to edit `request`, made on `previous`. A later edit,
    /// or another issue, has moved on and it is dropped. The Save it
    /// carried closes the editor only if the draft is still the one it
    /// sent: what was typed meanwhile stays in the fields, now set against
    /// the saved issue, for the next Save.
    pub(crate) fn answer_linear_edit(
        &mut self,
        request: u64,
        previous: IssueDetail,
        answer: Result<IssueDetail, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.issues.edit_request != request
            || self
                .issues
                .detail
                .as_ref()
                .is_none_or(|detail| detail.issue.key != previous.issue.key)
        {
            return;
        }
        let saving = self
            .issues
            .saving
            .filter(|saving| saving.request == request);
        if saving.is_some() {
            self.issues.saving = None;
        }
        match answer {
            Ok(detail) => {
                if saving.is_some_and(|saving| saving.draft == self.issues.draft) {
                    self.issues.editing = false;
                }
                self.issues.failure = None;
                self.issues.detail = Some(detail.clone());
                let request = self.issues.detail_request;
                self.load_issue_assets(&detail, request, true, cx);
                self.load_issue_metadata_of(&detail, cx);
            }
            Err(error) => {
                self.issues.detail = Some(previous);
                self.issues.failure = Some(failures::of(&error).clone());
            }
        }
        cx.notify();
    }

    /// Files a notice where it belongs: a tracker's on the Issues view and in
    /// its own settings section; a Workspace's Secrets notice in that
    /// Workspace, never on the Issues view.
    ///
    /// # Arguments
    ///
    /// * `workspace` - The Workspace a Secrets notice is about.
    /// * `notice` - What the daemon said.
    pub(crate) fn take_integrations_notice(
        &mut self,
        workspace: Option<WorkspaceId>,
        notice: &IntegrationsNotice,
    ) {
        let text = integrations::notice(notice);
        if integrations::about_kaneo(notice) {
            self.issues.kaneo_notice = Some(text);
        } else if !integrations::about_secrets(notice) {
            self.issues.notice = Some(text);
        } else if let Some(workspace) = workspace {
            let key = self.key(workspace);
            if !self.secrets_dismissed.contains(&key) {
                self.secrets_notices.insert(key, text);
            }
        } else {
            tracing::info!(%notice, "a Secrets notice for no Workspace");
        }
    }

    /// What went wrong with `workspace`'s Secrets at its last launch.
    pub(crate) fn secrets_notice(&self, workspace: WorkspaceId) -> Option<&str> {
        self.secrets_notices
            .get(&self.key(workspace))
            .map(String::as_str)
    }

    /// Hides `workspace`'s Secrets notice, and every later one there, until
    /// the app starts again.
    pub(crate) fn dismiss_secrets_notice(&mut self, workspace: WorkspaceId) {
        let key = self.key(workspace);
        self.secrets_dismissed.insert(key);
        self.secrets_notices.remove(&key);
    }
}

/// Returns unique image URLs from `detail`’s description and comments.
fn asset_urls(detail: &IssueDetail) -> Vec<String> {
    let texts = detail
        .description
        .iter()
        .map(String::as_str)
        .chain(detail.comments.iter().map(|comment| comment.body.as_str()));
    texts
        .flat_map(asset_urls_in)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Returns image URLs discovered in `text`; the daemon authorizes their origins.
fn asset_urls_in(text: &str) -> impl Iterator<Item = String> + '_ {
    use markdown::mdast::Node;
    let root = match markdown::to_mdast(text, &markdown::ParseOptions::gfm()) {
        Ok(root) => root,
        Err(error) => {
            tracing::warn!(%error, "issue Markdown image targets could not be read");
            return Vec::new().into_iter();
        }
    };
    let mut pending = vec![&root];
    let mut nodes = Vec::new();
    while let Some(node) = pending.pop() {
        nodes.push(node);
        pending.extend(node.children().into_iter().flatten().rev());
    }
    nodes
        .iter()
        .filter_map(|node| {
            let target = match node {
                Node::Image(image) => Some(image.url.as_str()),
                Node::ImageReference(image) => nodes.iter().find_map(|node| match node {
                    Node::Definition(definition)
                        if definition
                            .identifier
                            .eq_ignore_ascii_case(&image.identifier) =>
                    {
                        Some(definition.url.as_str())
                    }
                    _ => None,
                }),
                _ => None,
            }?;
            url::Url::parse(target)
                .ok()
                .filter(|url| matches!(url.scheme(), "http" | "https"))
                .map(|_| target.to_owned())
        })
        .collect::<Vec<_>>()
        .into_iter()
}

mod refresh;

/// Reads `reference` through `account` with `client`, resolving Kaneo links before detail lookup.
/// # Errors
/// Returns connection, scoped resolution or detail failures.
async fn read_issue(
    client: &Client,
    account: Option<IssueAccountId>,
    reference: &str,
) -> Result<IssueDetail, ClientError> {
    let opaque = match account {
        Some(ensemblr_core::integrations::TrackerAccountRef::Kaneo(id))
            if reference.starts_with("http") =>
        {
            Some(client.resolve_kaneo_link(id, reference.to_owned()).await?)
        }
        _ => None,
    };
    client
        .linear_issue(account, opaque.as_ref().map_or(reference, |id| id.as_str()))
        .await
}

#[cfg(test)]
mod notice_tests;
#[cfg(test)]
mod refresh_tests;
#[cfg(test)]
mod save_tests;

#[cfg(test)]
mod tests {
    use super::asset_urls_in;

    /// Verifies image discovery accepts both trackers’ authenticated origins.
    #[test]
    fn tracker_image_urls_are_picked_from_markdown() {
        assert_eq!(
            asset_urls_in(
                "![graph](https://uploads.linear.app/example/graph.png) \
                 ![Kaneo](https://kaneo.example/api/asset/id)"
            )
            .collect::<Vec<_>>(),
            [
                "https://uploads.linear.app/example/graph.png",
                "https://kaneo.example/api/asset/id"
            ]
        );
        assert_eq!(
            asset_urls_in("[link](https://example.test/a) https://example.test/b <img src=\"https://example.test/c\"> `![code](https://example.test/d)`").collect::<Vec<_>>(),
            [] as [&str; 0]
        );
        assert_eq!(
            asset_urls_in(
                "![image][pic]

[pic]: https://kaneo.example/api/asset/ref"
            )
            .collect::<Vec<_>>(),
            ["https://kaneo.example/api/asset/ref"]
        );
    }
}

/// Replaces `account`’s organization record in `model` when integrations are loaded.
pub(super) fn upsert_account(model: &mut IssuesModel, account: LinearAccountInfo) {
    let Some(info) = &mut model.info else {
        return;
    };
    info.linear
        .retain(|current| current.organization != account.organization);
    info.linear.push(account);
}

#[derive(Debug)]
enum IntegrationFeed {
    Info(IntegrationsInfo),
    /// Linear's cache changed; these issues were written through Ensemblr.
    LinearChanged(Vec<LinearIssueId>),
    Notice {
        workspace: Option<WorkspaceId>,
        notice: IntegrationsNotice,
    },
}

/// Follows the integrations feed on the I/O runtime, handing each change
/// and notice to `sender`, until the feed ends or nobody listens.
async fn pump(client: Client, sender: UnboundedSender<IntegrationFeed>) {
    let Ok(mut feed) = client.subscribe_integrations().await else {
        return;
    };
    if sender
        .send(IntegrationFeed::Info(feed.info().clone()))
        .is_err()
    {
        return;
    }
    loop {
        let update = match feed.next().await {
            Ok(IntegrationsEvent::Changed(info) | IntegrationsEvent::Resubscribed(info)) => {
                IntegrationFeed::Info(info)
            }
            Ok(IntegrationsEvent::Notice { workspace, notice }) => {
                IntegrationFeed::Notice { workspace, notice }
            }
            Ok(IntegrationsEvent::LinearChanged(written)) => {
                IntegrationFeed::LinearChanged(written)
            }
            Ok(IntegrationsEvent::Disconnected) => continue,
            Err(error) => {
                tracing::warn!(%error, "the integrations feed stopped");
                return;
            }
        };
        if sender.send(update).is_err() {
            return;
        }
    }
}
