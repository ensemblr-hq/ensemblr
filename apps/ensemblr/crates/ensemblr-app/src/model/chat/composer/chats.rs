//! The `@` popup's chats: the Workspace's other Sessions, sub-agents and
//! closed tabs included, listed above its files and narrowed by what
//! follows `@`; and what a pick attaches: the Session itself, by its id,
//! as a chip. The prompt hands the agent that id for the control layer's
//! conversation tools (`ensemblr_core::message::block`).

use std::cmp::Reverse;
use std::path::PathBuf;

use ensemblr_client::{SessionState, SessionSummary};
use ensemblr_core::SessionId;
use ensemblr_core::attachment::{Attachment, AttachmentKind};

use crate::model::chat::sub_agent::{self, Kind};
use crate::strings::chat::tabs;

/// The most chats `@` lists above the files.
pub(crate) const CHAT_ROWS: usize = 5;

/// The mark a Session's chip shows: a chat's bubble, as its tab has.
pub(crate) const CHAT_MARK: &str = "icons/message-square.svg";

/// Another Session, as an `@` row shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChatRef {
    /// Its id, what the agent reads it by.
    pub(crate) session: SessionId,
    /// Its tab's name, or "New chat" before it has one.
    pub(crate) name: String,
    /// A chat, a Manager or a Leaf.
    pub(crate) kind: Kind,
    /// Whether its tab is closed.
    pub(crate) closed: bool,
}

impl ChatRef {
    /// `summary`'s row.
    fn of(summary: &SessionSummary) -> Self {
        Self {
            session: summary.id,
            name: tabs::label(Some(summary)).to_owned(),
            kind: sub_agent::kind(summary),
            closed: summary.state == SessionState::Closed,
        }
    }

    /// What picking it attaches in place of the `@` word: the Session, its
    /// chip named as its tab is.
    pub(crate) fn attachment(&self) -> Attachment {
        Attachment {
            kind: AttachmentKind::Session,
            name: self.name.clone(),
            path: PathBuf::from(self.session.to_string()),
            bytes: 0,
            preview: None,
        }
    }
}

/// The chats `@` lists for `query`, at most [`CHAT_ROWS`], leaving out
/// `own`, the tab's own Session: names that start with the query first,
/// then names that hold it; within each, open tabs by their tabs' rank,
/// then closed ones newest first. `sessions` are one Workspace's.
pub(crate) fn chats<'a>(
    sessions: impl IntoIterator<Item = &'a SessionSummary>,
    own: Option<SessionId>,
    query: &str,
) -> Vec<ChatRef> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<(u8, bool, Reverse<i64>, &str, ChatRef)> = sessions
        .into_iter()
        .filter(|summary| Some(summary.id) != own)
        .filter_map(|summary| {
            let row = ChatRef::of(summary);
            let name = row.name.to_lowercase();
            let tier = if name.starts_with(&query) {
                0
            } else if name.contains(&query) {
                1
            } else {
                return None;
            };
            let closed_at = Reverse(summary.closed_at.unwrap_or(0));
            Some((tier, row.closed, closed_at, summary.rank.as_str(), row))
        })
        .collect();
    found.sort_by(|a, b| (a.0, a.1, a.2, a.3, a.4.session).cmp(&(b.0, b.1, b.2, b.3, b.4.session)));
    found
        .into_iter()
        .take(CHAT_ROWS)
        .map(|(.., row)| row)
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::attachment::AttachmentKind;
    use ensemblr_core::{HarnessId, SessionId, WorkspaceId};

    use super::{CHAT_ROWS, ChatRef, chats};
    use crate::model::chat::sub_agent::Kind;

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn session(n: u128, name: Option<&str>, rank: &str) -> SessionSummary {
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(9));
        let mut summary = SessionSummary::new(
            id(n),
            workspace,
            HarnessId::ClaudeCode,
            None,
            SessionState::Idle,
        );
        summary.name = name.map(str::to_owned);
        summary.rank = rank.to_owned();
        summary
    }

    fn names(rows: &[ChatRef]) -> Vec<&str> {
        rows.iter().map(|row| row.name.as_str()).collect()
    }

    #[test]
    fn every_other_session_is_listed_open_tabs_in_order_then_closed_newest_first() {
        let mut leaf = session(3, Some("Read the lexer"), "c");
        leaf.depth = 2;
        leaf.parent = Some(id(1));
        let mut old = session(4, Some("Old plan"), "a");
        old.state = SessionState::Closed;
        old.closed_at = Some(10);
        let mut recent = session(5, Some("Recent review"), "b");
        recent.state = SessionState::Closed;
        recent.closed_at = Some(20);
        let sessions = [
            session(1, Some("Orchestrator"), "b"),
            session(2, None, "a"),
            leaf,
            old,
            recent,
            session(6, Some("This tab"), "d"),
        ];

        let rows = chats(&sessions, Some(id(6)), "");

        assert_eq!(
            names(&rows),
            [
                "New chat",
                "Orchestrator",
                "Read the lexer",
                "Recent review",
                "Old plan"
            ]
        );
        assert_eq!(rows[2].kind, Kind::Leaf);
        assert!(rows[3].closed && !rows[0].closed);
        assert_eq!(rows.len(), CHAT_ROWS);
    }

    #[test]
    fn a_query_finds_names_that_start_with_it_before_names_that_hold_it() {
        let sessions = [
            session(1, Some("Review the parser"), "a"),
            session(2, Some("Parser fixes"), "b"),
            session(3, Some("Docs"), "c"),
        ];

        let rows = chats(&sessions, None, " PARSER");

        assert_eq!(names(&rows), ["Parser fixes", "Review the parser"]);
    }

    #[test]
    fn a_pick_attaches_the_session_by_its_id_named_as_its_tab() {
        let row = &chats(&[session(7, Some("Explore"), "a")], None, "")[0];

        let attached = row.attachment();

        assert_eq!(attached.kind, AttachmentKind::Session);
        assert_eq!(attached.name, "Explore");
        assert_eq!(attached.path.to_string_lossy(), id(7).to_string());
    }
}
