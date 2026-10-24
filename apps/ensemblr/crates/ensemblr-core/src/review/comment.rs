//! Review comments: who wrote one (stamped by the daemon from the caller,
//! never taken from arguments), its thread of replies, whether it is
//! resolved, and the Markdown document "Add comment to chat" attaches
//! (Builder B).
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder B writes this; delete this with the last stub"
)]

use serde::{Deserialize, Serialize};

use super::anchor::{Anchor, Placement};
use super::{CommentId, ReplyId};
use crate::{RepoPath, SessionId};

/// The longest body a comment or a reply may have, in characters.
pub const MAX_BODY: usize = 4000;

/// The most comments one request may add.
pub const MAX_BATCH: usize = 50;

/// The most threads "Add all to chat" attaches; it says when it capped.
pub const ADD_ALL_CAP: usize = 10;

/// Who wrote a comment or a reply.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CommentAuthor {
    /// The user, in the app or the CLI.
    User,
    /// An agent, through the Control layer (phase 12): its Session.
    Agent {
        /// The Session.
        session: SessionId,
    },
    /// A GitHub reviewer, pulled in read-only.
    Github {
        /// Their login.
        login: String,
        /// The comment on GitHub.
        url: String,
    },
}

/// Who resolved a comment, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolution {
    /// Who.
    pub by: CommentAuthor,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// A reply in a comment's thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    /// Its id.
    pub id: ReplyId,
    /// What it says, Markdown.
    pub body: String,
    /// Who wrote it.
    pub author: CommentAuthor,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
}

/// A Review comment written in Ensemblr, with its thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    /// Its id.
    pub id: CommentId,
    /// The file it is on.
    pub path: RepoPath,
    /// Where it was written.
    pub anchor: Anchor,
    /// What it says, Markdown.
    pub body: String,
    /// Who wrote it.
    pub author: CommentAuthor,
    /// When, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Its replies, oldest first.
    pub replies: Vec<Reply>,
    /// Who resolved it, if it is resolved.
    pub resolved: Option<Resolution>,
}

/// A Markdown document an Attachment stores (phase 8): a thread, or a
/// file's diff.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    /// The name it is stored under, ending `.md`.
    pub file_name: String,
    /// The document.
    pub markdown: String,
}

/// `comment`'s whole thread as a document: `path:line`, the author, the
/// status, the excerpt as a fenced block, the body, then every reply.
#[must_use]
pub fn thread_document(comment: &Comment, placement: Placement) -> Document {
    unimplemented!("{comment:?} {placement:?}")
}
