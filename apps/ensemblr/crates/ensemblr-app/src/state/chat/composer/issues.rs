//! The `#` popup's rows. The Backlog, which the app already follows, is
//! the instant answer. When the popup opens, the daemon is asked for the
//! started and unstarted Linear issues of every account and the most
//! recently updated ones in every state (the Issues view's list), the
//! Project's GitHub issues, open and closed, assigned or not, and its pull
//! requests of every state; once the typing after `#` pauses, Linear and
//! GitHub are searched for it too, and an answer to an older query is
//! dropped. The Workspace's own pull request and issue lead the list, and
//! the rest go from Backlog to Canceled, then from draft pull requests to
//! closed ones. A pick attaches the issue or pull request as a chip, a
//! link to its page (`composer::Reference::attachment`).

use std::time::Duration;

use ensemblr_client::integrations::{IssueScope, LinearList, TrackerFilter};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::ProjectId;
use gpui::{App, Context};

use super::{ComposerState, PopupItem};
use crate::model::chat::composer::{self, Found, Own, Sigil};
use crate::model::trackers::{Backlog, Standing};
use crate::state::app::AppState;
use crate::strings::chat::composer as words;
use crate::strings::create_from as lists;

/// How long `#` waits for the typing to stop before it searches. Longer
/// than `@`'s 80 ms: each search goes to Linear and to `gh`, and GitHub
/// limits searches a minute.
const SEARCH_DELAY: Duration = Duration::from_millis(300);

/// The Project whose Backlog the `#` rows read, the Backlog's revision, and
/// why it lists nothing: a change of any of them rebuilds the rows.
type BacklogRead = (Option<ProjectId>, Option<u64>, Option<Standing>);

/// What `ComposerState` keeps for `#`.
#[derive(Debug, Default)]
pub(super) struct IssueLookup {
    /// What the daemon found since the popup opened.
    found: Found,
    /// A source answered at least once, so one is connected.
    answered: bool,
    /// The lists are on their way.
    listing: bool,
    /// The search for what was typed is on its way.
    searching: bool,
    /// The Backlog the rows were last read from.
    backlog: BacklogRead,
}

impl ComposerState {
    /// The `#` rows for `query`: `opening` starts again from the Backlog,
    /// following it again if it had failed, and asks for the lists; a query
    /// typed since searches for it.
    pub(super) fn issue_rows(
        &mut self,
        opening: bool,
        query: &str,
        cx: &mut Context<'_, Self>,
    ) -> Vec<PopupItem> {
        if opening {
            self.lookup.found = Found::default();
            self.lookup.searching = false;
            if let Some(project) = self.project(cx) {
                crate::state::trackers::retry_backlog_of(&self.app.clone(), project, cx);
            }
            self.lookup.backlog = self.backlog_read(cx);
            self.list_issues(cx);
        }
        if !query.trim().is_empty() {
            self.search_issues(query.to_owned(), cx);
        }
        self.issues(query, cx)
    }

    /// Returns what the `#` rows of the composer's Workspace read from the
    /// Backlog in `cx`.
    fn backlog_read(&self, cx: &App) -> BacklogRead {
        let project = self.project(cx);
        let app = self.app.read(cx);
        let revision = project
            .and_then(|project| app.backlog_for(project))
            .map(Backlog::revision);
        let standing = project.map(|project| app.backlog_standing(project));
        (project, revision, standing)
    }

    /// Rebuilds an open `#` popup in `cx` when the Backlog it reads changed:
    /// a first snapshot or a delta that arrived after it opened, or its
    /// Environment going away or coming back. Follows the Backlog again once
    /// that Environment has reconnected.
    pub(super) fn backlog_changed(&mut self, cx: &mut Context<'_, Self>) {
        let open = self
            .popup
            .as_ref()
            .is_some_and(|popup| popup.trigger.sigil == Sigil::Issues);
        if !open {
            return;
        }
        if let Some(project) = self.project(cx) {
            crate::state::trackers::follow_backlog_of(&self.app.clone(), project, cx);
        }
        let read = self.backlog_read(cx);
        if read != self.lookup.backlog {
            self.lookup.backlog = read;
            self.found_issues(None, cx);
        }
    }

    /// The Project of the composer's Workspace.
    fn project(&self, cx: &App) -> Option<ProjectId> {
        self.app
            .read(cx)
            .store()
            .workspace(self.workspace)
            .map(|workspace| workspace.project)
    }

    /// The forge of the composer's Workspace's Project, `None` while the
    /// Project has none or isn't loaded.
    pub(crate) fn project_forge(&self, cx: &App) -> Option<ensemblr_core::forge::Forge> {
        let app = self.app.read(cx);
        app.store()
            .project(self.project(cx)?)?
            .forge
            .as_ref()
            .map(|info| info.forge)
    }

    /// The Workspace's own pull request, from its pill and number, and the
    /// issue it was made from, from its detail while it is loaded.
    fn own(&self, cx: &App) -> Own {
        let app = self.app.read(cx);
        let source = app
            .models
            .get(&app.key(self.workspace))
            .and_then(|model| model.read(cx).detail())
            .map(|detail| &detail.source);
        let forge = self
            .project(cx)
            .and_then(|project| app.store().project(project))
            .and_then(|project| project.forge.as_ref())
            .map(|info| info.forge);
        let pull = app
            .store()
            .workspace(self.workspace)
            .and_then(|workspace| Some((workspace.pr_number?, workspace.pr)))
            .and_then(|(number, pill)| {
                composer::own_pull(number, forge, pill, source, &self.lookup.found.pulls)
            });
        Own {
            pull,
            issue: source.and_then(composer::own_issue),
        }
    }

    /// The rows matching `query`, or one note that says why there are none:
    /// still asking, the Backlog of the Project's Machine not read, none
    /// match, or no tracker to ask. This Machine's Linear accounts count
    /// only for its own Projects.
    fn issues(&self, query: &str, cx: &App) -> Vec<PopupItem> {
        let app = self.app.read(cx);
        let project = self.project(cx);
        let backlog = project.and_then(|project| app.backlog_for(project));
        let rows = composer::references(
            &self.own(cx),
            backlog.map_or(&[][..], Backlog::issues),
            &self.lookup.found,
            project,
            query,
        );
        if !rows.is_empty() {
            return rows.into_iter().map(PopupItem::Reference).collect();
        }
        if self.lookup.listing || self.lookup.searching {
            return vec![PopupItem::Note(words::LISTING_ISSUES)];
        }
        if let Some(held) = project.and_then(|project| backlog_note(app, project)) {
            return vec![held];
        }
        let own = app.environments.own_key();
        let linear = project.is_some_and(|project| app.project_key(project).env == own)
            && app
                .issues()
                .info
                .as_ref()
                .is_some_and(|info| !info.linear.is_empty());
        let connected = linear
            || backlog.is_some_and(|backlog| !backlog.freshness().is_empty())
            || self.lookup.answered;
        let note = if connected {
            words::NO_ISSUES
        } else {
            words::NO_TRACKER
        };
        vec![PopupItem::Note(note)]
    }

    /// Asks the daemon for the issues and pull requests `#` lists before
    /// anything is typed, unless it is asking already. Nothing happens
    /// offline.
    fn list_issues(&mut self, cx: &mut Context<'_, Self>) {
        if self.lookup.listing {
            return;
        }
        let Some(project) = self.project(cx) else {
            return;
        };
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (
            app.client_of_workspace(self.workspace).cloned(),
            app.io().cloned(),
        ) else {
            return;
        };
        self.lookup.listing = true;
        let listing = io.run(async move { listed(&client, project).await });
        cx.spawn(async move |this, cx| {
            let found = listing.await.flatten();
            let _closed = this.update(cx, |this, cx| {
                this.lookup.listing = false;
                this.found_issues(found, cx);
            });
        })
        .detach();
    }

    /// Searches Linear and the Project's GitHub issues and pull requests for
    /// `query` once the typing pauses; an answer to an older query is
    /// dropped, as `@`'s is.
    fn search_issues(&mut self, query: String, cx: &mut Context<'_, Self>) {
        self.searches += 1;
        let generation = self.searches;
        let Some(project) = self.project(cx) else {
            return;
        };
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (
            app.client_of_workspace(self.workspace).cloned(),
            app.io().cloned(),
        ) else {
            return;
        };
        self.lookup.searching = true;
        self.search = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SEARCH_DELAY).await;
            let found = io
                .run(async move { searched(&client, project, query).await })
                .await
                .flatten();
            let _closed = this.update(cx, |this, cx| {
                if this.searches != generation {
                    return;
                }
                this.lookup.searching = false;
                this.found_issues(found, cx);
            });
        }));
    }

    /// The daemon found `found` (`None`: it couldn't be asked, or nothing
    /// answered): it joins what was found before, and an open `#` popup
    /// shows it.
    pub(super) fn found_issues(&mut self, found: Option<Found>, cx: &mut Context<'_, Self>) {
        if let Some(found) = found {
            self.lookup.answered = true;
            self.lookup.found = std::mem::take(&mut self.lookup.found).merged(found);
        }
        let query = self
            .popup
            .as_ref()
            .filter(|popup| popup.trigger.sigil == Sigil::Issues)
            .map(|popup| popup.trigger.query.clone());
        if let Some(query) = query {
            let items = self.issues(&query, cx);
            if let Some(popup) = self.popup.as_mut() {
                // A late answer keeps the row the user moved to, so ↵ picks
                // what is highlighted, not whatever now comes first.
                popup.selected = kept_selection(&popup.items, popup.selected, &items);
                popup.items = items;
            }
        }
        cx.notify();
    }
}

/// Why the Backlog of `project`'s Machine in `app` holds nothing when that
/// isn't for want of issues; `None` when it was read.
fn backlog_note(app: &AppState, project: ProjectId) -> Option<PopupItem> {
    let machine = || app.project_environment_name(project);
    match app.backlog_standing(project) {
        Standing::Ready => None,
        Standing::Loading => Some(PopupItem::HeldBack(lists::issues_loading(&machine()))),
        Standing::Offline => Some(PopupItem::HeldBack(lists::issues_offline(&machine()))),
        Standing::Failed => Some(PopupItem::HeldBack(lists::issues_failed(&machine()))),
    }
}

/// Where the selection lands in `next` after the rows change: on the
/// reference that was selected in `before`, else the first row.
fn kept_selection(before: &[PopupItem], selected: usize, next: &[PopupItem]) -> usize {
    let Some(PopupItem::Reference(was)) = before.get(selected) else {
        return 0;
    };
    next.iter()
        .position(|item| matches!(item, PopupItem::Reference(now) if now.url == was.url))
        .unwrap_or(0)
}

/// What `#` lists before anything is typed: every account's started and
/// unstarted Linear issues and its most recently updated ones in every
/// state, and `project`'s GitHub issues and pull requests of every state.
/// `None` when no source answered.
async fn listed(client: &Client, project: ProjectId) -> Option<Found> {
    let linear = |scope| TrackerFilter {
        account: None,
        team: None,
        scope,
    };
    let (started, unstarted, recent, github, pulls) = tokio::join!(
        client.linear_issues(linear(IssueScope::Started)),
        client.linear_issues(linear(IssueScope::Unstarted)),
        client.linear_issues(linear(IssueScope::Window)),
        client.list_issues(project, String::new()),
        client.list_pull_requests(project, true, String::new()),
    );
    let started = kept(
        started.map(|list: LinearList| list.issues),
        "started Linear issues",
    );
    let unstarted = kept(unstarted.map(|list| list.issues), "unstarted Linear issues");
    let recent = kept(recent.map(|list| list.issues), "recent Linear issues");
    let github = kept(github, "the Project's GitHub issues");
    let pulls = kept(pulls, "the Project's pull requests");
    let answered = started.is_some()
        || unstarted.is_some()
        || recent.is_some()
        || github.is_some()
        || pulls.is_some();
    answered.then(|| Found {
        linear: started
            .into_iter()
            .chain(unstarted)
            .chain(recent)
            .flatten()
            .collect(),
        github: github.unwrap_or_default(),
        pulls: pulls.unwrap_or_default(),
    })
}

/// What Linear's search and the search of the Project's GitHub issues and
/// pull requests, in every state, find for `query`. `None` when none
/// answered.
async fn searched(client: &Client, project: ProjectId, query: String) -> Option<Found> {
    let (linear, github, pulls) = tokio::join!(
        client.linear_search(&query, None, None, false),
        client.list_issues(project, query.clone()),
        client.list_pull_requests(project, true, query.clone()),
    );
    let linear = kept(linear.map(|list| list.issues), "Linear's search");
    let github = kept(github, "the Project's GitHub issues");
    let pulls = kept(pulls, "the Project's pull requests");
    (linear.is_some() || github.is_some() || pulls.is_some()).then(|| Found {
        linear: linear.unwrap_or_default(),
        github: github.unwrap_or_default(),
        pulls: pulls.unwrap_or_default(),
    })
}

/// `answer`'s rows, or `None` when `what` couldn't be read: Linear isn't
/// connected, or `gh` isn't there, which `#` says by listing the rest.
fn kept<T>(answer: Result<T, ClientError>, what: &str) -> Option<T> {
    answer
        .inspect_err(|error| tracing::debug!(%error, what, "`#` couldn't read"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::kept_selection;
    use crate::model::chat::composer::{Reference, ReferenceKind};
    use crate::state::chat::composer::PopupItem;

    fn row(url: &str) -> PopupItem {
        PopupItem::Reference(Reference {
            kind: ReferenceKind::GithubIssue,
            identifier: format!("#{url}"),
            title: url.to_owned(),
            url: url.to_owned(),
            organization: None,
            state: None,
            state_name: String::new(),
        })
    }

    #[test]
    fn a_late_answer_keeps_the_highlighted_row() {
        let before = [row("a"), row("b"), row("c")];
        let next = [row("z"), row("a"), row("b"), row("c")];
        assert_eq!(kept_selection(&before, 2, &next), 3);
    }

    #[test]
    fn a_highlighted_row_the_answer_dropped_falls_back_to_the_first() {
        let before = [row("a"), row("b")];
        assert_eq!(kept_selection(&before, 1, &[row("a"), row("c")]), 0);
        assert_eq!(kept_selection(&[], 0, &[row("a")]), 0);
    }
}
