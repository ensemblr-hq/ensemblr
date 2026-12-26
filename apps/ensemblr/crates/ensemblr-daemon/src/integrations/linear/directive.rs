//! The linked-issue directive (plan §1.2): every turn of a Session whose
//! Workspace came from a Linear issue is told which issue, where, and one
//! trigger for each step of its life: read it before changing code; move
//! it to a started state and take it when implementing starts; comment
//! when something is settled; move it to In Review when the work can be
//! reviewed. A sub-agent reports the state it thinks the issue should be
//! in; a planning root puts the steps in its plan. A GitHub issue gets
//! none: no tool acts on it. Where the issue stands now is the cache's,
//! read as the turn is composed, never the network.

use std::fmt::Write as _;

use ensemblr_core::SessionId;
use ensemblr_core::integrations::LinearAccountId;
use ensemblr_core::workspace::{Source, Tracker};
use ensemblr_policy::Role;
use ensemblr_policy::brief::{BriefFacts, render};
use rusqlite::{OptionalExtension as _, params};

use super::accounts;
use crate::shared::Shared;

const ROOT: &str = "\
- Before you change code, read the issue with {tool:linear_get_issue}.
- When you start implementing, move it to a started state and take the assignee slot (the \
account's viewer, from {tool:linear_get_metadata}) with {tool:linear_update_issue}.
- When something is settled, a decision or a finding, comment on it with \
{tool:linear_create_comment}.
- When the work is ready for review, move it to In Review.
Never move it to a completed or canceled state: merging the pull request does that.";

const PLANNING: &str = "\
Put these steps in your plan, for when it is approved:
- move the issue to a started state and take it with {tool:linear_update_issue};
- comment on it with {tool:linear_create_comment} when something is settled;
- move it to In Review when the work is ready for review.
Until then, read it with {tool:linear_get_issue} but don't change it.";

const SUB_AGENT: &str = "\
Read it with {tool:linear_get_issue} if your task needs it, but don't change it: say in your \
report which state you think it should be in, and what is settled.";

/// `preamble` with the linked-issue directive of `session` after it, if
/// its Workspace came from a Linear issue.
pub(crate) fn directive(
    shared: &Shared,
    session: SessionId,
    facts: &BriefFacts<'_>,
    preamble: Option<String>,
) -> Option<String> {
    let Some(block) = block(shared, session, facts) else {
        return preamble;
    };
    Some(match preamble {
        Some(preamble) => format!("{preamble}\n\n{block}"),
        None => block,
    })
}

/// What `session`'s agent is told of the Linear issue its Workspace was made
/// from, worded as `facts` spell the tools. `None` for any other Workspace.
fn block(shared: &Shared, session: SessionId, facts: &BriefFacts<'_>) -> Option<String> {
    let (title, url, reference) = {
        let records = shared.state.records();
        let (entry, _) = records.session(session)?;
        match &entry.workspace.source {
            Source::Issue {
                title,
                url,
                tracker: Tracker::Linear(reference),
            } => (title.clone(), url.clone(), reference.clone()),
            _ => return None,
        }
    };
    let account = accounts::by_organization(shared, &reference.organization);
    let organization = account
        .as_ref()
        .map_or("Linear", |row| row.organization_name.as_str());
    let mut text = format!(
        "This workspace was created from the Linear issue {} \"{}\", in {organization} ({url}).",
        reference.identifier,
        title.replace('"', "'"),
    );
    if let Some((state, assignee)) = account
        .as_ref()
        .and_then(|row| standing(shared, row.id, reference.issue.as_str()))
    {
        let assignee = assignee.map_or_else(
            || "nobody has it".to_owned(),
            |name| format!("{name} has it"),
        );
        let _ = write!(text, " It is {state} now, and {assignee}.");
    }
    let steps = match (facts.role, facts.modes.plan) {
        (Role::Root, false) => ROOT,
        (Role::Root, true) => PLANNING,
        (Role::Manager | Role::Leaf, _) => SUB_AGENT,
    };
    text.push('\n');
    text.push_str(steps);
    Some(render(&text, facts.spelling))
}

/// The cached issue's state type and assignee's name.
fn standing(
    shared: &Shared,
    account: LinearAccountId,
    issue: &str,
) -> Option<(String, Option<String>)> {
    shared
        .state
        .store()
        .read(|db| {
            Ok(db
                .query_row(
                    "SELECT state_type, assignee_name FROM linear_issues WHERE account = ?1 AND id = ?2",
                    params![account.to_string(), issue],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?)
        })
        .ok()
        .flatten()
}
