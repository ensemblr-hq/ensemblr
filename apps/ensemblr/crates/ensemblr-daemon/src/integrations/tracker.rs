//! Tracker accounts and the registry that selects their implementation.

use std::{future::Future, pin::Pin, sync::Arc};

use ensemblr_core::integrations::{IssueCapabilities, TrackerAccountRef};
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::setup::CheckProblem;
use ensemblr_core::{SessionId, Tracker};
use ensemblr_policy::brief::BriefFacts;
use ensemblr_protocol::{Failure, LinearComment, LinearFilter, LinearScope, SourceFreshness};

use crate::control::ops::workspace::linear::{Change, Issue, NewIssue, Trouble};
use crate::review::merge::Closing;
use crate::shared::Shared;

/// A local Tracker account and the controls its implementation supports.
#[derive(Debug, Clone)]
#[expect(
    dead_code,
    reason = "the following phase-29 consumer slice reads the neutral account fields"
)]
pub(crate) struct AccountInfo {
    /// Its local reference.
    pub(crate) account: TrackerAccountRef,
    /// Its organization.
    pub(crate) owner: ensemblr_core::integrations::IssueOwner,
    /// The signed-in person.
    pub(crate) viewer: ensemblr_core::integrations::Person,
    /// Whether this account requires reconnection.
    pub(crate) state: ensemblr_protocol::LinearAccountState,
    /// Its supported operations and controls.
    pub(crate) capabilities: IssueCapabilities,
}

/// The account, numbering container and cached scope a merged read selects.
#[derive(Debug, Clone, Default)]
pub(crate) struct IssueFilter {
    /// One local account, or every account.
    pub(crate) account: Option<TrackerAccountRef>,
    /// One numbering container's opaque id.
    pub(crate) container: Option<String>,
    /// Which cached set to read.
    pub(crate) scope: LinearScope,
}

impl From<LinearFilter> for IssueFilter {
    /// Converts the legacy Linear `filter` into the neutral read filter.
    fn from(filter: LinearFilter) -> Self {
        Self {
            account: filter.account.map(TrackerAccountRef::Linear),
            container: filter.team.map(|team| team.to_string()),
            scope: filter.scope,
        }
    }
}

/// Merged rows and the accounts a read could not include.
#[derive(Debug)]
pub(crate) struct Merged {
    /// The accounts' issue rows.
    pub(crate) rows: Vec<ensemblr_core::integrations::TrackerIssue>,
    /// Notices explaining omitted accounts.
    pub(crate) notices: Vec<ensemblr_protocol::AccountFailure>,
}

/// The detail DTO, retaining the existing protocol's wire shape.
pub(crate) type IssueDetail = ensemblr_protocol::LinearIssueDetail;
/// The metadata DTO, retaining the existing protocol's wire shape.
pub(crate) type IssueMetadata = ensemblr_protocol::LinearMetadata;

/// An asynchronous Tracker operation, borrowing its inputs until completion.
pub(crate) type Answer<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The operations shared by Tracker accounts, independent of their connect flows.
#[expect(
    dead_code,
    reason = "the following phase-29 consumer slice wires the remaining frozen seam methods"
)]
pub(crate) trait TrackerAccounts: Send + Sync + std::fmt::Debug {
    /// Lists the local accounts in `shared`.
    fn accounts(&self, shared: &Shared) -> Vec<AccountInfo>;
    /// Resolves `issue` in `shared`, refusing ambiguous or unavailable accounts.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef>;
    /// Refreshes `scope` in `shared`, honoring `force`; returns source freshness.
    fn refresh<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        scope: LinearScope,
        force: bool,
    ) -> Answer<'a, Vec<SourceFreshness>>;
    /// Returns source freshness for `shared` without network access.
    fn freshness(&self, shared: &Shared) -> Vec<SourceFreshness>;
    /// Reads `filter` in `shared`, optionally refreshing and suppressing notices with `quiet`.
    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        filter: &'a IssueFilter,
        refresh: Option<bool>,
        quiet: bool,
    ) -> Answer<'a, Result<Merged, Failure>>;
    /// Reads `id` through `account` in `shared`; returns the issue or a typed failure.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: Option<TrackerAccountRef>,
        id: &'a str,
    ) -> Answer<'a, Result<IssueDetail, Failure>>;
    /// Searches `term` using `filter` in `shared`; returns merged rows and notices or a failure.
    fn search<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        term: &'a str,
        filter: &'a IssueFilter,
    ) -> Answer<'a, Result<Merged, Failure>>;
    /// Reads metadata for `account` in `shared`, honoring `force`; returns tables or a failure.
    fn metadata<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        force: bool,
    ) -> Answer<'a, Result<IssueMetadata, Failure>>;
    /// Reads paged comments for `id` through `account` in `shared`; returns comments or a failure.
    fn comments<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
    ) -> Answer<'a, Result<Vec<LinearComment>, Failure>>;
    /// Fetches `url` through `account` in `shared`; returns a local asset or a failure.
    fn asset<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        url: &'a str,
    ) -> Answer<'a, Result<std::path::PathBuf, Failure>>;
    /// Posts `body` to `id` through `account` in `shared`; returns its id or a typed refusal.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        body: &'a str,
    ) -> Answer<'a, Result<String, Trouble>>;
    /// Creates `new` through `account` in `shared`; returns the issue or a typed refusal.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        new: &'a NewIssue,
    ) -> Answer<'a, Result<Issue, Trouble>>;
    /// Applies `change` to `id` through `account` in `shared`; returns the issue or a typed refusal.
    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Result<Issue, Trouble>>;
    /// Completes `issue` in `shared`, leaving completed and canceled issues alone.
    fn close_out<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a>;
    /// Builds the directive from `shared`'s cache for `session` and `facts`, appending to `preamble`.
    fn directive(
        &self,
        shared: &Shared,
        session: SessionId,
        facts: &BriefFacts<'_>,
        preamble: Option<String>,
    ) -> Option<String>;
    /// Returns advisory Setup problems from `shared`; never blocks Setup.
    fn check(&self, shared: &Shared) -> Vec<CheckProblem>;
    /// Returns the implementation's supported operations and controls.
    fn capabilities(&self) -> IssueCapabilities;
}

/// The one registry of Tracker account implementations.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TrackerRegistry;

impl TrackerRegistry {
    /// Selects the implementation for local `account`.
    pub(crate) fn account(account: TrackerAccountRef) -> &'static dyn TrackerAccounts {
        match account {
            TrackerAccountRef::Linear(_) => &super::linear::Implementation,
        }
    }

    /// Selects the implementation for `tracker`; forge issues and Other have no accounts.
    pub(crate) fn tracker(tracker: &Tracker) -> Option<&'static dyn TrackerAccounts> {
        match tracker {
            Tracker::Linear(_) => Some(&super::linear::Implementation),
            _ => None,
        }
    }
}

/// Routes a linked issue's close-out through its registered Tracker implementation.
#[derive(Debug)]
pub(crate) struct AccountCloser;

impl crate::review::merge::LinkedIssueCloser for AccountCloser {
    /// Completes `issue` using `shared`; unregistered trackers preserve the former failure outcome without I/O.
    fn complete<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        match TrackerRegistry::tracker(&issue.tracker) {
            Some(implementation) => implementation.close_out(shared, issue),
            None => Box::pin(async { ensemblr_core::review::merge::IssueCloseOut::Failed }),
        }
    }
}

impl TrackerRegistry {
    /// Selects the closer for `tracker` from the supplied forge and account ports.
    pub(crate) fn closer(
        tracker: &Tracker,
        github: Arc<dyn crate::review::merge::LinkedIssueCloser>,
        gitlab: Arc<dyn crate::review::merge::LinkedIssueCloser>,
        accounts: Arc<dyn crate::review::merge::LinkedIssueCloser>,
    ) -> Arc<dyn crate::review::merge::LinkedIssueCloser> {
        match tracker {
            Tracker::Github { .. } => github,
            Tracker::Gitlab { .. } => gitlab,
            Tracker::Linear(_) => accounts,
            Tracker::Other => Arc::new(AccountCloser),
        }
    }
}
