//! Linear (rows 44–49 and 59), behind a port whose rules are Ensemblr's
//! whatever answers behind it (Ensemblr 0.2's "Talking to Linear"). The
//! daemon's backend is phase 14's (`integrations::linear::port`), the
//! tests' a double; with no account connected every op says Linear isn't
//! connected.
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
use std::fmt;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use ensemblr_control::args::workspace::{
    Args, LinearCreateComment, LinearCreateIssue, LinearGetIssue, LinearGetMetadata,
    LinearListIssues, LinearUpdateIssue,
};
use ensemblr_control::fit::MAX_AGENT_PAYLOAD_CHARS;
use ensemblr_control::{Origin, Tree};
use ensemblr_core::workspace::{Source, Tracker};
use serde::Serialize;
use serde_json::{Value, json};

use super::board::fit_list;
use crate::shared::Shared;
use crate::state::lock;

/// Routes the Linear ops; `None` for any other.
pub(super) async fn route(shared: &Arc<Shared>, origin: &Origin, args: &Args) -> Option<Value> {
    Some(match args {
        Args::LinearListIssues(args) => list_issues(shared, origin, args).await,
        Args::LinearGetIssue(args) => get_issue(shared, origin, args).await,
        Args::LinearGetMetadata(args) => get_metadata(shared, origin, args).await,
        Args::LinearCreateComment(args) => create_comment(shared, origin, args).await,
        Args::LinearCreateIssue(args) => create_issue(shared, origin, args).await,
        Args::LinearUpdateIssue(args) => update_issue(shared, origin, args).await,
        Args::GetLinkedIssue(_) => linked_issue(shared, origin).await,
        _ => return None,
    })
}

/// The longest description `get_issue` and `getLinkedIssue` carry.
const DESCRIPTION_MAX: usize = 8_000;

/// The workflow types a new issue may start in.
const OPEN_TYPES: [&str; 3] = ["backlog", "triage", "unstarted"];

/// The workflow types an agent may never move an issue to.
const TERMINAL_TYPES: [&str; 2] = ["completed", "canceled"];

/// An issue, as an op shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Issue {
    pub(crate) id: String,
    pub(crate) identifier: String,
    pub(crate) title: String,
    pub(crate) team_id: String,
    /// The team key for matching a Project's `[linear] teams`.
    #[serde(skip)]
    pub(crate) team_key: String,
    pub(crate) state_id: String,
    pub(crate) state: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) priority: u8,
    pub(crate) url: Option<String>,
    pub(crate) account_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) cycle: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) comments: Vec<IssueComment>,
}

/// A comment on an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct IssueComment {
    pub(crate) id: String,
    pub(crate) body: String,
    pub(crate) author: Option<String>,
    pub(crate) created_at: String,
}

/// A workflow state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkflowState {
    pub(crate) id: String,
    pub(crate) name: String,
    /// Linear's workflow type (`backlog`, `unstarted`, `started`,
    /// `completed`, `canceled`, `triage`); `None` when the row carries none.
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    pub(crate) team_id: String,
}

/// A team, a user, a project or a label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Named {
    pub(crate) id: String,
    pub(crate) name: String,
}

/// One account's tables.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Metadata {
    pub(crate) states: Vec<WorkflowState>,
    pub(crate) teams: Vec<Named>,
    pub(crate) users: Vec<Named>,
    pub(crate) projects: Vec<Named>,
    pub(crate) labels: Vec<Named>,
    /// The user the account is authorized as.
    pub(crate) viewer: Option<String>,
    /// Whether a table stops at its page with more left in Linear.
    pub(crate) truncated: bool,
}

/// A new issue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewIssue {
    pub(crate) team_id: String,
    pub(crate) title: String,
    pub(crate) description: Option<String>,
    pub(crate) state_id: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) priority: Option<u8>,
    pub(crate) label_ids: Vec<String>,
    pub(crate) project_id: Option<String>,
}

/// What an update changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Change {
    pub(crate) state_id: Option<String>,
    pub(crate) assignee_id: Option<String>,
    pub(crate) priority: Option<u8>,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
}

/// Why the backend couldn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trouble {
    /// The account isn't connected, or must be authorized again.
    NotConnected,
    /// What was named isn't there.
    NotFound,
    /// Linear refused the account the call.
    PermissionDenied,
    /// Linear limits the rate; when to come back, if it said.
    RateLimited { retry_after_s: Option<u64> },
    /// Linear couldn't be reached.
    Network,
    /// Linear refused the call's ids or values.
    InvalidRequest,
}

/// What the backend's answer becomes.
pub(crate) type Answer<'a, T> = Pin<Box<dyn Future<Output = Result<T, Trouble>> + Send + 'a>>;

/// What answers behind the port: phase 14's in the daemon
/// (`integrations::linear::port`), a double in the tests.
pub(crate) trait Backend: Send + Sync + fmt::Debug {
    /// The accounts connected, by id; none when Linear isn't.
    fn accounts(&self, shared: &Shared) -> Vec<String>;
    /// The account connected for Linear organization `organization`, when
    /// the backend can tell; `None` asks every account.
    fn account_for(&self, shared: &Shared, organization: &str) -> Option<String> {
        let _ = (shared, organization);
        None
    }
    /// `account`'s issues matching `query` in `team`, without
    /// descriptions; `refresh` reads Linear again rather than the cache.
    fn issues<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: &'a str,
        query: Option<&'a str>,
        team: Option<&'a str>,
        refresh: bool,
    ) -> Answer<'a, Vec<Issue>>;
    /// One of `account`'s issues by id or key, with its description and
    /// comments; `None` when it has none such.
    fn issue<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: &'a str,
        issue: &'a str,
    ) -> Answer<'a, Option<Issue>>;
    /// One issue's list fields by id or key in `account`, or no match.
    fn lookup<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: &'a str,
        issue: &'a str,
    ) -> Answer<'a, Option<Issue>> {
        self.issue(shared, account, issue)
    }
    /// `account`'s tables.
    fn metadata<'a>(&'a self, shared: &'a Arc<Shared>, account: &'a str) -> Answer<'a, Metadata>;
    /// Comments on `issue`: the comment's id.
    fn comment<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: &'a str,
        issue: &'a str,
        body: &'a str,
    ) -> Answer<'a, String>;
    /// Files `new`.
    fn create<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: &'a str,
        new: &'a NewIssue,
    ) -> Answer<'a, Issue>;
    /// Changes `issue`.
    fn update<'a>(
        &'a self,
        shared: &'a Arc<Shared>,
        account: &'a str,
        issue: &'a str,
        change: &'a Change,
    ) -> Answer<'a, Issue>;
}

/// The port: the backend and what the rules remember.
#[derive(Debug)]
pub(crate) struct Port {
    backend: Mutex<Arc<dyn Backend>>,
    cache: Mutex<Cache>,
}

impl Default for Port {
    fn default() -> Self {
        Self {
            backend: Mutex::new(Arc::new(crate::integrations::linear::port::Daemon)),
            cache: Mutex::default(),
        }
    }
}

#[derive(Debug, Default)]
struct Cache {
    /// The callers that listed issues.
    listed: HashSet<String>,
    /// The accounts each team was seen in: the user's identities may share
    /// one (ADR 0111 refuses to guess between them).
    teams: HashMap<String, BTreeSet<String>>,
    /// Each state seen, by id.
    states: HashMap<String, WorkflowState>,
}

impl Port {
    /// Puts `backend` behind the port (phase 14; the tests' double).
    #[cfg(test)]
    pub(crate) fn connect(&self, backend: Arc<dyn Backend>) {
        *lock(&self.backend) = backend;
    }

    fn backend(&self) -> Arc<dyn Backend> {
        Arc::clone(&lock(&self.backend))
    }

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

    fn seen_metadata(&self, account: &str, metadata: &Metadata) {
        self.seen_teams(account, metadata.teams.iter().map(|team| team.id.clone()));
        let mut cache = lock(&self.cache);
        for state in &metadata.states {
            cache.states.insert(state.id.clone(), state.clone());
        }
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
fn accounts(
    shared: &Shared,
    backend: &dyn Backend,
    named: Option<&str>,
) -> Result<Vec<String>, Value> {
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
    backend: &dyn Backend,
    accounts: Vec<String>,
    issue: &str,
) -> Result<(String, Issue), IssueLookupFailure> {
    if accounts.is_empty() {
        return Err(IssueLookupFailure::Backend(Trouble::NotConnected));
    }
    let mut found = Vec::new();
    for account in accounts {
        match backend.lookup(shared, &account, issue).await {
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
    backend: &dyn Backend,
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
pub(super) async fn list_issues(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearListIssues,
) -> Value {
    let port = port(shared);
    let backend = port.backend();
    let accounts = match accounts(shared, &*backend, args.account_id.as_deref()) {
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
    lock(&port.cache).listed.insert(caller(origin));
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
pub(super) async fn get_issue(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearGetIssue,
) -> Value {
    let port = port(shared);
    let backend = port.backend();
    let reachable = match accounts(shared, &*backend, args.account_id.as_deref()) {
        Ok(reachable) => reachable,
        Err(answer) => return answer,
    };
    let (account, issue_id) = if let [account] = reachable.as_slice() {
        (account.clone(), args.issue_id.clone())
    } else {
        match lookup_issue(shared, &*backend, reachable, &args.issue_id).await {
            Ok((account, found)) => (account, found.id),
            Err(why) => return lookup_refusal(why, &args.issue_id, origin),
        }
    };
    let mut issue = match backend.issue(shared, &account, &issue_id).await {
        Ok(Some(issue)) => issue,
        Ok(None) => return trouble(Trouble::NotFound, origin),
        Err(problem) => return trouble(problem, origin),
    };
    port.seen_teams(&account, [issue.team_id.clone()]);
    issue.description = issue.description.map(|text| clamp(&text, DESCRIPTION_MAX));
    let mut comments = std::mem::take(&mut issue.comments);
    let mut budget = MAX_AGENT_PAYLOAD_CHARS.saturating_sub(json!(issue).to_string().len());
    let total = comments.len();
    let mut kept = Vec::new();
    while let Some(comment) = comments.pop() {
        let size = json!(comment).to_string().len();
        if size > budget {
            break;
        }
        budget -= size;
        kept.push(comment);
    }
    kept.reverse();
    let omitted = total - kept.len();
    issue.comments = kept;
    json!({
        "status": "ok",
        "message": "The issue, its description and its latest comments.",
        "issue": issue,
        "omittedComments": omitted,
    })
}

fn clamp(text: &str, limit: usize) -> String {
    ensemblr_control::fit::head(text, limit).text
}

/// `linear_get_metadata`: the states, teams, users, projects and labels,
/// in that order of priority, and who each account is.
pub(super) async fn get_metadata(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearGetMetadata,
) -> Value {
    let port = port(shared);
    let backend = port.backend();
    let accounts = match accounts(shared, &*backend, args.account_id.as_deref()) {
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

/// `all` as `linear_get_metadata` answers it, cut to the agent's payload;
/// `truncated` when Linear or the cut left rows out.
fn metadata_answer(all: &Metadata, viewer: &[Value]) -> Value {
    let mut budget = MAX_AGENT_PAYLOAD_CHARS;
    let mut cut = all.truncated;
    let mut take = |rows: Vec<Value>| {
        let mut kept = Vec::new();
        for row in rows {
            let size = row.to_string().len() + 1;
            if size > budget {
                cut = true;
                break;
            }
            budget -= size;
            kept.push(row);
        }
        kept
    };
    let rows = |rows: &[Named]| rows.iter().map(|row| json!(row)).collect::<Vec<_>>();
    let states = take(all.states.iter().map(|row| json!(row)).collect());
    let teams = take(rows(&all.teams));
    let users = take(rows(&all.users));
    let projects = take(rows(&all.projects));
    let labels = take(rows(&all.labels));
    let message = if cut {
        "Use these ids, not names, in every Linear write. Some lists are cut: \
         one you need may be missing; ask the user for its id."
    } else {
        "Use these ids, not names, in every Linear write."
    };
    json!({
        "status": "ok",
        "message": message,
        "states": states,
        "teams": teams,
        "users": users,
        "projects": projects,
        "labels": labels,
        "viewer": viewer,
        "truncated": cut,
    })
}

/// `linear_create_comment`.
pub(super) async fn create_comment(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearCreateComment,
) -> Value {
    let backend = port(shared).backend();
    let (account, issue) = match find_issue(
        shared,
        &*backend,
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
pub(super) async fn create_issue(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearCreateIssue,
) -> Value {
    let port = port(shared);
    let backend = port.backend();
    let connected = backend.accounts(shared);
    if connected.is_empty() {
        return not_connected();
    }
    let refused = |message: String| answer("refused", format!("{message} Nothing was filed."));
    let metadata = origin.spelling.tool("linear_get_metadata");
    let (listed, team_accounts, state) = {
        let cache = lock(&port.cache);
        (
            cache.listed.contains(&caller(origin)),
            // An account signed out since the team was seen isn't one to
            // choose between.
            cache
                .teams
                .get(&args.team_id)
                .map(|seen| {
                    seen.iter()
                        .filter(|account| connected.contains(account))
                        .cloned()
                        .collect::<BTreeSet<_>>()
                })
                .filter(|accounts| !accounts.is_empty()),
            args.state_id
                .as_ref()
                .map(|state| cache.states.get(state).cloned()),
        )
    };
    if !listed {
        return refused(format!(
            "Search for the issue first with `{}`: a duplicate can't be deleted from here.",
            origin.spelling.tool("linear_list_issues")
        ));
    }
    let Some(accounts) = team_accounts else {
        return refused(format!(
            "Ensemblr doesn't know the team `{}`. Read the teams with `{metadata}` and use one \
             of their ids.",
            args.team_id
        ));
    };
    let account = match (&args.account_id, accounts.len()) {
        (Some(named), _) if accounts.contains(named) => named.clone(),
        (Some(_), _) => {
            let known = accounts.into_iter().collect::<Vec<_>>().join("`, `");
            return refused(format!(
                "The team `{}` is in the account `{known}`, not the one named. Leave \
                 `accountId` out, or name that one.",
                args.team_id
            ));
        }
        (None, 1) => accounts.into_iter().next().unwrap_or_default(),
        (None, _) => {
            return refused(format!(
                "The team `{}` is in more than one connected account. Name the `accountId` \
                 to use.",
                args.team_id
            ));
        }
    };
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
            "message": format!("Filed {}.", issue.identifier),
            "issue": issue,
        }),
        Err(problem) => trouble(problem, origin),
    }
}

/// `linear_update_issue`, after the rules: never to a completed or
/// canceled state, nor one the cache can't classify.
pub(super) async fn update_issue(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: &LinearUpdateIssue,
) -> Value {
    let port = port(shared);
    let backend = port.backend();
    let (account, issue) = match find_issue(
        shared,
        &*backend,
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
            state_refusal(shared, port, &*backend, &account, &issue, state, origin).await
    {
        return refusal;
    }
    let change = Change {
        state_id: args.state_id.clone(),
        assignee_id: args.assignee_id.clone(),
        priority: args.priority,
        title: args.title.clone(),
        description: args.description.clone(),
    };
    match backend.update(shared, &account, &issue.id, &change).await {
        Ok(issue) => json!({
            "status": "ok",
            "message": format!("Updated {}.", issue.identifier),
            "issue": issue,
        }),
        Err(problem) => trouble(problem, origin),
    }
}

/// Why `state` may not be `issue`'s next one, if it may not.
async fn state_refusal(
    shared: &Arc<Shared>,
    port: &Port,
    backend: &dyn Backend,
    account: &str,
    issue: &Issue,
    state: &str,
    origin: &Origin,
) -> Option<Value> {
    let cached = || lock(&port.cache).states.get(state).cloned();
    let mut known = cached();
    if known.is_none() {
        // Not seen yet: read the account's states once.
        if let Ok(metadata) = backend.metadata(shared, account).await {
            port.seen_metadata(account, &metadata);
        }
        known = cached();
    }
    let metadata = origin.spelling.tool("linear_get_metadata");
    let Some(known) = known.filter(|known| known.kind.is_some()) else {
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
    let open: Vec<Value> = lock(&port.cache)
        .states
        .values()
        .filter(|other| {
            other.team_id == issue.team_id
                && other
                    .kind
                    .as_deref()
                    .is_some_and(|kind| !TERMINAL_TYPES.contains(&kind))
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

/// `getLinkedIssue` (`/invoke` only): the Linear issue the caller's
/// Workspace was created from, or `null` when there is none or Linear
/// can't be read. The Workspace names the organization; this Machine's
/// account for it reads the issue.
pub(super) async fn linked_issue(shared: &Arc<Shared>, origin: &Origin) -> Value {
    let Some(workspace) = origin.workspace else {
        return json!({ "issue": null });
    };
    let linked = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .and_then(|entry| match &entry.workspace.source {
            Source::Issue {
                url,
                tracker: Tracker::Linear(reference),
                ..
            } => Some((url.clone(), reference.clone())),
            _ => None,
        });
    let Some((url, reference)) = linked else {
        return json!({ "issue": null });
    };
    let backend = port(shared).backend();
    let accounts = backend
        .account_for(shared, reference.organization.as_str())
        .map_or_else(|| backend.accounts(shared), |account| vec![account]);
    for account in accounts {
        if let Ok(Some(issue)) = backend
            .issue(shared, &account, reference.issue.as_str())
            .await
        {
            return json!({
                "issue": {
                    "identifier": issue.identifier,
                    "title": issue.title,
                    "description": issue.description.map(|text| clamp(&text, DESCRIPTION_MAX)),
                    "url": issue.url.unwrap_or(url),
                    "accountId": account,
                }
            });
        }
    }
    json!({ "issue": null })
}

/// The in-memory double the tests put behind the port.
#[cfg(test)]
pub(crate) mod double;
