//! Review, diff and pull requests (phase 10): what the Changes panel lists,
//! how a diff becomes rows, where a Review comment sits and how it follows
//! edits, a Workspace's todos, a pull request's checks and the rules that
//! read them, merging and what follows it, and the prompts the review
//! actions send an agent. Pure, like the rest of the crate.
//!
//! What another Machine needs to carry a review on is an event
//! ([`events::ReviewEvent`], ADR 0113): comments, Viewed marks, todos, the
//! pull request's link and state, and a close-out. Positions, caches and
//! GitHub's own data stay on this Machine.
//!
//! The phase 10 contracts say which Builder owns each file: A the diff side
//! (`hash`, `source`, `status`, `hunks`, `rows`, `anchor`, `viewed`,
//! `patch`), B the review side (`comment`, `todo`, `pr`, `merge`,
//! `base_sync`, `prompts`, `settings`); `ids` and `events` are step 0's.

pub mod anchor;
pub mod base_sync;
pub mod closing;
pub mod comment;
pub mod events;
pub(crate) mod hash;
pub mod hunks;
mod ids;
pub mod merge;
pub mod patch;
pub mod pr;
pub mod prompts;
pub mod rows;
pub mod settings;
mod source;
mod status;
pub mod todo;
mod viewed;

pub use events::{ReviewEvent, ReviewState};
pub use hash::{CommitId, ContentHash, InvalidHash, LineHash};
pub use ids::{CommentId, ReplyId, TodoId};
pub use source::DiffSource;
pub use status::{ChangeStatus, ChangedFile, Lines};
pub use viewed::Viewed;
