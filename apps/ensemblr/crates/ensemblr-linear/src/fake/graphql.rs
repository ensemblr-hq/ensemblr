//! The fake's GraphQL: each operation of [`crate::queries`] by name, over
//! the organization whose token the request carries.

use std::collections::BTreeSet;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse as _, Response};
use serde_json::{Value, json};

use super::{Failure, Fake, Issue, Organization, Recorded, Team, lock, status};
use crate::queries::{COMMENTS_PAGE, DETAIL_COMMENTS};

/// How much later the fake's complexity budget resets than its request budget.
const COMPLEXITY_RESET_LAG: i64 = 60_000;

/// A team's states: name, workflow type, and the id's suffix.
const STATES: [(&str, &str, &str); 7] = [
    ("Backlog", "backlog", "backlog"),
    ("Todo", "unstarted", "todo"),
    ("In Progress", "started", "in-progress"),
    ("In Review", "started", "in-review"),
    ("Done", "completed", "done"),
    ("Canceled", "canceled", "canceled"),
    ("Duplicate", "duplicate", "duplicate"),
];

/// An organization as the fake keeps it.
#[derive(Debug)]
pub(super) struct Org {
    pub(super) data: Organization,
    pub(super) issues: Vec<Held>,
    /// Its projects, each an id and a name.
    pub(super) projects: Vec<(String, String)>,
    /// Whether its labels go on past `Metadata`'s page.
    pub(super) more_labels: bool,
}

/// An issue with what only the fake's GraphQL changes.
#[derive(Debug)]
pub(super) struct Held {
    pub(super) data: Issue,
    pub(super) state_id: Option<String>,
    pub(super) assignee: Option<String>,
    pub(super) description: Option<String>,
    pub(super) comments: Vec<(String, String)>,
    pub(super) archived: bool,
    /// The id of its parent issue.
    pub(super) parent: Option<String>,
    /// Original linked by a duplicate relation.
    pub(super) duplicate_of: Option<String>,
}

impl Org {
    /// Keeps the seeded organization `data`, turns its issues into editable rows
    /// and lists the projects they are in.
    pub(super) fn new(mut data: Organization) -> Self {
        let issues = std::mem::take(&mut data.issues)
            .into_iter()
            .map(|data| Held {
                data,
                state_id: None,
                assignee: None,
                description: None,
                comments: Vec::new(),
                archived: false,
                parent: None,
                duplicate_of: None,
            })
            .collect::<Vec<_>>();
        let named: BTreeSet<(String, String)> = issues
            .iter()
            .filter_map(|held| held.data.project.clone())
            .collect();
        Self {
            data,
            issues,
            projects: named.into_iter().collect(),
            more_labels: false,
        }
    }

    fn team(&self, id: &str) -> Option<&Team> {
        self.data.teams.iter().find(|team| team.id == id)
    }

    fn state(held: &Held) -> Value {
        let team = &held.data.team_id;
        if let Some(name) = &held.data.state_name {
            return json!({"id": format!("{team}-{name}"), "name": name, "type": held.data.state_type});
        }
        let named = |(name, kind, suffix): (&str, &str, &str)| json!({"id": format!("{team}-{suffix}"), "name": name, "type": kind});
        held.state_id
            .as_ref()
            .and_then(|id| STATES.into_iter().find(|(_, _, suffix)| *id == format!("{team}-{suffix}")))
            .or_else(|| STATES.into_iter().find(|(_, kind, _)| *kind == held.data.state_type))
            .map_or_else(
                || json!({"id": format!("{team}-{}", held.data.state_type), "name": held.data.state_type, "type": held.data.state_type}),
                named,
            )
    }

    /// Returns the GraphQL row for `held`, including its archive state.
    fn row(&self, held: &Held) -> Value {
        let issue = &held.data;
        let key = self
            .team(&issue.team_id)
            .map_or("", |team| team.key.as_str());
        let assignee = held.assignee.as_ref().map(|id| {
            let name = if *id == self.data.viewer.0 {
                self.data.viewer.1.clone()
            } else {
                id.clone()
            };
            json!({"id": id, "name": name})
        });
        json!({
            "id": issue.id,
            "identifier": issue.identifier,
            "title": issue.title,
            "priority": issue.priority,
            "url": format!("https://linear.app/{}/issue/{}", self.data.url_key, issue.identifier),
            "branchName": issue.identifier.to_lowercase(),
            "updatedAt": issue.updated_at,
            "state": Self::state(held),
            "team": {"id": issue.team_id, "key": key},
            "assignee": assignee,
            "project": issue.project.as_ref().map(|(id, name)| json!({"id": id, "name": name})),
            "archivedAt": held.archived.then_some(&held.data.updated_at),
            "trashed": false,
        })
    }

    /// Returns the row of `held` with the issue it is a sub-issue of, as
    /// `IssueLookup` asks for it.
    fn row_with_parent(&self, held: &Held) -> Value {
        let parent = held.parent.as_ref().and_then(|id| {
            self.issues
                .iter()
                .find(|other| other.data.id == *id)
                .map(|other| json!({"id": other.data.id, "identifier": other.data.identifier}))
        });
        let mut row = self.row(held);
        if let Some(fields) = row.as_object_mut() {
            fields.insert("parent".to_owned(), json!(parent));
        }
        row
    }

    /// Returns `held` as an issue's detail, its row with what only a detail has.
    fn detail(&self, held: &Held) -> Value {
        let mut row = self.row_with_parent(held);
        if let Some(fields) = row.as_object_mut() {
            fields.insert("description".to_owned(), json!(held.description));
            fields.insert("cycle".to_owned(), Value::Null);
            fields.insert(
                "comments".to_owned(),
                self.comments(held, 0, DETAIL_COMMENTS),
            );
        }
        row
    }

    /// `first` of `held`'s comments from `from`, a connection whose
    /// cursor is the index after its last.
    fn comments(&self, held: &Held, from: usize, first: usize) -> Value {
        let end = held.comments.len().min(from.saturating_add(first));
        let nodes: Vec<Value> = held
            .comments
            .get(from..end)
            .unwrap_or_default()
            .iter()
            .map(|(id, body)| {
                json!({"id": id, "body": body, "createdAt": "2026-10-01T00:00:00.000Z",
                       "user": {"name": self.data.viewer.1}})
            })
            .collect();
        json!({
            "nodes": nodes,
            "pageInfo": {"hasNextPage": end < held.comments.len(), "endCursor": end.to_string()},
        })
    }

    fn find(&self, id: &str) -> Option<usize> {
        self.issues
            .iter()
            .position(|held| held.data.id == id || held.data.identifier == id)
    }
}

/// Answers the fake GraphQL request from `body` as the account in `headers`,
/// recording it on the fake server.
pub(super) async fn answer(State(fake): State<Fake>, headers: HeaderMap, body: Bytes) -> Response {
    let request: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let operation = request
        .get("operationName")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let variables = request.get("variables").cloned().unwrap_or(Value::Null);
    let (failure, answered) = {
        let mut world = lock(&fake);
        let org = world.bearer(&headers);
        world.requests.push(Recorded {
            path: "/graphql".to_owned(),
            operation: Some(operation.clone()),
            organization: org.clone(),
            variables: variables.clone(),
        });
        let Some(org) = org else {
            return error(StatusCode::UNAUTHORIZED, "AUTHENTICATION_ERROR");
        };
        let failure = world.failures.get(&org).copied();
        let answered = world
            .orgs
            .iter_mut()
            .find(|held| held.data.id == org)
            .map(|held| dispatch(held, &operation, &variables, failure));
        (failure, answered)
    };
    match failure {
        Some(Failure::Http500) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        Some(Failure::Auth) => return error(StatusCode::UNAUTHORIZED, "AUTHENTICATION_ERROR"),
        Some(Failure::RateLimited { reset_at_ms }) => {
            let body = json!({"errors": [{"message": "Rate limit exceeded", "extensions": {"code": "RATELIMITED"}}]});
            return (
                StatusCode::BAD_REQUEST,
                [
                    ("X-RateLimit-Requests-Remaining", "0".to_owned()),
                    ("X-RateLimit-Requests-Reset", reset_at_ms.to_string()),
                    ("X-RateLimit-Complexity-Remaining", "100".to_owned()),
                    (
                        "X-RateLimit-Complexity-Reset",
                        reset_at_ms.saturating_add(COMPLEXITY_RESET_LAG).to_string(),
                    ),
                ],
                axum::Json(body),
            )
                .into_response();
        }
        Some(Failure::InvalidDeltaCursor)
            if operation == "IssuesDelta"
                && variables.get("after").is_some_and(Value::is_string) =>
        {
            return status(
                StatusCode::BAD_REQUEST,
                json!({
                    "data": {"issues": null},
                    "errors": [{"extensions": {"code": "INVALID_INPUT"}}]
                }),
            );
        }
        Some(Failure::PartialDeltaAfterFirstPage | Failure::InvalidDeltaCursor) | None => {}
    }
    answered.unwrap_or_else(|| error(StatusCode::UNAUTHORIZED, "AUTHENTICATION_ERROR"))
}

fn error(code: StatusCode, extension: &str) -> Response {
    status(
        code,
        json!({"errors": [{"message": "refused", "extensions": {"code": extension}}]}),
    )
}

fn data(value: &Value) -> Response {
    status(StatusCode::OK, json!({ "data": value }))
}

/// Returns the fake organization's response to `operation` and `variables`,
/// including partial data when the specified `failure` applies.
fn dispatch(
    org: &mut Org,
    operation: &str,
    variables: &Value,
    failure: Option<Failure>,
) -> Response {
    match operation {
        "Viewer" => data(&json!({
            "viewer": {"id": org.data.viewer.0, "name": org.data.viewer.1},
            "organization": {"id": org.data.id, "name": org.data.name, "urlKey": org.data.url_key},
        })),
        "Metadata" => data(&metadata(org)),
        "IssuesDelta"
            if failure == Some(Failure::PartialDeltaAfterFirstPage)
                && variables.get("after").is_some_and(Value::is_string) =>
        {
            status(
                StatusCode::OK,
                json!({
                    "data": page(org, variables),
                    "errors": [{"message": "Could not resolve assignee"}],
                }),
            )
        }
        "IssuesPage" | "IssuesDelta" => data(&page(org, variables)),
        "ReadyTeams" => data(&ready_teams(org, variables)),
        "ReadyProjects" => data(&ready_projects(org, variables)),
        "ReadyStates" => data(&ready_states(org, variables)),
        "ReadyIssues" => data(&ready(org, variables)),
        "SearchIssues" => data(&search(org, variables)),
        "IssueDetail" | "IssueLookup" => one_issue(org, operation, variables),
        "IssueComments" => data(&comment_list(org, variables)),
        "IssueUpdate" => update(org, variables),
        "IssueRelationCreate" => relation(org, variables),
        "IssueDuplicateRelations" => duplicate_relations(org, variables),
        "CommentCreate" => create_comment(org, variables),
        "IssueCreate" => create(org, variables),
        _ => error(StatusCode::BAD_REQUEST, "GRAPHQL_VALIDATION_FAILED"),
    }
}

/// Returns the `IssueDuplicateRelations` data: the original that `org`'s
/// issue named by `variables` duplicates, if it duplicates one.
fn duplicate_relations(org: &Org, variables: &Value) -> Response {
    let found = variables
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| org.find(id));
    let original = found.and_then(|at| org.issues.get(at)?.duplicate_of.as_deref());
    let nodes: Vec<Value> = original
        .map(|id| json!({"type":"duplicate","relatedIssue":{"id":id}}))
        .into_iter()
        .collect();
    data(
        &json!({"issue":{"relations":{"nodes":nodes,"pageInfo":{"hasNextPage":false,"endCursor":null}}}}),
    )
}

/// Returns the `SearchIssues` data: at most `first` of `org`'s issues whose
/// title or identifier holds the `term` of `variables`, whatever its case.
fn search(org: &Org, variables: &Value) -> Value {
    let term = variables
        .get("term")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let first =
        usize::try_from(variables.get("first").and_then(Value::as_u64).unwrap_or(50)).unwrap_or(50);
    let hits: Vec<Value> = org
        .issues
        .iter()
        .filter(|held| {
            held.data.title.to_lowercase().contains(&term)
                || held.data.identifier.to_lowercase().contains(&term)
        })
        .take(first)
        .map(|held| org.row(held))
        .collect();
    json!({"searchIssues": {"nodes": hits}})
}

/// Returns the response to `operation`, `IssueLookup` or `IssueDetail`, for
/// the issue of `org` that the `id` of `variables` names: its row or its
/// detail, and an `INVALID_INPUT` error when there is none.
fn one_issue(org: &Org, operation: &str, variables: &Value) -> Response {
    match variables
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| org.find(id))
        .and_then(|at| org.issues.get(at))
    {
        Some(held) if operation == "IssueLookup" => {
            data(&json!({"issue": org.row_with_parent(held)}))
        }
        Some(held) => data(&json!({"issue": org.detail(held)})),
        None => status(
            StatusCode::OK,
            json!({"data": {"issue": null},
                   "errors": [{"message": "Entity not found", "extensions": {"code": "INVALID_INPUT"}}]}),
        ),
    }
}

/// Returns the `IssueComments` data: the page of the comments of the issue
/// that the `id` of `variables` names in `org`, from its `after` cursor, and a
/// `null` issue when there is none.
fn comment_list(org: &Org, variables: &Value) -> Value {
    let from = variables
        .get("after")
        .and_then(Value::as_str)
        .and_then(|cursor| cursor.parse().ok())
        .unwrap_or(0);
    let comments = variables
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| org.find(id))
        .and_then(|at| org.issues.get(at))
        .map(|held| json!({"comments": org.comments(held, from, COMMENTS_PAGE)}));
    json!({ "issue": comments })
}

/// Returns the response to `CommentCreate`: adds the body of the `input` of
/// `variables` to the issue of `org` it names, or answers `INVALID_INPUT`.
fn create_comment(org: &mut Org, variables: &Value) -> Response {
    let input = variables.get("input").unwrap_or(&Value::Null);
    let issue = input
        .get("issueId")
        .and_then(Value::as_str)
        .and_then(|id| org.find(id))
        .and_then(|at| org.issues.get_mut(at));
    let Some(held) = issue else {
        return error(StatusCode::OK, "INVALID_INPUT");
    };
    let id = format!("comment-{}", held.comments.len() + 1);
    let body = input
        .get("body")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    held.comments.push((id.clone(), body));
    data(&json!({"commentCreate": {"success": true, "comment": {"id": id}}}))
}

/// Returns the answer to a query for the teams with their states, the people,
/// the projects and the labels of `org`.
fn metadata(org: &Org) -> Value {
    let teams: Vec<Value> = org
        .data
        .teams
        .iter()
        .map(|team| {
            let states: Vec<Value> = STATES
                .iter()
                .zip(0_u8..)
                .map(|((name, kind, suffix), position)| {
                    json!({"id": format!("{}-{suffix}", team.id), "name": name, "type": kind,
                           "position": f64::from(position)})
                })
                .collect();
            json!({"id": team.id, "key": team.key, "name": team.name, "states": {"nodes": states}})
        })
        .collect();
    let projects: Vec<Value> = org
        .projects
        .iter()
        .map(|(id, name)| json!({"id": id, "name": name}))
        .collect();
    let viewer = json!({"id": org.data.viewer.0, "name": org.data.viewer.1});
    let last = json!({"hasNextPage": false});
    json!({
        "viewer": viewer,
        "teams": {"nodes": teams, "pageInfo": last},
        "users": {"nodes": [viewer], "pageInfo": last},
        "projects": {"nodes": projects, "pageInfo": last},
        "issueLabels": {"nodes": [], "pageInfo": {"hasNextPage": org.more_labels}},
    })
}

/// Returns the page of the organization’s rows that matches the query variables.
/// Returns the page requested by `variables` for `org`. Deltas page in
/// ascending timestamp order and include archived issues.
fn page(org: &Org, variables: &Value) -> Value {
    let kinds: Option<Vec<&str>> = variables
        .pointer("/filter/state/type/in")
        .and_then(Value::as_array)
        .map(|kinds| kinds.iter().filter_map(Value::as_str).collect());
    let team = variables
        .pointer("/filter/team/id/eq")
        .and_then(Value::as_str);
    let since = variables.get("since").and_then(Value::as_str);
    let mut matching: Vec<&Held> = org
        .issues
        .iter()
        .filter(|held| {
            kinds
                .as_ref()
                .is_none_or(|kinds| kinds.contains(&held.data.state_type.as_str()))
        })
        .filter(|held| team.is_none_or(|team| held.data.team_id == team))
        .filter(|held| {
            since.map_or(!held.archived, |since| {
                held.data.updated_at.as_str() >= since
            })
        })
        .collect();
    if since.is_some() {
        matching.sort_by(|a, b| a.data.updated_at.cmp(&b.data.updated_at));
    } else {
        matching.sort_by(|a, b| b.data.updated_at.cmp(&a.data.updated_at));
    }
    let after = variables
        .get("after")
        .and_then(Value::as_str)
        .and_then(|cursor| cursor.parse::<usize>().ok())
        .unwrap_or(0);
    let first =
        usize::try_from(variables.get("first").and_then(Value::as_u64).unwrap_or(50)).unwrap_or(50);
    let first = if since.is_some() { 50 } else { first };
    let end = (after + first).min(matching.len());
    let nodes: Vec<Value> = matching
        .get(after..end)
        .unwrap_or_default()
        .iter()
        .map(|held| org.row(held))
        .collect();
    json!({"issues": {"nodes": nodes, "pageInfo": {
        "hasNextPage": end < matching.len(),
        "endCursor": end.to_string(),
    }}})
}

/// `org`'s answer to `ReadyTeams`: a page of the teams `filter` names.
fn ready_teams(org: &Org, variables: &Value) -> Value {
    let named = org
        .data
        .teams
        .iter()
        .filter(|team| any_of(variables.get("filter"), &team.id, "key", &team.key))
        .map(|team| json!({"id": team.id, "key": team.key}))
        .collect();
    json!({"teams": listed(named, variables, 50)})
}

/// `org`'s answer to `ReadyProjects`: a page of the projects `filter` names.
fn ready_projects(org: &Org, variables: &Value) -> Value {
    let named = org
        .projects
        .iter()
        .filter(|(id, name)| any_of(variables.get("filter"), id, "name", name))
        .map(|(id, name)| {
            let teams: BTreeSet<&str> = org
                .issues
                .iter()
                .filter(|held| held.data.project.as_ref().is_some_and(|(at, _)| at == id))
                .map(|held| held.data.team_id.as_str())
                .collect();
            let teams: Vec<Value> = teams.into_iter().map(|id| json!({ "id": id })).collect();
            json!({"id": id, "name": name, "teams": {"nodes": teams}})
        })
        .collect();
    json!({"projects": listed(named, variables, 50)})
}

/// `org`'s answer to `ReadyStates`: the first status `filter` keeps, of its
/// teams' usual ones and those its issues are in.
fn ready_states(org: &Org, variables: &Value) -> Value {
    let filter = variables.get("filter").unwrap_or(&Value::Null);
    let teams = filter.pointer("/team/id/in").and_then(Value::as_array);
    let marker = filter
        .pointer("/name/eqIgnoreCase")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let closed: Vec<&str> = filter
        .pointer("/type/nin")
        .and_then(Value::as_array)
        .map(|kinds| kinds.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let asked = |team: &str| teams.is_some_and(|ids| ids.iter().any(|id| id == team));
    let kept = |name: &str, kind: &str| name.to_lowercase() == marker && !closed.contains(&kind);
    let usual = org
        .data
        .teams
        .iter()
        .filter(|team| asked(&team.id))
        .any(|_| STATES.iter().any(|(name, kind, _)| kept(name, kind)));
    let custom = org
        .issues
        .iter()
        .filter(|held| asked(&held.data.team_id))
        .any(|held| {
            let name = held.data.state_name.as_deref();
            name.is_some_and(|name| kept(name, &held.data.state_type))
        });
    let nodes: Vec<Value> = (usual || custom)
        .then(|| json!({"id": "state"}))
        .into_iter()
        .collect();
    json!({"workflowStates": {"nodes": nodes}})
}

/// The page of `nodes` after the cursor of `variables`, `first` long.
fn listed(nodes: Vec<Value>, variables: &Value, first: usize) -> Value {
    let after = variables
        .get("after")
        .and_then(Value::as_str)
        .and_then(|cursor| cursor.parse::<usize>().ok())
        .unwrap_or(0);
    let (end, all) = (after + first, nodes.len());
    let page: Vec<Value> = nodes.into_iter().skip(after).take(first).collect();
    json!({"nodes": page, "pageInfo": {
        "hasNextPage": end < all,
        "endCursor": end.min(all).to_string(),
    }})
}

/// `org`'s answer to `ReadyIssues`: a page of the unarchived issues `filter`
/// keeps, oldest update first.
fn ready(org: &Org, variables: &Value) -> Value {
    let filter = variables.get("filter").unwrap_or(&Value::Null);
    let has_id = |term: &Value, container: &str, id: Option<&str>| {
        term.get(container).is_none_or(|narrowed| {
            let ids = narrowed.pointer("/id/in").and_then(Value::as_array);
            ids.is_some_and(|ids| id.is_some() && ids.iter().any(|named| named.as_str() == id))
        })
    };
    let marker = filter
        .pointer("/state/name/eqIgnoreCase")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_lowercase();
    let closed: Vec<&str> = filter
        .pointer("/state/type/nin")
        .and_then(Value::as_array)
        .map(|kinds| kinds.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let mut matching: Vec<&Held> = org
        .issues
        .iter()
        .filter(|held| !held.archived && !closed.contains(&held.data.state_type.as_str()))
        .filter(|held| {
            Org::state(held)
                .get("name")
                .and_then(Value::as_str)
                .is_some_and(|name| name.to_lowercase() == marker)
        })
        .filter(|held| {
            let project = held.data.project.as_ref().map(|(id, _)| id.as_str());
            let terms = filter.get("or").and_then(Value::as_array);
            terms.into_iter().flatten().any(|term| {
                let itself = term.pointer("/id/in").and_then(Value::as_array);
                itself.is_none_or(|ids| ids.iter().any(|id| id == held.data.id.as_str()))
                    && has_id(term, "team", Some(&held.data.team_id))
                    && has_id(term, "project", project)
            })
        })
        .collect();
    matching.sort_by(|a, b| a.data.updated_at.cmp(&b.data.updated_at));
    let rows = matching.into_iter().map(|held| org.row(held)).collect();
    json!({"issues": listed(rows, variables, 100)})
}

/// Whether the `or` of `filter` keeps something of `id` whose `field` reads
/// `value`: by an `id in` term or a `field eqIgnoreCase` term.
fn any_of(filter: Option<&Value>, id: &str, field: &str, value: &str) -> bool {
    let terms = filter
        .and_then(|filter| filter.get("or"))
        .and_then(Value::as_array);
    terms.into_iter().flatten().any(|term| {
        let named = term
            .pointer("/id/in")
            .and_then(Value::as_array)
            .is_some_and(|ids| ids.iter().any(|named| named.as_str() == Some(id)));
        named
            || term
                .pointer(&format!("/{field}/eqIgnoreCase"))
                .and_then(Value::as_str)
                .is_some_and(|named| named.to_lowercase() == value.to_lowercase())
    })
}

/// Applies an `IssueUpdate`'s `variables` to `org` and returns the issue. A
/// parent that is unknown, or is the issue's own sub-issue, is refused.
fn update(org: &mut Org, variables: &Value) -> Response {
    let Some(at) = variables
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| org.find(id))
    else {
        return error(StatusCode::OK, "INVALID_INPUT");
    };
    let input = variables.get("input").unwrap_or(&Value::Null);
    if let Some(parent) = input.get("parentId").and_then(Value::as_str)
        && org
            .issues
            .iter()
            .find(|held| held.data.id == parent)
            .is_none_or(|held| {
                held.parent.as_deref() == org.issues.get(at).map(|own| own.data.id.as_str())
            })
    {
        return error(StatusCode::OK, "INVALID_INPUT");
    }
    {
        let Some(held) = org.issues.get_mut(at) else {
            return error(StatusCode::OK, "INVALID_INPUT");
        };
        let team = held.data.team_id.clone();
        if let Some(state) = input.get("stateId").and_then(Value::as_str) {
            let Some((_, kind, _)) = STATES
                .into_iter()
                .find(|(_, _, suffix)| state == format!("{team}-{suffix}"))
            else {
                return error(StatusCode::OK, "INVALID_INPUT");
            };
            if kind == "duplicate" && held.duplicate_of.is_none() {
                return error(StatusCode::OK, "INVALID_INPUT");
            }
            held.state_id = Some(state.to_owned());
            kind.clone_into(&mut held.data.state_type);
        }
        if let Some(title) = input.get("title").and_then(Value::as_str) {
            title.clone_into(&mut held.data.title);
        }
        if let Some(description) = input.get("description").and_then(Value::as_str) {
            held.description = Some(description.to_owned());
        }
        if let Some(priority) = input.get("priority").and_then(Value::as_u64) {
            held.data.priority = u8::try_from(priority).unwrap_or(0);
        }
        if let Some(parent) = input.get("parentId") {
            held.parent = parent.as_str().map(str::to_owned);
        }
        if let Some(assignee) = input.get("assigneeId") {
            held.assignee = assignee.as_str().map(str::to_owned);
        }
    }
    let Some(held) = org.issues.get(at) else {
        return error(StatusCode::OK, "INVALID_INPUT");
    };
    let issue = org.detail(held);
    data(&json!({"issueUpdate": {"success": true, "issue": issue}}))
}

/// Files an issue in the fake organization from the supplied mutation variables.
fn create(org: &mut Org, variables: &Value) -> Response {
    let input = variables.get("input").unwrap_or(&Value::Null);
    let team_id = input.get("teamId").and_then(Value::as_str).unwrap_or("");
    let Some(team) = org.team(team_id).cloned() else {
        return error(StatusCode::OK, "INVALID_INPUT");
    };
    let number = org
        .issues
        .iter()
        .filter(|held| held.data.team_id == team.id)
        .count()
        + 1;
    let held = Held {
        data: Issue {
            id: format!("{}-new-{number}", team.id),
            identifier: format!("{}-{number}", team.key),
            team_id: team.id.clone(),
            title: input
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
            state_type: "unstarted".to_owned(),
            state_name: None,
            project: None,
            priority: 0,
            updated_at: "2026-10-26T12:00:00.000Z".to_owned(),
        },
        state_id: input
            .get("stateId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        assignee: input
            .get("assigneeId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        description: input
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_owned),
        comments: Vec::new(),
        archived: false,
        parent: None,
        duplicate_of: None,
    };
    let row = org.row(&held);
    org.issues.push(held);
    data(&json!({"issueCreate": {"success": true, "issue": row}}))
}

/// Links the duplicate and original ids in `variables` within `org`, returning success or an input refusal.
fn relation(org: &mut Org, variables: &Value) -> Response {
    let input = &variables["input"];
    let source = input["issueId"].as_str().and_then(|id| org.find(id));
    let target = input["relatedIssueId"].as_str().and_then(|id| org.find(id));
    match (source, target) {
        (Some(source), Some(target)) if source != target && input["type"] == "duplicate" => {
            let original = org.issues.get(target).map(|held| held.data.id.clone());
            let Some(held) = org.issues.get_mut(source) else {
                return error(StatusCode::OK, "INVALID_INPUT");
            };
            held.duplicate_of = original;
            data(&json!({"issueRelationCreate": {"success": true}}))
        }
        _ => error(StatusCode::OK, "INVALID_INPUT"),
    }
}
