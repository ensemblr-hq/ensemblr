//! Saving an edit (ADR 0314): read the issue anew, compare it with what the
//! user opened, write once, and compare the answer with what was asked.
//!
//! GitHub and GitLab take no condition on a write here, so two people saving
//! in the same moment can still overwrite each other.

mod write;

use std::sync::Arc;

use ensemblr_core::integrations::{ContainerId, IssueState};
use ensemblr_protocol::{
    Edit, Failure, ForgeIssueDetail, ForgeIssueField, ForgeIssueOutcome, ForgeIssuePatch,
    ForgeIssueRefusal,
};
use tokio::sync::Mutex as AsyncMutex;

use super::detail::{self, Read, Target};
use super::{Edits, refused};
use crate::integrations::trackers;
use crate::shared::Shared;
use crate::state::lock;

/// What an edit writes: only what differs from the issue as it is.
#[derive(Debug, Default, PartialEq, Eq)]
struct Change {
    title: Option<String>,
    description: Option<String>,
    /// Whether it is to be open.
    open: Option<bool>,
    /// Everyone who is to have it, by login.
    assignees: Option<Vec<String>>,
    /// The ticked user can't be named to the forge, so the tick is left out.
    unnamed: bool,
}

/// `text` as both forges keep it: their line endings, no space at the end.
fn kept(text: &str) -> String {
    text.replace("\r\n", "\n").trim_end().to_owned()
}

/// Whether `edit` was made on something else than `now` holds, and doesn't
/// already match it.
fn stale(edit: Option<&Edit>, now: &str) -> bool {
    edit.is_some_and(|edit| {
        let now = now.replace("\r\n", "\n");
        now != edit.from.replace("\r\n", "\n") && now != edit.to.replace("\r\n", "\n")
    })
}

/// The fields of `patch` someone else changed since the user opened `detail`.
fn conflicts(detail: &ForgeIssueDetail, patch: &ForgeIssuePatch) -> Vec<ForgeIssueField> {
    let title = &detail.row.issue.title;
    let description = detail.detail.description.as_deref().unwrap_or_default();
    [
        stale(patch.title.as_ref(), title).then_some(ForgeIssueField::Title),
        stale(patch.description.as_ref(), description).then_some(ForgeIssueField::Description),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl Change {
    /// What `patch` changes of the issue `read`.
    fn of(read: &Read, patch: &ForgeIssuePatch) -> Self {
        let detail = &read.detail;
        let text = |edit: &Option<Edit>, now: &str| {
            let to = edit.as_ref().map(|edit| edit.to.clone());
            to.filter(|to| kept(to) != kept(now))
        };
        let description = detail.detail.description.as_deref().unwrap_or_default();
        let open = detail.row.issue.state == IssueState::Open;
        let mut change = Self {
            title: text(&patch.title, &detail.row.issue.title),
            description: text(&patch.description, description),
            open: patch.open.filter(|wanted| *wanted != open),
            ..Self::default()
        };
        if let Some(tick) = &patch.assignee {
            let mut logins: Vec<String> = detail
                .assignees
                .iter()
                .map(|person| person.id.clone())
                .collect();
            if logins.contains(&tick.id) != tick.assigned {
                if tick.assigned {
                    logins.push(tick.id.clone());
                } else {
                    logins.retain(|login| *login != tick.id);
                }
                let named = read.project.is_none()
                    || logins.iter().all(|login| read.ids.contains_key(login));
                change.assignees = named.then_some(logins);
                change.unnamed = !named;
            }
        }
        change
    }

    /// Whether nothing is to be written.
    fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.description.is_none()
            && self.open.is_none()
            && self.assignees.is_none()
    }

    /// Whether this user may make all of it.
    fn allowed(&self, read: &Read) -> bool {
        let may = read.detail.may;
        (may.text || (self.title.is_none() && self.description.is_none()))
            && (may.state || self.open.is_none())
            && (may.assignees || (self.assignees.is_none() && !self.unnamed))
    }

    /// What of this the forge's `answer` doesn't have.
    fn dropped(&self, answer: &write::Answer) -> Vec<ForgeIssueField> {
        let issue = &answer.issue;
        let title = self
            .title
            .as_ref()
            .is_some_and(|title| kept(title).trim() != kept(&issue.title).trim());
        let description = self
            .description
            .as_ref()
            .is_some_and(|text| kept(text) != kept(&answer.description));
        let state = self
            .open
            .is_some_and(|open| open != (issue.state == IssueState::Open));
        let assignee = self.unnamed
            || self.assignees.as_ref().is_some_and(|asked| {
                asked.len() != issue.assignees.len()
                    || !issue.assignees.iter().all(|held| asked.contains(&held.id))
            });
        [
            (title, ForgeIssueField::Title),
            (description, ForgeIssueField::Description),
            (state, ForgeIssueField::State),
            (assignee, ForgeIssueField::Assignee),
        ]
        .into_iter()
        .filter_map(|(dropped, field)| dropped.then_some(field))
        .collect()
    }
}

/// `detail` of `target` as the forge's `answer` to the write leaves it.
fn after(mut detail: ForgeIssueDetail, target: &Target, answer: write::Answer) -> ForgeIssueDetail {
    let viewer = detail.row.issue.viewer.clone().unwrap_or_default();
    let mut issue = answer.issue;
    for held in &mut issue.assignees {
        if let Some(known) = detail.assignable.iter().find(|known| known.id == held.id) {
            held.name.clone_from(&known.name);
        }
    }
    detail.row = issue.row(&target.repository, &viewer);
    detail.detail.issue = detail.row.issue.clone();
    detail.detail.description = Some(answer.description).filter(|text| !text.is_empty());
    detail.assignees = issue.assignees;
    detail
}

/// The lock that lets one edit of the issue `issue` run at a time. A lock
/// nobody holds or waits for is dropped.
fn turn(edits: &mut Edits, issue: (ContainerId, u64)) -> Arc<AsyncMutex<()>> {
    edits.retain(|_, turn| Arc::strong_count(turn) > 1);
    Arc::clone(edits.entry(issue).or_default())
}

/// What the user saw of the issue they edited.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seen<'a> {
    /// The forge's own id.
    pub(super) id: Option<&'a str>,
    /// Who was signed in.
    pub(super) viewer: Option<&'a str>,
}

/// Saves `patch` to the issue whose page is `url`, which the user saw as
/// `seen`. The detail returned is the issue as it is now.
///
/// # Errors
///
/// The refusal of an issue that is gone, moved, no issue or not this user's to
/// change, of another user signed in since it was opened, or of a write the
/// forge didn't take.
pub(super) async fn save(
    shared: &Arc<Shared>,
    url: &str,
    seen: Seen<'_>,
    patch: &ForgeIssuePatch,
) -> Result<(ForgeIssueOutcome, ForgeIssueDetail), Failure> {
    let target = detail::target(shared, url).await?;
    let issue = (target.repository.id(), target.number);
    let turn = turn(&mut lock(&shared.integrations.forge_issues.edits), issue);
    let _held = turn.lock().await;
    let read = detail::read(shared, &target).await.map_err(refused)?;
    let viewer = read.detail.row.issue.viewer.as_deref();
    if seen.viewer.is_some_and(|seen| viewer != Some(seen)) {
        return Err(refused(ForgeIssueRefusal::SignInChanged));
    }
    if seen
        .id
        .is_some_and(|id| read.detail.row.id.as_deref() != Some(id))
    {
        return Err(refused(ForgeIssueRefusal::NotFound));
    }
    let changed = conflicts(&read.detail, patch);
    if !changed.is_empty() {
        return Ok((ForgeIssueOutcome::Conflict { changed }, read.detail));
    }
    let change = Change::of(&read, patch);
    if !change.allowed(&read) {
        return Err(refused(ForgeIssueRefusal::Denied));
    }
    if change.is_empty() {
        let outcome = if change.unnamed {
            ForgeIssueOutcome::Partly {
                dropped: vec![ForgeIssueField::Assignee],
            }
        } else {
            ForgeIssueOutcome::Saved
        };
        return Ok((outcome, read.detail));
    }
    let answer = write::write(shared, &target, &read, &change)
        .await
        .map_err(refused)?;
    let dropped = change.dropped(&answer);
    let closed = change.open == Some(false) && !dropped.contains(&ForgeIssueField::State);
    let detail = after(read.detail, &target, answer);
    shared
        .integrations
        .forge_issues
        .lists
        .wrote(&target.repository.id(), &detail.row);
    let (background, projects) = (Arc::clone(shared), target.repository.projects.clone());
    let closed = closed.then_some(target.number);
    shared.tasks.clone().spawn(async move {
        trackers::refresh_after_edit(&background, projects, closed).await;
    });
    let outcome = if dropped.is_empty() {
        ForgeIssueOutcome::Saved
    } else {
        ForgeIssueOutcome::Partly { dropped }
    };
    Ok((outcome, detail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_issue_shares_its_lock_while_it_is_held_and_a_free_one_is_dropped() {
        let mut edits = Edits::new();
        let issue = |number| ("github.com/acme/widgets".to_owned(), number);
        let held = turn(&mut edits, issue(1));

        for number in 2..100 {
            drop(turn(&mut edits, issue(number)));
        }

        assert_eq!(edits.len(), 2, "the held one and the last asked");
        assert!(Arc::ptr_eq(&held, &turn(&mut edits, issue(1))));
    }
}
