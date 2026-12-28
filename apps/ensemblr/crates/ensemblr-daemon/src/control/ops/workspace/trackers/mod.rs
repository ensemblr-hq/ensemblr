//! Linear (rows 44–49 and 59), behind a port whose rules are Ensemblr's
//! whatever answers behind it (Ensemblr 0.2's "Talking to Linear"). The
//! daemon uses the Tracker account registry and the tests supply the same
//! account contract through an in-memory implementation.
//!
//! Every op answers `ok: true` with a `status` (`ok`, `not-connected`,
//! `not-found`, `refused`, `failed`) and a `message` naming what to do, so
//! an agent tells "never linked" from "wrong id" from "down". The rules:
//!
//! - no read is narrowed to the caller's Workspace; `list_issues` merges
//!   every account, the rest resolve the account from the issue named and
//!   refuse when it is ambiguous;
//! - `create_issue` is refused unless the caller listed issues first, the
//!   team is known (from a list or the metadata), the account matches the
//!   team's, and the state is a backlog, triage or unstarted one;
//! - `update_issue` is refused for a completed or canceled state, and for
//!   one it can't classify (fail closed), naming the team's other states;
//!   nothing in a refused call is applied.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use ensemblr_control::args::workspace::{
    Args, LinearCreateComment, LinearCreateIssue, LinearGetIssue, LinearGetMetadata,
    LinearListIssues, LinearUpdateIssue,
};
use ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS;
use ensemblr_control::{Origin, Tree};
use serde_json::{Value, json};

use super::board::fit_list;
use crate::integrations::tracker::ReadDepth;
use crate::shared::Shared;
use crate::state::lock;

/// Routes tracker operations for `origin` against `shared` using `args`.
/// Returns the bounded reply, or None for another area.
pub(super) async fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Option<Value> {
    if let Some(reply) = kaneo::route(shared, origin, args).await {
        return Some(reply);
    }
    Some(match args {
        Args::LinearListIssues(args) => list_issues(shared, origin, args, port(shared), None).await,
        Args::LinearGetIssue(args) => get_issue(shared, origin, args, port(shared), None).await,
        Args::LinearGetMetadata(args) => {
            get_metadata(shared, origin, args, port(shared), None).await
        }
        Args::LinearCreateComment(args) => {
            create_comment(shared, origin, args, port(shared), None).await
        }
        Args::LinearCreateIssue(args) => {
            create_issue(shared, origin, args, port(shared), None).await
        }
        Args::LinearUpdateIssue(args) => {
            update_issue(shared, origin, args, port(shared), None).await
        }
        Args::GetLinkedIssue(_) => linked::linked_issue(shared, origin).await,
        _ => return None,
    })
}

/// The longest description `get_issue` and `getLinkedIssue` carry.
const DESCRIPTION_MAX: usize = 8_000;

/// The workflow types a new issue may start in.
const OPEN_TYPES: [&str; 3] = ["backlog", "triage", "unstarted"];

/// The workflow types an agent may never move an issue to.
use crate::integrations::linear::CLOSED_TYPES as TERMINAL_TYPES;

mod model;
pub(crate) use model::*;

/// What the backend's answer becomes.
pub(crate) type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, Trouble>> + Send + 'a>>;

mod adapter;
mod kaneo;
mod linked;
mod reply;
pub(crate) use adapter::Backend;
use reply::metadata_answer;
/// The port: the backend and what the rules remember.
#[derive(Debug)]
pub(crate) struct Port {
    backend: Mutex<Arc<dyn crate::integrations::tracker::TrackerAccounts>>,
    cache: Mutex<Cache>,
}

impl Default for Port {
    /// Builds a registry-backed control port with an empty caller cache.
    fn default() -> Self {
        Self {
            backend: Mutex::new(Arc::new(crate::integrations::tracker::TrackerRegistry)),
            cache: Mutex::default(),
        }
    }
}

#[derive(Debug, Default)]
struct Cache {
    /// The callers that listed issues.
    listed: HashSet<(String, String, Option<String>)>,
    /// The accounts each team was seen in: the user's identities may share
    /// one (ADR 0111 refuses to guess between them).
    teams: HashMap<String, BTreeSet<String>>,
}

impl Port {
    /// Puts `backend` behind the port (phase 14; the tests' double).
    #[cfg(test)]
    pub(crate) fn connect(&self, backend: Arc<dyn crate::integrations::tracker::TrackerAccounts>) {
        *lock(&self.backend) = backend;
    }

    /// Returns the account adapter scoped to Kaneo `organization`, or to Linear when absent.
    fn backend_for(&self, organization: Option<&str>) -> Arc<Backend> {
        Arc::new(Backend(
            Arc::clone(&lock(&self.backend)),
            organization.is_some(),
            organization.map(str::to_owned),
        ))
    }

    /// Records that `account` owns the container ids in `teams` for later guarded writes.
    fn seen_teams(&self, account: &str, teams: impl IntoIterator<Item = String>) {
        let mut cache = lock(&self.cache);
        for team in teams {
            cache
                .teams
                .entry(team)
                .or_default()
                .insert(account.to_owned());
        }
    }

    /// Records the containers in `account`'s `metadata` for container selection.
    fn seen_metadata(&self, account: &str, metadata: &Metadata) {
        self.seen_teams(account, metadata.teams.iter().map(|team| team.id.clone()));
    }
}

fn port(shared: &Shared) -> &Port {
    &shared.control.policy.workspace.linear
}

/// The answer `status` with `message`.
fn answer(status: &str, message: impl Into<String>) -> Value {
    json!({ "status": status, "message": message.into() })
}

/// What the agent reads for `trouble`: the one word, and what to do next.
fn trouble(trouble: Trouble, origin: &Origin) -> Value {
    let metadata = origin.spelling.tool("linear_get_metadata");
    match trouble {
        Trouble::NotConnected => not_connected(),
        Trouble::NotFound => answer(
            "not-found",
            format!(
                "Linear has nothing with that id: check the `issueId`, and every `stateId`, \
                 `assigneeId` or `teamId` the call named, against `{metadata}`."
            ),
        ),
        Trouble::PermissionDenied => answer(
            "failed",
            "Linear refused this account the call. Don't retry; say so in your report.",
        ),
        Trouble::RateLimited { retry_after_s } => answer(
            "failed",
            retry_after_s.map_or_else(
                || {
                    "Linear is limiting requests. Get on with other work and come back later."
                        .to_owned()
                },
                |seconds| format!("Linear is limiting requests. Retry in {seconds} seconds."),
            ),
        ),
        Trouble::Network => answer(
            "failed",
            "Linear couldn't be reached. Retry once; if it fails again, say so in your report.",
        ),
        Trouble::InvalidRequest => answer(
            "failed",
            format!("Linear refused the ids or values. Read them again with `{metadata}`."),
        ),
    }
}

fn not_connected() -> Value {
    answer(
        "not-connected",
        "Linear isn't connected to Ensemblr. That isn't an empty backlog: the user hasn't linked \
         an account. Don't ask again; carry on without Linear.",
    )
}

/// Who the "listed first" rule remembers: the Session, or the caller's
/// tree when it has none.
fn caller(origin: &Origin) -> String {
    origin.session().map_or_else(
        || match origin.tree() {
            Tree::Session(root) => root.to_string(),
            Tree::Workspace(run) => run,
            Tree::Concierge(task) => format!("concierge:{task}"),
            Tree::Bridge => "bridge".to_owned(),
            Tree::Automation(run) => format!("automation:{run}"),
        },
        |session| session.to_string(),
    )
}

/// The accounts a call reaches: the one it names, or all of them.
fn accounts(shared: &Shared, backend: &Backend, named: Option<&str>) -> Result<Vec<String>, Value> {
    let connected = backend.accounts(shared);
    if connected.is_empty() {
        return Err(not_connected());
    }
    match named {
        Some(named) if connected.iter().any(|account| account == named) => {
            Ok(vec![named.to_owned()])
        }
        Some(named) => Err(json!({
            "status": "not-found",
            "message": format!("No Linear account `{named}` is connected. Use one of `accounts`."),
            "accounts": connected,
        })),
        None => Ok(connected),
    }
}

/// Why an issue lookup across accounts did not produce exactly one match.
pub(crate) enum IssueLookupFailure {
    /// None of the accounts has the issue.
    Missing,
    /// The accounts that have the issue.
    Ambiguous(Vec<String>),
    /// An account was unavailable or could not answer.
    Backend(Trouble),
}

/// Looks for `issue` through `backend` in the supplied `accounts` of `shared`.
/// Returns its sole account and issue, or the reason no answer can be chosen.
pub(crate) async fn lookup_issue(
    shared: &Arc<Shared>,
    backend: &Backend,
    accounts: Vec<String>,
    issue: &str,
) -> Result<(String, Issue), IssueLookupFailure> {
    if accounts.is_empty() {
        return Err(IssueLookupFailure::Backend(Trouble::NotConnected));
    }
    let mut found = Vec::new();
    for account in accounts {
        match backend
            .read(shared, &account, issue, ReadDepth::Lookup)
            .await
        {
            Ok(Some(issue)) => found.push((account, issue)),
            Ok(None) | Err(Trouble::NotFound) => {}
            Err(problem) => return Err(IssueLookupFailure::Backend(problem)),
        }
    }
    match found.len() {
        0 => Err(IssueLookupFailure::Missing),
        1 => found.pop().ok_or(IssueLookupFailure::Missing),
        _ => Err(IssueLookupFailure::Ambiguous(
            found.into_iter().map(|(account, _)| account).collect(),
        )),
    }
}

/// Finds `issue` in the `named` account or all of `shared`'s accounts using
/// `backend`. Returns the account and issue, or a reply for `origin`.
async fn find_issue(
    shared: &Arc<Shared>,
    backend: &Backend,
    named: Option<&str>,
    issue: &str,
    origin: &Origin,
) -> Result<(String, Issue), Value> {
    let accounts = accounts(shared, backend, named)?;
    lookup_issue(shared, backend, accounts, issue)
        .await
        .map_err(|why| lookup_refusal(why, issue, origin))
}

/// Formats a lookup failure for the requested `issue` and tool spelling in `origin`.
fn lookup_refusal(why: IssueLookupFailure, issue: &str, origin: &Origin) -> Value {
    match why {
        IssueLookupFailure::Missing => answer(
            "not-found",
            format!(
                "No connected Linear account has `{issue}`. Search with `{}`.",
                origin.spelling.tool("linear_list_issues")
            ),
        ),
        IssueLookupFailure::Ambiguous(accounts) => json!({
            "status": "refused",
            "message": format!(
                "`{issue}` is in more than one connected account. Name the `accountId` to use."
            ),
            "accounts": accounts,
        }),
        IssueLookupFailure::Backend(problem) => trouble(problem, origin),
    }
}

/// `linear_list_issues`: every account's, or one's; no descriptions.
/// Uses `port` for caller memory and selects Kaneo when `organization` is present.
/// Returns a bounded status reply for `origin` and `args` in `shared`.
pub(super) async fn list_issues(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearListIssues,
    port: &Port,
    organization: Option<&str>,
) -> Value {
    let backend = port.backend_for(organization);
    let accounts = match accounts(shared, &backend, args.account_id.as_deref()) {
        Ok(accounts) => accounts,
        Err(answer) => return answer,
    };
    let mut issues = Vec::new();
    for account in &accounts {
        let refresh = args.refresh.unwrap_or(false);
        match backend
            .issues(
                shared,
                account,
                args.query.as_deref(),
                args.team_id.as_deref(),
                refresh,
            )
            .await
        {
            Ok(found) => {
                port.seen_teams(account, found.iter().map(|issue| issue.team_id.clone()));
                issues.extend(found);
            }
            Err(problem) => return trouble(problem, origin),
        }
    }
    for account in &accounts {
        lock(&port.cache).listed.insert((
            caller(origin),
            account.clone(),
            organization.map(str::to_owned),
        ));
    }
    let rows = issues
        .into_iter()
        .map(|issue| {
            json!(Issue {
                description: None,
                comments: Vec::new(),
                ..issue
            })
        })
        .collect();
    let (issues, omitted) = fit_list(rows);
    json!({
        "status": "ok",
        "message": format!(
            "{} issues from every connected account, not only this workspace's. Narrow with \
             `teamId` or `query`.",
            issues.len()
        ),
        "issues": issues,
        "omittedIssues": omitted,
    })
}

/// Returns the issue from `args` for `origin` through the Linear backend
/// in `shared`. Resolves its account when needed and bounds the reply size.
/// Uses `port` for caller memory and selects Kaneo when `organization` is present.
/// Returns a bounded status reply for `origin` and `args` in `shared`.
pub(super) async fn get_issue(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearGetIssue,
    port: &Port,
    organization: Option<&str>,
) -> Value {
    let backend = port.backend_for(organization);
    let reachable = match accounts(shared, &backend, args.account_id.as_deref()) {
        Ok(reachable) => reachable,
        Err(answer) => return answer,
    };
    let (account, issue_id) = if let [account] = reachable.as_slice() {
        (account.clone(), args.issue_id.clone())
    } else {
        match lookup_issue(shared, &backend, reachable, &args.issue_id).await {
            Ok((account, found)) => (account, found.id),
            Err(why) => return lookup_refusal(why, &args.issue_id, origin),
        }
    };
    let mut issue = match backend
        .read(shared, &account, &issue_id, ReadDepth::WithParent)
        .await
    {
        Ok(Some(issue)) => issue,
        Ok(None) => return trouble(Trouble::NotFound, origin),
        Err(problem) => return trouble(problem, origin),
    };
    port.seen_teams(&account, [issue.team_id.clone()]);
    issue.description = issue.description.map(|text| clamp(&text, DESCRIPTION_MAX));
    let mut comments = std::mem::take(&mut issue.comments);
    let total = comments.len();
    while let Some(comment) = comments.pop() {
        issue.comments.insert(0, comment);
        if issue_reply(&issue, total - issue.comments.len(), organization)
            .to_string()
            .len()
            > MAX_AGENT_PAYLOAD_CHARS
        {
            issue.comments.remove(0);
            break;
        }
    }
    issue_reply(&issue, total - issue.comments.len(), organization)
}

/// Returns the complete agent detail envelope for `issue` and its `omitted`
/// comment count. A Linear issue, one read with no `organization`, names its
/// project too; a Kaneo issue's `teamId` already is one.
fn issue_reply(issue: &Issue, omitted: usize, organization: Option<&str>) -> Value {
    let parent = (!issue.parent_unavailable).then(|| ("parent", json!(issue.parent)));
    let project = organization.is_none().then(|| {
        let named = issue.project.as_ref().and_then(|project| {
            let id = project.id.as_ref()?;
            Some(json!({"id": id, "name": project.name}))
        });
        ("project", json!(named))
    });
    let shown = with_fields(json!(issue), parent.into_iter().chain(project));
    json!({
        "status": "ok",
        "message": "The issue, its description and its latest comments.",
        "issue": shown,
        "omittedComments": omitted,
    })
}

fn clamp(text: &str, limit: usize) -> String {
    ensemblr_control::fit::head(text, limit).text
}

/// `linear_get_metadata`: the states, teams, users, projects and labels,
/// in that order of priority, and who each account is.
/// Uses `port` for caller memory and selects Kaneo when `organization` is present.
/// Returns a bounded status reply for `origin` and `args` in `shared`.
pub(super) async fn get_metadata(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearGetMetadata,
    port: &Port,
    organization: Option<&str>,
) -> Value {
    let backend = port.backend_for(organization);
    let accounts = match accounts(shared, &backend, args.account_id.as_deref()) {
        Ok(accounts) => accounts,
        Err(answer) => return answer,
    };
    let mut all = Metadata::default();
    let mut viewer = Vec::new();
    for account in &accounts {
        match backend.metadata(shared, account).await {
            Ok(metadata) => {
                port.seen_metadata(account, &metadata);
                if let Some(user) = &metadata.viewer {
                    viewer.push(json!({"accountId": account, "userId": user}));
                }
                all.states.extend(metadata.states);
                all.teams.extend(metadata.teams);
                all.users.extend(metadata.users);
                all.projects.extend(metadata.projects);
                all.labels.extend(metadata.labels);
                all.truncated |= metadata.truncated;
            }
            Err(problem) => return trouble(problem, origin),
        }
    }
    metadata_answer(&all, &viewer)
}

/// `linear_create_comment`.
/// Uses `port` for caller memory and selects Kaneo when `organization` is present.
/// Returns a bounded status reply for `origin` and `args` in `shared`.
pub(super) async fn create_comment(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearCreateComment,
    port: &Port,
    organization: Option<&str>,
) -> Value {
    let backend = port.backend_for(organization);
    let (account, issue) = match find_issue(
        shared,
        &backend,
        args.account_id.as_deref(),
        &args.issue_id,
        origin,
    )
    .await
    {
        Ok(found) => found,
        Err(answer) => return answer,
    };
    match backend
        .comment(shared, &account, &issue.id, &args.comment_body)
        .await
    {
        Ok(id) => json!({
            "status": "ok",
            "message": format!("Commented on {}.", issue.identifier),
            "commentId": id,
        }),
        Err(problem) => trouble(problem, origin),
    }
}

/// `linear_create_issue`, after the rules.
/// Uses `port` for caller memory and selects Kaneo when `organization` is present.
/// Returns a bounded status reply for `origin` and `args` in `shared`.
pub(super) async fn create_issue(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearCreateIssue,
    port: &Port,
    organization: Option<&str>,
) -> Value {
    let backend = port.backend_for(organization);
    let connected = backend.accounts(shared);
    if connected.is_empty() {
        return not_connected();
    }
    let refused = |message: String| answer("refused", format!("{message} Nothing was filed."));
    let metadata = origin.spelling.tool("linear_get_metadata");
    if !connected.iter().any(|account| {
        lock(&port.cache).listed.contains(&(
            caller(origin),
            account.clone(),
            organization.map(str::to_owned),
        ))
    }) {
        return refused(format!(
            "Search for the issue first with `{}`: a duplicate can't be deleted from here.",
            origin.spelling.tool("linear_list_issues")
        ));
    }
    let account = match creation_account(port, &connected, args, &metadata) {
        Ok(account) => account,
        Err(reply) => return reply,
    };
    if !lock(&port.cache).listed.contains(&(
        caller(origin),
        account.clone(),
        organization.map(str::to_owned),
    )) {
        return refused(format!(
            "Search for the issue first with `{}`: a duplicate can't be deleted from here.",
            origin.spelling.tool("linear_list_issues")
        ));
    }
    let current = match backend.metadata(shared, &account).await {
        Ok(metadata) => metadata,
        Err(problem) => return trouble(problem, origin),
    };
    port.seen_metadata(&account, &current);
    let state = args.state_id.as_ref().map(|state| {
        current
            .states
            .iter()
            .find(|known| &known.id == state)
            .cloned()
    });
    match state {
        Some(Some(state))
            if state.team_id == args.team_id
                && state
                    .kind
                    .as_deref()
                    .is_some_and(|kind| OPEN_TYPES.contains(&kind)) => {}
        Some(_) => {
            return refused(format!(
                "A new issue starts in one of its team's backlog, triage or unstarted states, \
                 and Ensemblr can't place that `stateId` among them. Leave it out, or pick one \
                 from `{metadata}`."
            ));
        }
        None => {}
    }
    let new = NewIssue {
        team_id: args.team_id.clone(),
        title: args.title.clone(),
        description: args.description.clone(),
        state_id: args.state_id.clone(),
        assignee_id: args.assignee_id.clone(),
        priority: args.priority,
        label_ids: args.label_ids.clone().unwrap_or_default(),
        project_id: args.project_id.clone(),
    };
    match backend.create(shared, &account, &new).await {
        Ok(issue) => json!({
            "status": "ok",
            "message": if issue.failed_labels.is_empty() { format!("Filed {}.", issue.identifier) } else { format!("Filed {} ({}). Labels failed: {}. Keep this issue; do not create it again.",issue.identifier,issue.id,issue.failed_labels.join(", ")) },
            "issue": issue,
        }),
        Err(problem) => trouble(problem, origin),
    }
}

/// `linear_update_issue`, after the rules: never to a completed or
/// canceled state, nor one the cache can't classify.
/// Uses `port` for caller memory and selects Kaneo when `organization` is present.
/// Returns a bounded status reply for `origin` and `args` in `shared`.
pub(super) async fn update_issue(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearUpdateIssue,
    port: &Port,
    organization: Option<&str>,
) -> Value {
    let backend = port.backend_for(organization);
    let (account, issue) = match find_issue(
        shared,
        &backend,
        args.account_id.as_deref(),
        &args.issue_id,
        origin,
    )
    .await
    {
        Ok(found) => found,
        Err(answer) => return answer,
    };
    if let Some(state) = &args.state_id
        && let Some(refusal) =
            state_refusal(shared, port, &backend, &account, &issue, state, origin).await
    {
        return refusal;
    }
    let parent = match &args.parent_id {
        Some(wanted) => {
            match parent_change(shared, &backend, &account, &issue, wanted, origin).await {
                Ok(parent) => parent,
                Err(refusal) => return refusal,
            }
        }
        None => None,
    };
    let change = Change {
        state_id: args.state_id.clone(),
        assignee_id: args.assignee_id.clone(),
        priority: args.priority,
        title: args.title.clone(),
        description: args.description.clone(),
        parent_id: None,
    };
    let fields = change != Change::default();
    let mut updated = None;
    if fields || args.parent_id.is_none() {
        match backend.update(shared, &account, &issue.id, &change).await {
            Ok(issue) => updated = Some(issue),
            Err(problem) => return trouble(problem, origin),
        }
    }
    if let Some(parent_id) = parent {
        let change = Change {
            parent_id: Some(parent_id),
            ..Change::default()
        };
        match backend.update(shared, &account, &issue.id, &change).await {
            Ok(issue) => updated = Some(issue),
            Err(problem) if fields => {
                return parent_failed(trouble(problem, origin), updated.as_ref());
            }
            Err(problem) => return trouble(problem, origin),
        }
    }
    let message = if updated.is_some() {
        format!("Updated {}.", issue.identifier)
    } else if args.parent_id.as_deref() == Some("") {
        format!(
            "{} has no parent to detach; nothing was written.",
            issue.identifier
        )
    } else {
        format!(
            "{} already has that parent; nothing was written.",
            issue.identifier
        )
    };
    json!({
        "status": "ok",
        "message": message,
        "issue": updated.unwrap_or(issue),
    })
}

/// Judges `wanted` as `issue`'s parent before anything is written.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `backend` - reads `account`'s issues.
/// * `account` - the account's local id.
/// * `issue` - the issue to change.
/// * `wanted` - the parent's id or key; empty detaches.
/// * `origin` - supplies the tool spellings.
///
/// # Returns
///
/// The parent id to write, empty to detach, or `None` when the issue is
/// already as asked.
///
/// # Errors
///
/// Returns the reply for an issue or parent that can't be read, for the issue
/// itself, and for a second parent.
async fn parent_change(
    shared: &Arc<Shared>,
    backend: &Backend,
    account: &str,
    issue: &Issue,
    wanted: &str,
    origin: &Origin,
) -> Result<Option<String>, Value> {
    let current = match backend.parent(shared, account, &issue.id).await {
        Ok(current) => current,
        Err(Trouble::NotFound) if backend.1 => {
            return Err(answer(
                "failed",
                "This Kaneo instance answers no task relations, so a parent can't be read or \
                 set there. Nothing in the call was applied.",
            ));
        }
        Err(problem) => return Err(trouble(problem, origin)),
    };
    if wanted.is_empty() {
        return Ok(current.map(|_| String::new()));
    }
    let found = match backend
        .read(shared, account, wanted, ReadDepth::Lookup)
        .await
    {
        Ok(found) => found,
        Err(Trouble::NotFound) => None,
        Err(problem) => return Err(trouble(problem, origin)),
    };
    let Some(parent) = found else {
        return Err(answer(
            "not-found",
            format!(
                "The account of `{}` has no issue `{wanted}` to be its parent. Nothing in the \
                 call was applied.",
                issue.identifier
            ),
        ));
    };
    if parent.id == issue.id {
        return Err(answer(
            "refused",
            format!(
                "`{}` can't be its own parent. Nothing in the call was applied.",
                issue.identifier
            ),
        ));
    }
    match current {
        None => Ok(Some(parent.id)),
        Some(current) if current.id == parent.id => Ok(None),
        Some(current) => Err(answer(
            "refused",
            format!(
                "`{}` already has the parent `{}`, which this call doesn't replace. Nothing in \
                 the call was applied.",
                issue.identifier, current.identifier
            ),
        )),
    }
}

/// Adds to `reply`, the parent step's failure, that the call's other changes
/// were applied, and the issue `updated` as they left it.
fn parent_failed(reply: Value, updated: Option<&Issue>) -> Value {
    let message = reply.get("message").and_then(Value::as_str);
    let message = format!(
        "The call's other changes were applied; the parent step failed: {}",
        message.unwrap_or_default()
    );
    with_fields(
        reply,
        [("message", json!(message)), ("issue", json!(updated))],
    )
}

/// Returns the JSON object `value` with each of `fields` set on it.
fn with_fields(mut value: Value, fields: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    if let Some(object) = value.as_object_mut() {
        object.extend(
            fields
                .into_iter()
                .map(|(key, field)| (key.to_owned(), field)),
        );
    }
    value
}

/// Judges `state` as `issue`'s next state against metadata read now, so a
/// state deleted in the tracker is neither accepted nor suggested.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `port` - records the containers the metadata names.
/// * `backend` - reads `account`'s metadata.
/// * `account` - the account's local id.
/// * `issue` - the issue to move.
/// * `state` - the wanted state's id.
/// * `origin` - supplies the tool spellings.
///
/// # Returns
///
/// The refusal, or `None` when the state is known, belongs to the issue's
/// container and stays open.
async fn state_refusal(
    shared: &Arc<Shared>,
    port: &Port,
    backend: &Backend,
    account: &str,
    issue: &Issue,
    state: &str,
    origin: &Origin,
) -> Option<Value> {
    let fetched = match backend.metadata(shared, account).await {
        Ok(metadata) => metadata,
        Err(problem) => return Some(trouble(problem, origin)),
    };
    port.seen_metadata(account, &fetched);
    let known = fetched.states.iter().find(|known| known.id == state);
    let metadata = origin.spelling.tool("linear_get_metadata");
    let Some(known) = known.filter(|known| {
        known.team_id == issue.team_id
            && known.kind.as_deref().is_some_and(|kind| {
                OPEN_TYPES.contains(&kind) || TERMINAL_TYPES.contains(&kind) || kind == "started"
            })
    }) else {
        return Some(answer(
            "refused",
            format!(
                "Ensemblr can't tell what kind of state `{state}` is, and it might close the \
                 issue, so nothing in the call was applied. Read the states with `{metadata}` \
                 and pick one."
            ),
        ));
    };
    let terminal = known
        .kind
        .as_deref()
        .is_some_and(|kind| TERMINAL_TYPES.contains(&kind));
    if !terminal {
        return None;
    }
    let open: Vec<Value> = fetched
        .states
        .iter()
        .filter(|other| {
            other.team_id == issue.team_id
                && other
                    .kind
                    .as_deref()
                    .is_some_and(|kind| OPEN_TYPES.contains(&kind) || kind == "started")
        })
        .map(|other| json!({"id": other.id, "name": other.name}))
        .collect();
    Some(json!({
        "status": "refused",
        "message": format!(
            "Agents never move an issue to `{}`: a person closes it. Move it to In Review \
             instead. Nothing in the call was applied.",
            known.name
        ),
        "states": open,
    }))
}

/// The in-memory double the tests put behind the port.
#[cfg(test)]
pub(crate) mod double;

/// Selects the account owning `args`' team from `connected` and `port`'s metadata cache.
/// `metadata` names the tool to consult when selection fails.
/// # Errors
/// Returns a control refusal for an unknown or ambiguous team or account.
fn creation_account(
    port: &Port,
    connected: &[String],
    args: &LinearCreateIssue,
    metadata: &str,
) -> Result<String, Value> {
    let refused = |message: String| answer("refused", format!("{message} Nothing was filed."));
    let team_accounts = {
        let cache = lock(&port.cache);
        cache
            .teams
            .get(&args.team_id)
            .map(|seen| {
                seen.iter()
                    .filter(|account| connected.contains(account))
                    .cloned()
                    .collect::<BTreeSet<_>>()
            })
            .filter(|accounts| !accounts.is_empty())
    };
    let Some(accounts) = team_accounts else {
        return Err(refused(format!(
            "Ensemblr doesn't know the team `{}`. Read the teams with `{metadata}` and use one \
             of their ids.",
            args.team_id
        )));
    };
    let account = match (&args.account_id, accounts.len()) {
        (Some(named), _) if accounts.contains(named) => named.clone(),
        (Some(_), _) => {
            let known = accounts.into_iter().collect::<Vec<_>>().join("`, `");
            return Err(refused(format!(
                "The team `{}` is in the account `{known}`, not the one named. Leave \
                 `accountId` out, or name that one.",
                args.team_id
            )));
        }
        (None, 1) => accounts.into_iter().next().unwrap_or_default(),
        (None, _) => {
            return Err(refused(format!(
                "The team `{}` is in more than one connected account. Name the `accountId` \
                 to use.",
                args.team_id
            )));
        }
    };
    Ok(account)
}
