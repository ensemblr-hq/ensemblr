//! Kaneo's implementation of the unchanged account contract.
use super::super::tracker::{
    AccountInfo, Answer, IssueDetail, IssueFilter, IssueMetadata, Merged, ReadDepth,
    TrackerAccounts,
};
use super::{
    Arc, Failure, Shared, accounts, assets, cache, close_out, comments, directive, ids_and_keys,
    port, problem, projects, reads, sync,
};
use crate::control::ops::workspace::trackers::{Change, Issue, NewIssue, Trouble};
use crate::integrations::closing::{Named, PlanReads, Scope};
use crate::integrations::trackers::ready::{Ask, Ready};
use ensemblr_core::review::closing::Reference;
use ensemblr_core::{
    SessionId, Tracker,
    integrations::{
        IssueCapabilities, IssueLink, IssueOwner, IssueState, KaneoAccountId, KaneoNamed,
        TrackerAccountRef,
    },
    review::merge::LinkedIssue,
    setup::CheckProblem,
};
use ensemblr_policy::brief::BriefFacts;
use ensemblr_protocol::{
    AccountFailure, IssueComment, IssueScope, KaneoAccountState, SourceFreshness, SourceProblem,
    TrackerAccountState, TrackerProblem, TrackerSource,
};

/// The second account implementation in the daemon's registry.
#[derive(Debug)]
pub(crate) struct Implementation;
/// Returns Kaneo's supported controls; label filtering is unavailable.
pub(super) fn capabilities() -> IssueCapabilities {
    IssueCapabilities {
        label_filter: false,
        assignee_filter: true,
        search: true,
        create: true,
        update_state: true,
        container_filter: true,
        update_assignee: true,
        update_priority: true,
        comments: true,
        assets: true,
    }
}
/// Extracts the Kaneo account identity from `account`.
/// # Errors
/// Returns Unsupported for a Linear selector.
fn id(account: TrackerAccountRef) -> Result<KaneoAccountId, Failure> {
    match account {
        TrackerAccountRef::Kaneo(id) => Ok(id),
        TrackerAccountRef::Linear(_) => Err(Failure::Unsupported),
    }
}
/// Resolves an optional `account` from `shared`, refusing ambiguous defaults.
/// # Errors
/// Returns Unsupported for ambiguous accounts or Unauthorized for missing accounts.
fn selected(
    shared: &Shared,
    account: Option<TrackerAccountRef>,
) -> Result<KaneoAccountId, Failure> {
    if let Some(account) = account {
        return id(account);
    }
    match accounts::all(shared).as_slice() {
        [row] => Ok(row.id),
        _ => Err(Failure::InvalidRequest {
            field: "account".into(),
        }),
    }
}
/// Returns the one account in `shared` that reaches `organization` and can be
/// used, or `None` when there is no such account or more than one.
///
/// # Errors
/// Returns Internal when the accounts can't be read, and the spec refusal when
/// none can be used and one's server failed the spec check.
pub(super) fn account_in(
    shared: &Shared,
    organization: &str,
) -> Result<Option<KaneoAccountId>, Failure> {
    let rows = accounts::try_all(shared).map_err(|error| {
        tracing::warn!(%error, "couldn't read Kaneo accounts");
        Failure::Internal
    })?;
    let (ready, unready): (Vec<_>, Vec<_>) = rows
        .into_iter()
        .filter(|a| a.organizations.iter().any(|o| o.id == organization))
        .partition(|a| usable(&a.state));
    match ready.as_slice() {
        [row] => Ok(Some(row.id)),
        [] if unready
            .iter()
            .any(|a| matches!(a.state, KaneoAccountState::SpecRefused { .. })) =>
        {
            Err(problem::shared_failure(TrackerProblem::SpecRefused))
        }
        _ => Ok(None),
    }
}
/// Returns whether `state` permits account selection and cached project reach.
pub(super) fn usable(state: &KaneoAccountState) -> bool {
    matches!(
        state,
        KaneoAccountState::Connected | KaneoAccountState::Unreachable
    )
}
impl TrackerAccounts for Implementation {
    /// Lists the local accounts in `shared` with their neutral identities.
    fn accounts(&self, shared: &Shared) -> Vec<AccountInfo> {
        accounts::all(shared)
            .into_iter()
            .map(|a| AccountInfo {
                account: a.id.into(),
                local_id: TrackerAccountRef::Kaneo(a.id).to_string(),
                owner: IssueOwner {
                    name: a.label(),
                    id: a.address.clone(),
                },
                state: if usable(&a.state) {
                    TrackerAccountState::Connected
                } else {
                    TrackerAccountState::ReconnectRequired
                },
            })
            .collect()
    }
    /// Resolves `issue` to exactly one connected account in `shared`.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef> {
        let Tracker::Kaneo(reference) = issue else {
            return None;
        };
        account_in(shared, reference.organization.as_str())
            .ok()
            .flatten()
            .map(Into::into)
    }
    /// Refreshes accounts in `shared` for `scope`, honoring `force`, and returns freshness.
    fn refresh<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        _scope: IssueScope,
        force: bool,
    ) -> Answer<'a, Vec<SourceFreshness>> {
        Box::pin(async move {
            let asked = sync::mark(shared);
            for a in accounts::all(shared) {
                let _result = sync::refresh_since(shared, a.id, force, asked).await;
            }
            self.freshness(shared)
        })
    }
    /// Returns account health and cached source freshness from `shared`.
    fn freshness(&self, shared: &Shared) -> Vec<SourceFreshness> {
        accounts::all(shared)
            .into_iter()
            .map(|a| {
                let (fetched_at, failure, failure_since) = match cache::source(shared, a.id) {
                    Ok(source) => source,
                    Err(error) => {
                        tracing::warn!(%error,"couldn't read Kaneo freshness");
                        (None, Some(TrackerProblem::Unreachable), None)
                    }
                };
                let failure = match a.state {
                    KaneoAccountState::Connected => failure,
                    ref state => state_problem(state),
                };
                SourceFreshness {
                    source: TrackerSource::Kaneo { account: a.id },
                    fetched_at,
                    refreshing: false,
                    failure: failure.map(|kaneo| SourceProblem::Kaneo { kaneo }),
                    failure_since,
                }
            })
            .collect()
    }
    /// Reads the issues `filter` selects from the Kaneo accounts in `shared`, returning the merged
    /// rows and a notice for each account that failed. When `refresh` is `Some`, each account is
    /// refreshed first, its value saying whether to force it. `quiet` suppresses the
    /// `KaneoNarrowed` notice, while newly omitted accounts are still recorded.
    /// # Errors
    /// Returns selector, cache or interpretation failures.
    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        filter: &'a IssueFilter,
        refresh: Option<bool>,
        quiet: bool,
    ) -> Answer<'a, Result<Merged, Failure>> {
        Box::pin(async move {
            if let Some(account) = filter.account {
                accounts::get(shared, id(account)?)?;
            }
            let mut merged = Merged {
                rows: Vec::new(),
                control_rows: Vec::new(),
                notices: Vec::new(),
            };
            let asked = filter.asked.unwrap_or_else(|| sync::mark(shared));
            for account in accounts::all(shared).into_iter().filter(|a| {
                filter
                    .account
                    .is_none_or(|id| id == TrackerAccountRef::Kaneo(a.id))
            }) {
                let failure = if let Some(force) = refresh {
                    sync::refresh_since(shared, account.id, force, asked)
                        .await
                        .err()
                        .map(|error| problem::code(&error))
                } else {
                    state_problem(&account.state)
                };
                if let Some(problem) = failure {
                    merged.notices.push(AccountFailure {
                        account: account.id.into(),
                        organization_name: account.label(),
                        problem,
                    });
                    if !problem::paced(problem) {
                        continue;
                    }
                }
                let Ok(account) = accounts::get(shared, account.id) else {
                    continue;
                };
                let (tables, tasks) = reads::reachable(shared, &account)?;
                for task in tasks {
                    if filter
                        .container
                        .as_ref()
                        .is_some_and(|id| *id != task.project_id)
                    {
                        continue;
                    }
                    let row = reads::row(&account, &tables, &task)?;
                    if !in_scope(filter.scope, row.state) {
                        continue;
                    }
                    if filter.control {
                        merged
                            .control_rows
                            .push(reads::control(&task, &row, account.id, &tables));
                    } else {
                        merged.rows.push(row);
                    }
                }
            }
            narrowed(shared, filter, &merged.notices, quiet);
            Ok(merged)
        })
    }
    /// Reads `issue` through `account` in `shared` at `depth`.
    /// # Errors
    /// Returns selector or detail read failures.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: Option<TrackerAccountRef>,
        issue: &'a str,
        depth: ReadDepth,
    ) -> Answer<'a, Result<IssueDetail, Failure>> {
        Box::pin(
            async move { reads::detail(shared, selected(shared, account)?, issue, depth).await },
        )
    }
    /// Searches `term` using `filter` in `shared`, returning matching cached rows.
    /// # Errors
    /// Returns refresh or cache failures.
    fn search<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        term: &'a str,
        filter: &'a IssueFilter,
    ) -> Answer<'a, Result<Merged, Failure>> {
        Box::pin(async move {
            let searchable = IssueFilter {
                scope: IssueScope::Window,
                ..filter.clone()
            };
            let merged = self.issues(shared, &searchable, Some(false), true).await?;
            let query = term.to_lowercase();
            Ok(Merged {
                rows: merged
                    .rows
                    .into_iter()
                    .filter(|r| mentions(&r.identifier, &r.title, &query))
                    .collect(),
                control_rows: merged
                    .control_rows
                    .into_iter()
                    .filter(|r| mentions(&r.identifier, &r.title, &query))
                    .collect(),
                notices: merged.notices,
            })
        })
    }
    /// Reads `account` metadata from `shared`, honoring `force`.
    /// # Errors
    /// Returns selector or metadata failures.
    fn metadata<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        force: bool,
    ) -> Answer<'a, Result<IssueMetadata, Failure>> {
        Box::pin(async move { port::metadata(shared, id(account)?, force).await })
    }
    /// Reads comments for `issue` as `account` in `shared`.
    /// # Errors
    /// Returns selector or REST failures.
    fn comments<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        issue: &'a str,
    ) -> Answer<'a, Result<Vec<IssueComment>, Failure>> {
        Box::pin(async move { comments::read(shared, id(account)?, issue).await })
    }
    /// Fetches `url` through `account` in `shared`, returning the private cache path.
    /// # Errors
    /// Returns selector, host refusal or fetch failures.
    fn asset<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        url: &'a str,
    ) -> Answer<'a, Result<std::path::PathBuf, Failure>> {
        Box::pin(async move { assets::fetch(shared, id(account)?, url).await })
    }
    /// Posts `body` to `issue` as `account` in `shared` and returns its id.
    /// # Errors
    /// Returns the control refusal corresponding to selector or REST failures.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        issue: &'a str,
        body: &'a str,
    ) -> Answer<'a, Result<String, Trouble>> {
        Box::pin(async move {
            comments::write(
                shared,
                id(account).map_err(|error| problem::trouble(&error))?,
                issue,
                body,
            )
            .await
            .map_err(|error| problem::trouble(&error))
        })
    }
    /// Creates `new` as `account` in `shared`, returning the control row.
    /// # Errors
    /// Returns the control refusal corresponding to selector or REST failures.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        new: &'a NewIssue,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async move {
            port::create(
                shared,
                id(account).map_err(|error| problem::trouble(&error))?,
                new,
            )
            .await
            .map_err(|error| problem::trouble(&error))
        })
    }
    /// Applies `change` to `issue` as `account` in `shared`, returning the control row.
    /// # Errors
    /// Returns the control refusal corresponding to selector or REST failures.
    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: TrackerAccountRef,
        issue: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Result<Issue, Trouble>> {
        Box::pin(async move {
            port::update(
                shared,
                id(account).map_err(|error| problem::trouble(&error))?,
                issue,
                change,
            )
            .await
            .map_err(|error| problem::trouble(&error))
        })
    }
    /// Returns what `reference` names here, each with whether `scope` takes it.
    fn named<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        reference: &'a Reference,
        scope: &'a Scope,
    ) -> Answer<'a, Result<Vec<Named>, Failure>> {
        Box::pin(super::closing::named(shared, reference, scope))
    }

    /// Completes `issue` in `shared`, leaving final columns alone.
    fn close_out<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        issue: &'a LinkedIssue,
    ) -> crate::review::merge::Closing<'a> {
        Box::pin(close_out::complete(shared, issue))
    }
    /// Completes the further `issue` in `shared` with what the plan read.
    fn finish<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        issue: &'a LinkedIssue,
        reads: &'a PlanReads,
        retry: bool,
    ) -> crate::review::merge::Further<'a> {
        Box::pin(close_out::finish(shared, issue, reads, retry))
    }
    /// Appends linked-issue guidance for `session` in `shared` according to `facts`.
    fn directive(
        &self,
        shared: &Shared,
        session: SessionId,
        facts: &BriefFacts<'_>,
        preamble: Option<String>,
    ) -> Option<String> {
        directive::directive(shared, session, facts, preamble)
    }
    /// Asks every account for the ready tasks of the projects `ask` claims.
    fn ready<'a>(&'a self, shared: &'a Arc<Shared>, ask: &'a Ask<'a>) -> Answer<'a, Ready> {
        Box::pin(super::ready::ready(shared, ask))
    }
    /// Returns advisory Setup problems from `shared`.
    fn check(&self, shared: &Shared) -> Vec<CheckProblem> {
        claim_problems(shared, repository_claims(shared))
    }
    /// Returns Kaneo's supported controls.
    fn capabilities(&self) -> IssueCapabilities {
        capabilities()
    }
}

/// Emits one notice for newly omitted accounts in `filter`'s `failures` from `shared`, unless `quiet`.
/// A paced account is not one: its cached rows are listed and its pause ends by
/// itself, so only the list's own answer carries it.
fn narrowed(shared: &Shared, filter: &IssueFilter, failures: &[AccountFailure], quiet: bool) {
    let failures: Vec<_> = failures
        .iter()
        .filter(|f| !problem::paced(f.problem))
        .cloned()
        .collect();
    let mut previous = crate::state::lock(&shared.integrations.kaneo.narrowed);
    let selected = accounts::all(shared)
        .into_iter()
        .filter(|a| {
            filter
                .account
                .is_none_or(|id| id == TrackerAccountRef::Kaneo(a.id))
        })
        .map(|a| a.id)
        .collect::<Vec<_>>();
    previous.retain(|account, _| {
        !selected.contains(account)
            || failures
                .iter()
                .any(|f| f.account == TrackerAccountRef::Kaneo(*account))
    });
    let mut changed = false;
    for failure in &failures {
        if let TrackerAccountRef::Kaneo(account) = failure.account {
            changed |= previous.insert(account, failure.problem) != Some(failure.problem);
        }
    }
    drop(previous);
    if changed && !quiet {
        super::super::feed::notice(
            shared,
            None,
            ensemblr_protocol::IntegrationsNotice::KaneoNarrowed { failures },
        );
    }
}

/// Returns the advisory Setup problems of `shared`, whose Issue links name the
/// Kaneo projects `claims`: that no account is connected, else what to repair
/// first, else each claim nothing reaches. An account to connect again is a
/// problem whether or not any claim needs it.
pub(crate) fn claim_problems(shared: &Shared, claims: Vec<IssueLink>) -> Vec<CheckProblem> {
    let accounts = accounts::all(shared);
    if accounts.is_empty() {
        return vec![CheckProblem::KaneoNotConnected];
    }
    let known = projects(shared, |_| true);
    let reached = projects(shared, |account| usable(&account.state));
    let missing: Vec<_> = claims
        .into_iter()
        .filter_map(|claim| match claim.kaneo_project(ids_and_keys(&known)) {
            KaneoNamed::One(id) if reached.iter().any(|project| project.id == id) => None,
            KaneoNamed::Several => Some(CheckProblem::KaneoKeyAmbiguous { key: claim.id }),
            KaneoNamed::One(_) | KaneoNamed::Nothing => Some(CheckProblem::KaneoUnreachable {
                project: if claim.name.is_empty() {
                    claim.id
                } else {
                    claim.name
                },
            }),
        })
        .collect();
    if !missing.is_empty()
        && accounts
            .iter()
            .any(|a| matches!(a.state, KaneoAccountState::SpecRefused { .. }))
    {
        return vec![CheckProblem::KaneoSpecRefused];
    }
    if accounts
        .iter()
        .any(|a| a.state == KaneoAccountState::ReconnectRequired)
    {
        return vec![CheckProblem::KaneoReconnect];
    }
    missing
}

/// Returns the Kaneo projects the Issue links in effect for `shared`'s Projects name.
pub(crate) fn repository_claims(shared: &Shared) -> Vec<IssueLink> {
    crate::integrations::links::all(shared)
        .into_iter()
        .filter_map(|(_, links)| links.kaneo)
        .flatten()
        .collect()
}

/// Returns the problem an account in `state` reports, none while it is connected.
fn state_problem(state: &KaneoAccountState) -> Option<TrackerProblem> {
    match state {
        KaneoAccountState::Connected => None,
        KaneoAccountState::ReconnectRequired => Some(TrackerProblem::ReconnectRequired),
        KaneoAccountState::SpecRefused { .. } => Some(TrackerProblem::SpecRefused),
        KaneoAccountState::Unreachable => Some(TrackerProblem::Unreachable),
    }
}

/// Reports whether an issue in `state` belongs to `scope`.
fn in_scope(scope: IssueScope, state: IssueState) -> bool {
    match scope {
        IssueScope::Unstarted => matches!(state, IssueState::Backlog | IssueState::Unstarted),
        IssueScope::Started => state == IssueState::Started,
        IssueScope::Window => true,
    }
}

/// Reports whether `identifier` or `title` holds the lowercase `query`.
fn mentions(identifier: &str, title: &str, query: &str) -> bool {
    format!("{identifier} {title}")
        .to_lowercase()
        .contains(query)
}
