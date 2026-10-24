//! Ids of Review comments, their replies and todos. The daemon generates
//! them (UUID v7), as it does every other id.

use crate::id::as_string;

ensemblr_base::id! {
    /// Identifies a Review comment: the thread a comment starts.
    CommentId
}

ensemblr_base::id! {
    /// Identifies a reply in a Review comment's thread.
    ReplyId
}

ensemblr_base::id! {
    /// Identifies one of a Workspace's todos.
    TodoId
}

as_string!(CommentId, ReplyId, TodoId);
