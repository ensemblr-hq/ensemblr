//! Naming from the first message (spec 11, plan §3.13): a Session's chat
//! tab takes the first line of its first message, on every Harness alike
//! (no Harness's own title request, phase 6 Q10); and the first message of
//! a Workspace names the Workspace provisionally, once, as phase 4's
//! `ProposeName` does.

use std::sync::Arc;

use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::{SessionId, WorkspaceId, naming};

use crate::shared::Shared;
use crate::workspaces;

/// The most characters a tab name from a message keeps.
const TITLE_MAX: usize = 40;

/// A tab name for a Session whose first message is `text`: its first line
/// with something on it, cut to [`TITLE_MAX`] characters at a word where
/// it can be. `None` for a message with nothing on it.
pub(super) fn title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let Some((end, _)) = line.char_indices().nth(TITLE_MAX) else {
        return Some(line.to_owned());
    };
    let cut = line.get(..end).unwrap_or(line);
    let at_word = cut
        .rfind(char::is_whitespace)
        .filter(|space| *space > 0)
        .map_or(cut, |space| cut.get(..space).unwrap_or(cut));
    Some(at_word.trim_end().to_owned())
}

/// `session` of `workspace` was sent `text`: if it has no name, it takes
/// one from it, and if it is the Workspace's first message, the Workspace
/// is named from it too, in the background, so the send doesn't wait for
/// git.
pub(super) fn first_message(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    session: SessionId,
    text: &str,
) {
    let (unnamed, first, nameable) = {
        let records = shared.state.records();
        let Some(entry) = records.workspaces.get(&workspace) else {
            return;
        };
        let sessions = &entry.workspace.sessions;
        let unnamed = sessions
            .get(&session)
            .is_some_and(|record| record.name.is_none());
        let first = sessions.values().all(|record| record.name.is_none());
        (
            unnamed,
            first,
            naming::may_name_provisionally(&entry.workspace),
        )
    };
    if !unnamed {
        return;
    }
    let Some(name) = title(text) else {
        return;
    };
    let event = WorkspaceEvent::SessionRenamed {
        session,
        name: name.clone(),
    };
    if let Err(failure) = workspaces::record(shared, workspace, &event, |_| Ok(())) {
        tracing::warn!(%session, ?failure, "couldn't name a Session");
        return;
    }
    // Not the user's choice, so an agent's `set_name` may replace it.
    crate::control::ops::conversation::named(shared, session, &name);
    if let Some(feed) = shared.live.hub.session(session) {
        feed.update_summary(&shared.live.hub, |summary| summary.name = Some(name));
    }
    if first && nameable {
        let naming = Arc::clone(shared);
        let prompt = text.to_owned();
        let task = tokio::spawn(async move {
            if let Err(failure) = workspaces::propose_name(&naming, workspace, &prompt).await {
                tracing::warn!(%workspace, ?failure, "couldn't name a Workspace from its first message");
            }
        });
        shared.state.keep_task(task.abort_handle());
    }
}

#[cfg(test)]
mod tests {
    use super::title;

    #[test]
    fn a_title_is_the_first_line_with_something_on_it() {
        assert_eq!(
            title("\n  Fix the parser  \nthen the tests").as_deref(),
            Some("Fix the parser")
        );
        assert_eq!(title(" \n\t\n"), None);
    }

    #[test]
    fn a_long_line_is_cut_at_a_word() {
        let long = "Rewrite the session manager so that every Harness resumes the same way";

        let cut = title(long).unwrap();

        assert_eq!(cut, "Rewrite the session manager so that");
        assert!(cut.chars().count() <= 40);
        let unbroken = "x".repeat(60);
        assert_eq!(title(&unbroken).unwrap().chars().count(), 40);
    }
}
