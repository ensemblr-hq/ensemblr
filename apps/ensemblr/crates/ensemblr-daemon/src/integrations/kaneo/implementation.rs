//! Kaneo's implementation of the unchanged account contract.
use super::super::tracker::{
    AccountInfo, Answer, IssueDetail, IssueFilter, IssueMetadata, Merged, ReadDepth,
    TrackerAccounts,
};
use super::{
    Arc, Failure, Shared, accounts, assets, cache, close_out, comments, directive, port, problem,
    reads, sync,
};
use crate::control::ops::workspace::linear::{Change, Issue, NewIssue, Trouble};
use ensemblr_core::{
    SessionId, Tracker,
    integrations::{IssueCapabilities, IssueOwner, IssueState, KaneoAccountId, TrackerAccountRef},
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
/// Returns whether `state` permits account selection and cached project reach.
fn usable(state: &KaneoAccountState) -> bool {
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
                    id: a.address.clone(),
                    name: format!("{} · {}", a.user.name, a.address),
                },
                viewer: a.user,
                state: if usable(&a.state) {
                    TrackerAccountState::Connected
                } else {
                    TrackerAccountState::ReconnectRequired
                },
                capabilities: capabilities(),
            })
            .collect()
    }
    /// Resolves `issue` to exactly one connected account in `shared`.
    fn account_for(&self, shared: &Shared, issue: &Tracker) -> Option<TrackerAccountRef> {
        let Tracker::Kaneo(reference) = issue else {
            return None;
        };
        let accounts = accounts::all(shared)
            .into_iter()
            .filter(|a| {
                usable(&a.state)
                    && a.organizations
                        .iter()
                        .any(|o| o.id == reference.organization.as_str())
            })
            .collect::<Vec<_>>();
        match accounts.as_slice() {
            [row] => Some(row.id.into()),
            _ => None,
        }
    }
    /// Refreshes accounts in `shared` for `scope`, honoring `force`, and returns freshness.
    fn refresh<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        _scope: IssueScope,
        force: bool,
    ) -> Answer<'a, Vec<SourceFreshness>> {
        Box::pin(async move {
            for a in accounts::all(shared) {
                let _result = sync::refresh(shared, a.id, force).await;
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
                    KaneoAccountState::ReconnectRequired => Some(TrackerProblem::ReconnectRequired),
                    KaneoAccountState::SpecRefused { .. } => Some(TrackerProblem::SpecRefused),
                    KaneoAccountState::Unreachable => Some(TrackerProblem::Unreachable),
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
    /// Reads `filter` in `shared`, optionally refreshing and preserving omitted account notices.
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
            for account in accounts::all(shared).into_iter().filter(|a| {
                filter
                    .account
                    .is_none_or(|id| id == TrackerAccountRef::Kaneo(a.id))
            }) {
                let failure = if let Some(force) = refresh {
                    sync::refresh(shared, account.id, force)
                        .await
                        .err()
                        .map(|error| problem::code(&error))
                } else {
                    match account.state {
                        KaneoAccountState::Connected => None,
                        KaneoAccountState::ReconnectRequired => {
                            Some(TrackerProblem::ReconnectRequired)
                        }
                        KaneoAccountState::SpecRefused { .. } => Some(TrackerProblem::SpecRefused),
                        KaneoAccountState::Unreachable => Some(TrackerProblem::Unreachable),
                    }
                };
                if let Some(problem) = failure {
                    merged.notices.push(AccountFailure {
                        account: account.id.into(),
                        organization_name: account.address.clone(),
                        problem,
                    });
                    if !matches!(
                        problem,
                        TrackerProblem::SyncPaused | TrackerProblem::RateLimited { .. }
                    ) {
                        continue;
                    }
                }
                let Ok(account) = accounts::get(shared, account.id) else {
                    continue;
                };
                let tables = cache::tables(shared, account.id)?;
                for task in cache::tasks(shared, account.id)? {
                    if filter
                        .container
                        .as_ref()
                        .is_some_and(|id| *id != task.project_id)
                    {
                        continue;
                    }
                    let row = reads::row(&account, &tables, &task)?;
                    let included = match filter.scope {
                        IssueScope::Unstarted => {
                            matches!(row.state, IssueState::Backlog | IssueState::Unstarted)
                        }
                        IssueScope::Started => row.state == IssueState::Started,
                        IssueScope::Window => true,
                    };
                    if !included {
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
                    .filter(|r| {
                        format!("{} {}", r.identifier, r.title)
                            .to_lowercase()
                            .contains(&query)
                    })
                    .collect(),
                control_rows: merged
                    .control_rows
                    .into_iter()
                    .filter(|r| {
                        format!("{} {}", r.identifier, r.title)
                            .to_lowercase()
                            .contains(&query)
                    })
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
    /// Completes `issue` in `shared`, leaving final columns alone.
    fn close_out<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        issue: &'a LinkedIssue,
    ) -> crate::review::merge::Closing<'a> {
        Box::pin(close_out::complete(shared, issue))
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
    /// Returns advisory Setup problems from `shared`.
    fn check(&self, shared: &Shared) -> Vec<CheckProblem> {
        let claims = repository_claims(shared);
        let accounts = accounts::all(shared);
        if accounts.is_empty() {
            return vec![CheckProblem::KaneoNotConnected];
        }
        let missing: Vec<_> = claims
            .into_iter()
            .filter_map(|claim| {
                let reached = accounts.iter().filter(|a| usable(&a.state)).any(|a| {
                    cache::tables(shared, a.id).is_ok_and(|t| {
                        t.projects
                            .iter()
                            .any(|p| p.id == claim || p.slug.eq_ignore_ascii_case(&claim))
                    })
                });
                (!reached).then_some(CheckProblem::KaneoUnreachable { project: claim })
            })
            .collect();
        if missing.is_empty() {
            return missing;
        }
        {
            if accounts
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
        }
        missing
    }
    /// Returns Kaneo's supported controls.
    fn capabilities(&self) -> IssueCapabilities {
        capabilities()
    }
}

/// Emits one notice for newly omitted accounts in `filter`'s `failures` from `shared`, unless `quiet`.
fn narrowed(shared: &Shared, filter: &IssueFilter, failures: &[AccountFailure], quiet: bool) {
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
    for failure in failures {
        if let TrackerAccountRef::Kaneo(account) = failure.account {
            changed |= previous.insert(account, failure.problem) != Some(failure.problem);
        }
    }
    drop(previous);
    if changed && !quiet {
        super::super::feed::notice(
            shared,
            None,
            ensemblr_protocol::IntegrationsNotice::KaneoNarrowed {
                failures: failures.to_vec(),
            },
        );
    }
}

/// Returns every explicit repository Kaneo project claim stored in `shared`'s checkouts.
fn repository_claims(shared: &Shared) -> Vec<String> {
    shared
        .state
        .records()
        .projects
        .values()
        .flat_map(|entry| {
            crate::settings::read(&entry.place.path)
                .settings
                .kaneo_projects
        })
        .collect::<Vec<_>>()
}
