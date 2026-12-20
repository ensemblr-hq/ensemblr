//! Tracker accounts and the registry that selects their implementation.

use std::{future::Future, pin::Pin, sync::Arc};

use ensemblr_core::integrations::{IssueCapabilities, TrackerAccountRef};
use ensemblr_core::review::merge::LinkedIssue;
use ensemblr_core::setup::CheckProblem;
use ensemblr_core::{SessionId, Tracker};
use ensemblr_policy::brief::BriefFacts;
use ensemblr_protocol::{Failure, IssueComment, IssueScope, SourceFreshness, TrackerFilter};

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
    /// Its stable local spelling for control replies.
    pub(crate) local_id: String,
    /// Its organization.
    pub(crate) owner: ensemblr_core::integrations::IssueOwner,
    /// The signed-in person.
    pub(crate) viewer: ensemblr_core::integrations::Person,
    /// Whether this account requires reconnection.
    pub(crate) state: ensemblr_protocol::TrackerAccountState,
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
    pub(crate) scope: IssueScope,
    /// Whether a control caller needs raw workflow ids.
    pub(crate) control: bool,
}

impl From<TrackerFilter> for IssueFilter {
    /// Converts the legacy Linear `filter` into the neutral read filter.
    fn from(filter: TrackerFilter) -> Self {
        Self {
            account: filter.account,
            container: filter.team,
            scope: filter.scope,
            control: false,
        }
    }
}

/// Merged rows and the accounts a read could not include.
#[derive(Debug)]
pub(crate) struct Merged {
    /// The accounts' issue rows.
    pub(crate) rows: Vec<ensemblr_core::integrations::TrackerIssue>,
    /// Control rows carrying raw workflow ids.
    pub(crate) control_rows: Vec<Issue>,
    /// Notices explaining omitted accounts.
    pub(crate) notices: Vec<ensemblr_protocol::AccountFailure>,
}

/// How much of an issue a caller needs from its account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadDepth {
    /// Resolve identity and list fields without fetching comments.
    Lookup,
    /// Fetch description and paged comments as well.
    Detail,
}

/// The detail DTO, retaining the existing protocol's wire shape.
#[derive(Debug)]
pub(crate) struct IssueDetail {
    pub(crate) wire: Option<ensemblr_protocol::IssueDetail>,
    pub(crate) control: Issue,
}
/// The metadata DTO, retaining the existing protocol's wire shape.
#[derive(Debug)]
pub(crate) struct IssueMetadata {
    pub(crate) wire: Option<ensemblr_protocol::IssueMetadata>,
    pub(crate) control: crate::control::ops::workspace::linear::Metadata,
}

/// An asynchronous Tracker operation, borrowing its inputs until completion.
pub(crate) type Answer<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The operations shared by Tracker accounts, independent of their connect flows.
pub(crate) trait TrackerAccounts: Send + Sync + std::fmt::Debug {
    /// Lists the local accounts in `shared`.
    fn accounts(&self, shared: &Shared) -> Vec<AccountInfo>;
    /// Resolves `issue` in `shared`, refusing ambiguous or unavailable accounts.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef>;
    /// Refreshes `scope` in `shared`, honoring `force`; returns source freshness.
    fn refresh<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        scope: IssueScope,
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
    /// Reads `id` through `account` in `shared` at `depth`; returns the issue or a typed failure.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: Option<TrackerAccountRef>,
        id: &'a str,
        depth: ReadDepth,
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
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "current consumers receive comments with issue detail; the separate operation is part of the frozen account contract"
        )
    )]
    fn comments<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
    ) -> Answer<'a, Result<Vec<IssueComment>, Failure>>;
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
            TrackerAccountRef::Kaneo(_) => &Unavailable,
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
            Tracker::Linear(_) | Tracker::Kaneo(_) => accounts,
            Tracker::Other => Arc::new(AccountCloser),
        }
    }
}

impl TrackerRegistry {
    /// Returns every registered account implementation; takes no input.
    pub(crate) fn implementations() -> [&'static dyn TrackerAccounts; 1] {
        [&super::linear::Implementation]
    }

    /// Reads cached backlog rows in `shared` without network access.
    pub(crate) fn backlog(shared: &Shared) -> Vec<ensemblr_core::integrations::TrackerIssue> {
        super::linear::backlog(shared)
    }

    /// Resolves `issue` in `account` for a Workspace source using `shared`.
    ///
    /// # Errors
    /// Returns the implementation's account or issue lookup failure.
    pub(crate) async fn source(
        shared: &Arc<Shared>,
        account: ensemblr_core::integrations::LinearAccountId,
        issue: &ensemblr_core::integrations::LinearIssueId,
    ) -> Result<super::linear::LinearIssueSource, Failure> {
        super::linear::issue_source(shared, account, issue).await
    }
}

impl TrackerRegistry {
    /// Returns the attachment kind and chip name for `tracker`, or no chip for Other.
    pub(crate) fn link(
        tracker: &Tracker,
    ) -> Option<(ensemblr_core::attachment::AttachmentKind, String)> {
        use ensemblr_core::attachment::AttachmentKind;
        match tracker {
            Tracker::Linear(linked) => {
                Some((AttachmentKind::LinearIssue, linked.identifier.clone()))
            }
            Tracker::Github { number } => Some((AttachmentKind::GithubIssue, format!("#{number}"))),
            Tracker::Gitlab { iid } => Some((AttachmentKind::GitlabIssue, format!("#{iid}"))),
            Tracker::Other | Tracker::Kaneo(_) => None,
        }
    }
}

impl TrackerAccounts for TrackerRegistry {
    /// Lists the local accounts in `shared`.
    fn accounts(&self, shared: &Shared) -> Vec<AccountInfo> {
        super::linear::Implementation.accounts(shared)
    }
    /// Resolves `issue` in `shared`, refusing ambiguous or unavailable accounts.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef> {
        super::linear::Implementation.account_for(shared, issue)
    }
    /// Refreshes `scope` in `shared`, honoring `force`; returns source freshness.
    fn refresh<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        scope: IssueScope,
        force: bool,
    ) -> Answer<'a, Vec<SourceFreshness>> {
        super::linear::Implementation.refresh(shared, scope, force)
    }
    /// Returns source freshness for `shared` without network access.
    fn freshness(&self, shared: &Shared) -> Vec<SourceFreshness> {
        super::linear::Implementation.freshness(shared)
    }
    /// Reads `filter` in `shared`, optionally refreshing and suppressing notices with `quiet`.
    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        filter: &'a IssueFilter,
        refresh: Option<bool>,
        quiet: bool,
    ) -> Answer<'a, Result<Merged, Failure>> {
        super::linear::Implementation.issues(shared, filter, refresh, quiet)
    }
    /// Reads `id` through `account` in `shared` at `depth`; returns the issue or a typed failure.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: Option<TrackerAccountRef>,
        id: &'a str,
        depth: ReadDepth,
    ) -> Answer<'a, Result<IssueDetail, Failure>> {
        super::linear::Implementation.issue(shared, account, id, depth)
    }
    /// Searches `term` using `filter` in `shared`; returns merged rows and notices or a failure.
    fn search<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        term: &'a str,
        filter: &'a IssueFilter,
    ) -> Answer<'a, Result<Merged, Failure>> {
        super::linear::Implementation.search(shared, term, filter)
    }
    /// Reads metadata for `account` in `shared`, honoring `force`; returns tables or a failure.
    fn metadata<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        force: bool,
    ) -> Answer<'a, Result<IssueMetadata, Failure>> {
        super::linear::Implementation.metadata(shared, account, force)
    }
    /// Delegates the supplied inputs to the registered account implementation.
    fn comments<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
    ) -> Answer<'a, Result<Vec<IssueComment>, Failure>> {
        super::linear::Implementation.comments(shared, account, id)
    }
    /// Fetches `url` through `account` in `shared`; returns a local asset or a failure.
    fn asset<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        url: &'a str,
    ) -> Answer<'a, Result<std::path::PathBuf, Failure>> {
        super::linear::Implementation.asset(shared, account, url)
    }
    /// Posts `body` to `id` through `account` in `shared`; returns its id or a typed refusal.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        body: &'a str,
    ) -> Answer<'a, Result<String, Trouble>> {
        super::linear::Implementation.comment(shared, account, id, body)
    }
    /// Creates `new` through `account` in `shared`; returns the issue or a typed refusal.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        new: &'a NewIssue,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        super::linear::Implementation.create(shared, account, new)
    }
    /// Applies `change` to `id` through `account` in `shared`; returns the issue or a typed refusal.
    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        super::linear::Implementation.update(shared, account, id, change)
    }
    /// Completes `issue` in `shared`, leaving completed and canceled issues alone.
    fn close_out<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        super::linear::Implementation.close_out(shared, issue)
    }
    /// Builds the directive from `shared`'s cache for `session` and `facts`, appending to `preamble`.
    fn directive(
        &self,
        shared: &Shared,
        session: SessionId,
        facts: &BriefFacts<'_>,
        preamble: Option<String>,
    ) -> Option<String> {
        super::linear::Implementation.directive(shared, session, facts, preamble)
    }
    /// Returns advisory Setup problems from `shared`; never blocks Setup.
    fn check(&self, shared: &Shared) -> Vec<CheckProblem> {
        super::linear::Implementation.check(shared)
    }
    /// Returns the implementation's supported operations and controls.
    fn capabilities(&self) -> IssueCapabilities {
        super::linear::Implementation.capabilities()
    }
}

#[cfg(test)]
impl TrackerAccounts for &'static dyn TrackerAccounts {
    /// Lists the local accounts in `shared`.
    fn accounts(&self, shared: &Shared) -> Vec<AccountInfo> {
        (**self).accounts(shared)
    }
    /// Resolves `issue` in `shared`, refusing ambiguous or unavailable accounts.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef> {
        (**self).account_for(shared, issue)
    }
    /// Refreshes `scope` in `shared`, honoring `force`; returns source freshness.
    fn refresh<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        scope: IssueScope,
        force: bool,
    ) -> Answer<'a, Vec<SourceFreshness>> {
        (**self).refresh(shared, scope, force)
    }
    /// Returns source freshness for `shared` without network access.
    fn freshness(&self, shared: &Shared) -> Vec<SourceFreshness> {
        (**self).freshness(shared)
    }
    /// Reads `filter` in `shared`, optionally refreshing and suppressing notices with `quiet`.
    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        filter: &'a IssueFilter,
        refresh: Option<bool>,
        quiet: bool,
    ) -> Answer<'a, Result<Merged, Failure>> {
        (**self).issues(shared, filter, refresh, quiet)
    }
    /// Reads `id` through `account` in `shared` at `depth`; returns the issue or a typed failure.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: Option<TrackerAccountRef>,
        id: &'a str,
        depth: ReadDepth,
    ) -> Answer<'a, Result<IssueDetail, Failure>> {
        (**self).issue(shared, account, id, depth)
    }
    /// Searches `term` using `filter` in `shared`; returns merged rows and notices or a failure.
    fn search<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        term: &'a str,
        filter: &'a IssueFilter,
    ) -> Answer<'a, Result<Merged, Failure>> {
        (**self).search(shared, term, filter)
    }
    /// Reads metadata for `account` in `shared`, honoring `force`; returns tables or a failure.
    fn metadata<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        force: bool,
    ) -> Answer<'a, Result<IssueMetadata, Failure>> {
        (**self).metadata(shared, account, force)
    }
    /// Delegates the supplied inputs to the registered account implementation.
    fn comments<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
    ) -> Answer<'a, Result<Vec<IssueComment>, Failure>> {
        (**self).comments(shared, account, id)
    }
    /// Fetches `url` through `account` in `shared`; returns a local asset or a failure.
    fn asset<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        url: &'a str,
    ) -> Answer<'a, Result<std::path::PathBuf, Failure>> {
        (**self).asset(shared, account, url)
    }
    /// Posts `body` to `id` through `account` in `shared`; returns its id or a typed refusal.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        body: &'a str,
    ) -> Answer<'a, Result<String, Trouble>> {
        (**self).comment(shared, account, id, body)
    }
    /// Creates `new` through `account` in `shared`; returns the issue or a typed refusal.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        new: &'a NewIssue,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        (**self).create(shared, account, new)
    }
    /// Applies `change` to `id` through `account` in `shared`; returns the issue or a typed refusal.
    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        id: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        (**self).update(shared, account, id, change)
    }
    /// Completes `issue` in `shared`, leaving completed and canceled issues alone.
    fn close_out<'a>(&'a self, shared: &'a Arc<Shared>, issue: &'a LinkedIssue) -> Closing<'a> {
        (**self).close_out(shared, issue)
    }
    /// Builds the directive from `shared`'s cache for `session` and `facts`, appending to `preamble`.
    fn directive(
        &self,
        shared: &Shared,
        session: SessionId,
        facts: &BriefFacts<'_>,
        preamble: Option<String>,
    ) -> Option<String> {
        (**self).directive(shared, session, facts, preamble)
    }
    /// Returns advisory Setup problems from `shared`; never blocks Setup.
    fn check(&self, shared: &Shared) -> Vec<CheckProblem> {
        (**self).check(shared)
    }
    /// Returns the implementation's supported operations and controls.
    fn capabilities(&self) -> IssueCapabilities {
        (**self).capabilities()
    }
}

/// Refuses calls until the Kaneo implementation is installed.
#[derive(Debug)]
struct Unavailable;

impl TrackerAccounts for Unavailable {
    /// Lists the local accounts in `shared`.
    fn accounts(&self, _shared: &Shared) -> Vec<AccountInfo> {
        Vec::new()
    }
    /// Resolves `issue` in `shared`, refusing ambiguous or unavailable accounts.
    fn account_for(&self, _shared: &Shared, _issue: &Tracker) -> Option<TrackerAccountRef> {
        None
    }
    /// Refreshes `scope` in `shared`, honoring `force`; returns source freshness.
    fn refresh<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _scope: IssueScope,
        _force: bool,
    ) -> Answer<'a, Vec<SourceFreshness>> {
        Box::pin(async { Vec::new() })
    }
    /// Returns source freshness for `shared` without network access.
    fn freshness(&self, _shared: &Shared) -> Vec<SourceFreshness> {
        Vec::new()
    }
    /// Reads `filter` in `shared`, optionally refreshing and suppressing notices with `quiet`.
    fn issues<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _filter: &'a IssueFilter,
        _refresh: Option<bool>,
        _quiet: bool,
    ) -> Answer<'a, Result<Merged, Failure>> {
        Box::pin(async { Err(Failure::Unsupported) })
    }
    /// Reads `id` through `account` in `shared` at `depth`; returns the issue or a typed failure.
    fn issue<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: Option<TrackerAccountRef>,
        _id: &'a str,
        _depth: ReadDepth,
    ) -> Answer<'a, Result<IssueDetail, Failure>> {
        Box::pin(async { Err(Failure::Unsupported) })
    }
    /// Searches `term` using `filter` in `shared`; returns merged rows and notices or a failure.
    fn search<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _term: &'a str,
        _filter: &'a IssueFilter,
    ) -> Answer<'a, Result<Merged, Failure>> {
        Box::pin(async { Err(Failure::Unsupported) })
    }
    /// Reads metadata for `account` in `shared`, honoring `force`; returns tables or a failure.
    fn metadata<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: TrackerAccountRef,
        _force: bool,
    ) -> Answer<'a, Result<IssueMetadata, Failure>> {
        Box::pin(async { Err(Failure::Unsupported) })
    }
    /// Refuses comments for the supplied account and issue in shared state.
    ///
    /// # Errors
    /// Always returns Unsupported because this account has no implementation.
    fn comments<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: TrackerAccountRef,
        _id: &'a str,
    ) -> Answer<'a, Result<Vec<IssueComment>, Failure>> {
        Box::pin(async { Err(Failure::Unsupported) })
    }
    /// Fetches `url` through `account` in `shared`; returns a local asset or a failure.
    fn asset<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: TrackerAccountRef,
        _url: &'a str,
    ) -> Answer<'a, Result<std::path::PathBuf, Failure>> {
        Box::pin(async { Err(Failure::Unsupported) })
    }
    /// Posts `body` to `id` through `account` in `shared`; returns its id or a typed refusal.
    fn comment<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: TrackerAccountRef,
        _id: &'a str,
        _body: &'a str,
    ) -> Answer<'a, Result<String, Trouble>> {
        Box::pin(async { Err(Trouble::NotConnected) })
    }
    /// Creates `new` through `account` in `shared`; returns the issue or a typed refusal.
    fn create<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: TrackerAccountRef,
        _new: &'a NewIssue,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async { Err(Trouble::NotConnected) })
    }
    /// Applies `change` to `id` through `account` in `shared`; returns the issue or a typed refusal.
    fn update<'a>(
        &'a self,
        _shared: &'a Arc<Shared>,
        _account: TrackerAccountRef,
        _id: &'a str,
        _change: &'a Change,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async { Err(Trouble::NotConnected) })
    }
    /// Returns Failed for any supplied `issue` and `shared` state without changing the issue.
    fn close_out<'a>(&'a self, _shared: &'a Arc<Shared>, _issue: &'a LinkedIssue) -> Closing<'a> {
        Box::pin(async { ensemblr_core::review::merge::IssueCloseOut::Failed })
    }
    /// Returns `preamble` unchanged, ignoring `shared`, `session` and `facts` for this account.
    fn directive(
        &self,
        _shared: &Shared,
        _session: SessionId,
        _facts: &BriefFacts<'_>,
        preamble: Option<String>,
    ) -> Option<String> {
        preamble
    }
    /// Returns advisory Setup problems from `shared`; never blocks Setup.
    fn check(&self, _shared: &Shared) -> Vec<CheckProblem> {
        Vec::new()
    }
    /// Returns the implementation's supported operations and controls.
    fn capabilities(&self) -> IssueCapabilities {
        IssueCapabilities::default()
    }
}
