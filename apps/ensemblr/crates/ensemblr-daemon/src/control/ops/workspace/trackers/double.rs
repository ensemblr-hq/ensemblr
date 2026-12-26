//! An in-memory Linear for the tests: accounts, each with its teams,
//! states and issues, and every write it was asked for.

use std::future::ready;
use std::sync::{Arc, Mutex};

use super::{Answer, Change, Issue, Metadata, NewIssue, Team, Trouble, WorkflowState};
use crate::integrations::trackers::ready::{Ask, Ready};
use crate::shared::Shared;
use crate::state::lock;

/// One account's Linear.
#[derive(Debug, Clone, Default)]
pub(crate) struct Account {
    pub(crate) id: String,
    pub(crate) metadata: Metadata,
    pub(crate) issues: Vec<Issue>,
}

/// The double.
#[derive(Debug, Default)]
pub(crate) struct Double {
    pub(crate) accounts: Vec<Account>,
    /// Whether issue reads simulate an unavailable provider.
    pub(crate) issue_failure: bool,
    /// Whether accounts represent Kaneo organizations.
    pub(crate) kaneo: bool,
    /// What was written: `(op, account, issue or team)`.
    pub(crate) writes: Mutex<Vec<(String, String, String)>>,
}

impl Double {
    /// An account `id` with team `team` and its five usual states, and the
    /// issues `issues` (keys) in it, each in Todo.
    pub(crate) fn account(id: &str, team: &str, issues: &[&str]) -> Account {
        let state = |name: &str, kind: Option<&str>| WorkflowState {
            id: format!("{team}-{}", name.to_lowercase().replace(' ', "-")),
            name: name.to_owned(),
            kind: kind.map(str::to_owned),
            team_id: team.to_owned(),
        };
        Account {
            id: id.to_owned(),
            metadata: Metadata {
                states: vec![
                    state("Backlog", Some("backlog")),
                    state("Todo", Some("unstarted")),
                    state("In Progress", Some("started")),
                    state("In Review", Some("started")),
                    state("Done", Some("completed")),
                    state("Canceled", Some("canceled")),
                    state("Mystery", None),
                ],
                teams: vec![Team {
                    id: team.to_owned(),
                    key: None,
                    name: team.to_uppercase(),
                }],
                viewer: Some(format!("{id}-me")),
                ..Metadata::default()
            },
            issues: issues
                .iter()
                .map(|key| Issue {
                    id: format!("{id}-{key}"),
                    identifier: (*key).to_owned(),
                    title: format!("Work on {key}"),
                    team_id: team.to_owned(),
                    state_id: format!("{team}-todo"),
                    state: Some("Todo".to_owned()),
                    account_id: id.to_owned(),
                    description: Some("What it is.".to_owned()),
                    ..Issue::default()
                })
                .collect(),
        }
    }

    /// Finds `account` in this double and returns its record.
    /// # Errors
    /// Returns `NotConnected` for an unknown account.
    fn of(&self, account: &str) -> Result<&Account, Trouble> {
        self.accounts
            .iter()
            .find(|held| held.id == account)
            .ok_or(Trouble::NotConnected)
    }

    /// Records `op`, `account` and `what` in this double’s write history.
    fn wrote(&self, op: &str, account: &str, what: &str) {
        lock(&self.writes).push((op.to_owned(), account.to_owned(), what.to_owned()));
    }
}

impl Double {
    /// Returns issues for `account` matching optional `query` and `team`.
    /// # Errors
    /// Returns `NotConnected` for an unknown account.
    fn issues_of(
        &self,
        account: &str,
        query: Option<&str>,
        team: Option<&str>,
    ) -> Result<Vec<Issue>, Trouble> {
        Ok(self
            .of(account)?
            .issues
            .iter()
            .filter(|issue| team.is_none_or(|team| issue.team_id == team))
            .filter(|issue| query.is_none_or(|query| issue.title.contains(query)))
            .cloned()
            .collect())
    }

    /// Returns the issue matching `issue` in `account`, if present.
    /// # Errors
    /// Returns `NotConnected` for an unknown account.
    fn issue_of(&self, account: &str, issue: &str) -> Result<Option<Issue>, Trouble> {
        Ok(self
            .of(account)?
            .issues
            .iter()
            .find(|held| held.id == issue || held.identifier == issue)
            .cloned())
    }

    /// Applies `change` to `issue` in `account` and returns its copy.
    /// # Errors
    /// Returns `NotConnected` or `NotFound` for missing records.
    fn updated(&self, account: &str, issue: &str, change: &Change) -> Result<Issue, Trouble> {
        self.wrote("update", account, issue);
        let mut updated = self.issue_of(account, issue)?.ok_or(Trouble::NotFound)?;
        if let Some(state) = &change.state_id {
            updated.state_id.clone_from(state);
        }
        Ok(updated)
    }
}

impl Double {
    /// Records a comment with `_body` on `issue` for `account` in `_shared`; returns its id.
    fn control_comment<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        account: &'a str,
        issue: &'a str,
        _body: &'a str,
    ) -> Answer<'a, String> {
        self.wrote("comment", account, issue);
        Box::pin(ready(Ok(format!("comment-on-{issue}"))))
    }

    /// Records `new` for `account` in `_shared`; returns the created issue.
    fn control_create<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        account: &'a str,
        new: &'a NewIssue,
    ) -> Answer<'a, Issue> {
        self.wrote("create", account, &new.team_id);
        Box::pin(ready(Ok(Issue {
            id: "new".to_owned(),
            identifier: "NEW-1".to_owned(),
            title: new.title.clone(),
            team_id: new.team_id.clone(),
            account_id: account.to_owned(),
            ..Issue::default()
        })))
    }

    /// Applies `change` to `issue` for `account` in `_shared`; returns the updated issue or trouble.
    fn control_update<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        account: &'a str,
        issue: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Issue> {
        Box::pin(ready(self.updated(account, issue, change)))
    }
}

use crate::integrations::tracker::{
    self, AccountInfo, IssueDetail, IssueFilter, IssueMetadata, Merged, TrackerAccounts,
};
use ensemblr_core::integrations::{IssueOwner, Person, TrackerAccountRef};
use ensemblr_core::{SessionId, Tracker};
use ensemblr_policy::brief::BriefFacts;
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IssueComment as LinearComment, IssueScope, SourceFreshness,
    TrackerAccountState,
};

impl Double {
    /// Maps the zero-based account `index` to a stable test-only reference.
    fn reference(&self, index: usize) -> TrackerAccountRef {
        if self.kaneo {
            return TrackerAccountRef::Kaneo(
                format!("00000000-0000-0000-0000-{:012x}", index + 1)
                    .parse()
                    .unwrap(),
            );
        }
        TrackerAccountRef::Linear(
            format!("00000000-0000-0000-0000-{:012x}", index + 1)
                .parse()
                .unwrap(),
        )
    }
    /// Finds the legacy local spelling for `account`.
    ///
    /// # Errors
    /// Returns `NotConnected` for a reference outside this double.
    fn local(&self, account: TrackerAccountRef) -> Result<&str, Trouble> {
        self.accounts
            .iter()
            .enumerate()
            .find(|(i, _)| self.reference(*i) == account)
            .map(|(_, a)| a.id.as_str())
            .ok_or(Trouble::NotConnected)
    }
}

impl TrackerAccounts for Double {
    /// The double has no ready issues for issue pickup.
    fn ready<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _ask: &'a Ask<'a>,
    ) -> tracker::Answer<'a, Ready> {
        Box::pin(ready(Ready::default()))
    }
    /// Lists the double's accounts from `_shared`, returning their stable local references.
    fn accounts(&self, _shared: &Shared) -> Vec<AccountInfo> {
        self.accounts
            .iter()
            .enumerate()
            .map(|(i, a)| AccountInfo {
                account: self.reference(i),
                local_id: a.id.clone(),
                owner: IssueOwner {
                    id: a.id.clone(),
                    name: a.id.clone(),
                },
                viewer: Person {
                    id: a.metadata.viewer.clone().unwrap_or_default(),
                    name: String::new(),
                },
                state: TrackerAccountState::Connected,
                capabilities: tracker::TrackerRegistry.capabilities(),
            })
            .collect()
    }
    /// Resolves `issue` in `shared` only when its organization names one account.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef> {
        let Tracker::Linear(reference) = issue else {
            return None;
        };
        let mut accounts = <Self as TrackerAccounts>::accounts(self, shared)
            .into_iter()
            .filter(|a| a.owner.id == reference.organization.as_str());
        let first = accounts.next()?;
        accounts.next().is_none().then_some(first.account)
    }
    /// Returns no network freshness for `_shared`, `_scope` and `_force`.
    fn refresh<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _scope: IssueScope,
        _force: bool,
    ) -> tracker::Answer<'a, Vec<SourceFreshness>> {
        Box::pin(ready(Vec::new()))
    }
    /// Returns the double's empty freshness list for `_shared`.
    fn freshness(&self, _shared: &Shared) -> Vec<SourceFreshness> {
        Vec::new()
    }
    /// Reads `filter` in `shared`, honoring `_refresh` and `_quiet` without network access.
    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        filter: &'a IssueFilter,
        _refresh: Option<bool>,
        _quiet: bool,
    ) -> tracker::Answer<'a, Result<Merged, Failure>> {
        Box::pin(async move {
            let mut rows = Vec::new();
            for a in <Self as TrackerAccounts>::accounts(self, shared)
                .into_iter()
                .filter(|a| filter.account.is_none_or(|id| id == a.account))
            {
                rows.extend(
                    self.issues_of(&a.local_id, None, filter.container.as_deref())
                        .map_err(|_| Failure::Internal)?,
                );
            }
            Ok(Merged {
                rows: Vec::new(),
                control_rows: rows,
                notices: Vec::new(),
            })
        })
    }
    /// Reads `id` through `account` in `shared` at `_depth`; refuses missing and ambiguous issues.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: Option<TrackerAccountRef>,
        id: &'a str,
        _depth: tracker::ReadDepth,
    ) -> tracker::Answer<'a, Result<IssueDetail, Failure>> {
        Box::pin(async move {
            if self.issue_failure {
                return Err(Failure::Integrations(
                    IntegrationsFailure::LinearUnreachable,
                ));
            }

            let mut found = Vec::new();
            for a in <Self as TrackerAccounts>::accounts(self, shared)
                .into_iter()
                .filter(|a| account.is_none_or(|id| id == a.account))
            {
                if let Some(issue) = self
                    .issue_of(&a.local_id, id)
                    .map_err(|_| Failure::Internal)?
                {
                    found.push(issue);
                }
            }
            if found.len() > 1 {
                return Err(Failure::Integrations(
                    IntegrationsFailure::LinearAmbiguousAccount {
                        accounts: Vec::new(),
                    },
                ));
            }
            found
                .pop()
                .map(|control| IssueDetail {
                    wire: None,
                    control,
                })
                .ok_or_else(|| {
                    Failure::Integrations(IntegrationsFailure::LinearNotFound {
                        issue: id.to_owned(),
                    })
                })
        })
    }
    /// Searches `term` using `filter` in `shared`, returning matching rows.
    fn search<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        term: &'a str,
        filter: &'a IssueFilter,
    ) -> tracker::Answer<'a, Result<Merged, Failure>> {
        Box::pin(async move {
            let rows = self.issues(shared, filter, None, true).await?;
            Ok(Merged {
                control_rows: rows
                    .control_rows
                    .into_iter()
                    .filter(|issue| issue.title.contains(term))
                    .collect(),
                ..rows
            })
        })
    }
    /// Reads `account`'s metadata from `_shared`, ignoring `_force`.
    fn metadata<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        _force: bool,
    ) -> tracker::Answer<'a, Result<IssueMetadata, Failure>> {
        Box::pin(async move {
            let id = self.local(account).map_err(|_| Failure::Internal)?;
            Ok(IssueMetadata {
                wire: None,
                control: self.of(id).map_err(|_| Failure::Internal)?.metadata.clone(),
            })
        })
    }
    /// Returns comments for `id` through `account` in `shared`.
    fn comments<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
    ) -> tracker::Answer<'a, Result<Vec<LinearComment>, Failure>> {
        Box::pin(async move {
            Ok(self
                .issue(shared, Some(account), id, tracker::ReadDepth::Detail)
                .await?
                .control
                .comments
                .into_iter()
                .map(|c| LinearComment {
                    id: c.id,
                    body: c.body,
                    author: c.author,
                    created_at: c.created_at,
                })
                .collect())
        })
    }
    /// Refuses asset fetching for `_account` and `_url` in `_shared`.
    fn asset<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: TrackerAccountRef,
        _url: &'a str,
    ) -> tracker::Answer<'a, Result<std::path::PathBuf, Failure>> {
        Box::pin(ready(Err(Failure::Unsupported)))
    }
    /// Posts `body` to `id` through `account` in `shared`, recording the write.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        body: &'a str,
    ) -> tracker::Answer<'a, Result<String, Trouble>> {
        Box::pin(async move {
            self.control_comment(shared, self.local(account)?, id, body)
                .await
        })
    }
    /// Creates `new` through `account` in `shared`, recording the write.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        new: &'a NewIssue,
    ) -> tracker::Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async move { self.control_create(shared, self.local(account)?, new).await })
    }
    /// Applies `change` to `id` through `account` in `shared`, recording the write.
    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        change: &'a Change,
    ) -> tracker::Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async move {
            self.control_update(shared, self.local(account)?, id, change)
                .await
        })
    }
    /// Returns a no-op close outcome for `_issue` in `_shared`.
    fn close_out<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _issue: &'a ensemblr_core::review::merge::LinkedIssue,
    ) -> crate::review::merge::Closing<'a> {
        Box::pin(ready(
            ensemblr_core::review::merge::IssueCloseOut::NoLinkedIssue,
        ))
    }
    /// Preserves `preamble` for `_session` and `_facts` in `_shared`.
    fn directive(
        &self,
        _shared: &Shared,
        _session: SessionId,
        _facts: &BriefFacts<'_>,
        preamble: Option<String>,
    ) -> Option<String> {
        preamble
    }
    /// Returns no Setup problems for `_shared`.
    fn check(&self, _shared: &Shared) -> Vec<ensemblr_core::setup::CheckProblem> {
        Vec::new()
    }
    /// Advertises the supported control capabilities.
    fn capabilities(&self) -> ensemblr_core::integrations::IssueCapabilities {
        tracker::TrackerRegistry.capabilities()
    }
}
