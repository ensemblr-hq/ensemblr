//! A GitLab issue in full: the issue, its notes page by page, its project,
//! the user's level on it and its members.

use ensemblr_core::forge::Forge;
use ensemblr_protocol::{
    ForgeIssueDetail, ForgeIssueRefusal, ForgeIssueRights, IssueComment, IssueDetail, NamedChoice,
};
use serde::Deserialize;

use super::super::call::{self, Ask, Miss};
use super::super::index;
use super::super::rows::{GitlabIssue, Issue, User, people};
use super::{PAGES, Read, Target, joined};

/// The lowest access level that edits any issue of a project: Planner.
const EDITS_ANY: u64 = 15;

#[derive(Deserialize)]
struct Full {
    #[serde(flatten)]
    issue: GitlabIssue,
    project_id: u64,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    author: Option<User>,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default)]
    due_date: Option<String>,
}

#[derive(Deserialize)]
struct Note {
    id: u64,
    body: String,
    created_at: String,
    #[serde(default)]
    author: Option<User>,
    #[serde(default)]
    system: bool,
}

#[derive(Default, Deserialize)]
struct Project {
    #[serde(default)]
    archived: bool,
}

#[derive(Default, Deserialize)]
struct Member {
    #[serde(default)]
    access_level: u64,
}

/// The comments of the issue at `path` of `host`, following the next page
/// GitLab names, up to [`PAGES`]; and whether there are more.
async fn notes(ask: Ask<'_>, host: &str, path: &str) -> Result<(Vec<Note>, bool), Miss> {
    let mut notes = Vec::new();
    let mut page = 1;
    for _ in 0..PAGES {
        let path = format!(
            "{path}/notes?activity_filter=only_comments&sort=asc&per_page=100&page={page}"
        );
        let answer = ask.gitlab(host, "GET", &path, None).await?;
        notes.extend(call::read::<Vec<Note>>(&answer, Forge::Gitlab)?);
        let Some(next) = answer.rate.next_page else {
            return Ok((notes, false));
        };
        page = next;
    }
    Ok((notes, true))
}

/// The level of the user `id` on the project, inherited and shared group
/// membership included; 0 for none.
async fn level(ask: Ask<'_>, host: &str, project: u64, id: u64) -> Result<u64, Miss> {
    let path = format!("projects/{project}/members/all/{id}");
    match ask.gitlab_get::<Member>(host, &path).await {
        Ok(member) => Ok(member.access_level),
        Err(Miss::NotFound | Miss::Denied) => Ok(0),
        Err(miss) => Err(miss),
    }
}

/// The project's first hundred members; none when this user can't see them.
async fn members(ask: Ask<'_>, host: &str, project: u64) -> Result<Vec<User>, Miss> {
    let path = format!("projects/{project}/members/all?per_page=100");
    match ask.gitlab_get(host, &path).await {
        Ok(members) => Ok(members),
        Err(Miss::NotFound | Miss::Denied) => Ok(Vec::new()),
        Err(miss) => Err(miss),
    }
}

/// Reads `target`.
///
/// # Errors
///
/// The refusal for an issue that is gone, is a task or an incident, or
/// couldn't be read.
pub(super) async fn read(ask: Ask<'_>, target: &Target) -> Result<Read, ForgeIssueRefusal> {
    let repo = &target.repository.repo;
    let host = &repo.host;
    let number = target.number;
    let path = format!("projects/{}/issues/{number}", index::encoded(&repo.path));
    let full: Full = ask.gitlab_get(host, &path).await?;
    if !full.issue.is_issue() {
        return Err(ForgeIssueRefusal::NotAnIssue);
    }
    if full.issue.iid != number {
        return Err(ForgeIssueRefusal::NotFound);
    }
    let project = full.project_id;
    let viewer = super::super::call::viewer(ask, Forge::Gitlab, host)
        .await
        .map_err(|problem| ForgeIssueRefusal::Unread { problem })?;
    let id = viewer.id.unwrap_or_default();
    let notes_path = format!("projects/{project}/issues/{number}");
    let project_path = format!("projects/{project}");
    let (notes, level, members, about) = tokio::join!(
        notes(ask, host, &notes_path),
        level(ask, host, project, id),
        members(ask, host, project),
        ask.gitlab_get::<Project>(host, &project_path),
    );
    let (notes, incomplete) = notes?;
    let (level, members) = (level?, members?);
    let writable = !about.unwrap_or_default().archived;

    let issue = Issue::from(&full.issue);
    let assignees = people(&full.issue.assignees);
    let own = full.author.is_some_and(|author| author.login == viewer.login)
        || assignees.iter().any(|held| held.id == viewer.login);
    let edits_any = level >= EDITS_ANY;
    let may = ForgeIssueRights {
        text: writable && (edits_any || own),
        state: writable && (edits_any || own),
        assignees: writable && edits_any,
    };

    let ids = members
        .iter()
        .chain(&full.issue.assignees)
        .filter_map(|user| Some((user.login.clone(), user.id?)))
        .chain([(viewer.login.clone(), id)])
        .collect();
    let me = User {
        login: viewer.login.clone(),
        name: None,
        id: viewer.id,
    };
    let assignable = joined(people(&members), [me.person()]);
    let assignable = joined(assignable, assignees.clone());

    let row = issue.row(&target.repository, &viewer.login);
    let detail = IssueDetail {
        due_date: full.due_date,
        labels: full
            .labels
            .into_iter()
            .map(|name| NamedChoice {
                id: name.clone(),
                name,
            })
            .collect(),
        issue: row.issue.clone(),
        state_id: String::new(),
        state_name: String::new(),
        description: full.description.filter(|text| !text.is_empty()),
        comments: notes
            .into_iter()
            .filter(|note| !note.system)
            .map(|note| IssueComment {
                id: note.id.to_string(),
                author: note.author.map(|author| author.person().name),
                body: note.body,
                created_at: note.created_at,
            })
            .collect(),
        comments_incomplete: incomplete,
        cycle: None,
        branch_name: None,
    };
    Ok(Read {
        detail: ForgeIssueDetail {
            row,
            detail,
            assignees,
            assignable,
            may,
        },
        project: Some(project),
        ids,
    })
}
