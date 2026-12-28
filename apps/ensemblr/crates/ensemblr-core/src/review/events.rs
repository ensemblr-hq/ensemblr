//! What review records in the shared log: `WorkspaceEvent::Review` on the
//! Workspace's own Subject (ADR 0113, 0117), folded into a [`ReviewState`]
//! apart from the Workspace's record, so its summary stays lean. Whatever
//! another Machine needs to carry the review on is here; positions, caches
//! and GitHub's own data aren't.
//!
//! Each event says what happened, once: a pull request's state is recorded
//! when it changes, not on every refresh, and a close-out once per pull
//! request, which keeps a second Machine, or a restart, from running it
//! again.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::anchor::Anchor;
use super::closing::ClosingIssues;
use super::comment::{Comment, CommentAuthor, Reply, Resolution};
use super::merge::{IssueCloseOut, LocalBaseSync, UnconnectedTracker};
use super::pr::{PrRef, PrState};
use super::todo::Todo;
use super::{CommentId, ContentHash, ReplyId, TodoId, Viewed};
use crate::RepoPath;

/// Something that happened to a Workspace's review. Times are milliseconds
/// since the Unix epoch, by the recording daemon's clock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "review", rename_all = "snake_case")]
pub enum ReviewEvent {
    /// A comment was written.
    CommentAdded {
        /// Its id.
        comment: CommentId,
        /// Its file.
        path: RepoPath,
        /// Where it was written.
        anchor: Anchor,
        /// What it says.
        body: String,
        /// Who wrote it.
        author: CommentAuthor,
        /// When.
        at: i64,
    },
    /// A comment got a reply.
    CommentReplied {
        /// The comment.
        comment: CommentId,
        /// The reply's id.
        reply: ReplyId,
        /// What it says.
        body: String,
        /// Who wrote it.
        author: CommentAuthor,
        /// When.
        at: i64,
    },
    /// A comment was resolved.
    CommentResolved {
        /// The comment.
        comment: CommentId,
        /// Who resolved it.
        by: CommentAuthor,
        /// When.
        at: i64,
    },
    /// The user reopened a resolved comment.
    CommentReopened {
        /// The comment.
        comment: CommentId,
    },
    /// The user deleted a comment, with its thread.
    CommentDeleted {
        /// The comment.
        comment: CommentId,
    },
    /// The user marked a file viewed, as it is now.
    FileViewed {
        /// The file.
        path: RepoPath,
        /// Its content then.
        content: ContentHash,
    },
    /// The user took a file's Viewed mark off.
    FileUnviewed {
        /// The file.
        path: RepoPath,
    },
    /// A todo was added.
    TodoAdded {
        /// Its id.
        todo: TodoId,
        /// What it says.
        text: String,
    },
    /// A todo was ticked or unticked.
    TodoToggled {
        /// The todo.
        todo: TodoId,
        /// Whether it is done now.
        done: bool,
    },
    /// A todo was removed.
    TodoRemoved {
        /// The todo.
        todo: TodoId,
    },
    /// A pull request was found for the Workspace's branch: the first one,
    /// or a fresh one after the last closed or merged.
    PullRequestLinked {
        /// The pull request.
        pr: PrRef,
    },
    /// The linked pull request's state changed.
    PullRequestStateChanged {
        /// The pull request.
        number: u64,
        /// Its state now.
        state: PrState,
    },
    /// A merged pull request was closed out (once per pull request).
    ClosedOut {
        /// The pull request.
        number: u64,
        /// What became of its linked issue.
        issue: IssueCloseOut,
        /// Why the issue failed, when no account reached it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unconnected: Option<UnconnectedTracker>,
        /// The other issues the description's closing lines name (ADR 0300).
        #[serde(default, skip_serializing_if = "ClosingIssues::is_empty")]
        further: ClosingIssues,
        /// What became of the local Base branch.
        base: LocalBaseSync,
        /// Whether the Workspace was archived.
        archived: bool,
    },
}

/// A Workspace's pull request, as the log knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrRecord {
    /// The pull request.
    pub pr: PrRef,
    /// Its last recorded state; `None` until one is.
    pub state: Option<PrState>,
}

/// A close-out, as recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloseOut {
    /// What became of the linked issue.
    pub issue: IssueCloseOut,
    /// Why the issue failed, when no account reached it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconnected: Option<UnconnectedTracker>,
    /// The other issues the description's closing lines name (ADR 0300).
    #[serde(default, skip_serializing_if = "ClosingIssues::is_empty")]
    pub further: ClosingIssues,
    /// What became of the local Base branch.
    pub base: LocalBaseSync,
    /// Whether the Workspace was archived.
    pub archived: bool,
}

/// A Workspace's review, folded from its [`ReviewEvent`]s.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewState {
    /// Its comments, by id: oldest first, as ids are UUID v7.
    pub comments: BTreeMap<CommentId, Comment>,
    /// Its Viewed marks.
    pub viewed: Viewed,
    /// Its todos, in the order they were added.
    pub todos: Vec<Todo>,
    /// Its pull request, once one was linked.
    pub pr: Option<PrRecord>,
    /// The pull requests closed out, by number.
    pub closed_out: BTreeMap<u64, CloseOut>,
}

impl ReviewState {
    /// `self` after `event`. An event about a comment or todo that isn't
    /// there changes nothing, and neither does a second event adding the
    /// same one: the first stays.
    #[must_use]
    pub fn fold(mut self, event: &ReviewEvent) -> Self {
        match event {
            ReviewEvent::CommentAdded {
                comment,
                path,
                anchor,
                body,
                author,
                at,
            } => {
                self.comments.entry(*comment).or_insert_with(|| Comment {
                    id: *comment,
                    path: path.clone(),
                    anchor: anchor.clone(),
                    body: body.clone(),
                    author: author.clone(),
                    at: *at,
                    replies: Vec::new(),
                    resolved: None,
                });
            }
            ReviewEvent::CommentReplied {
                comment,
                reply,
                body,
                author,
                at,
            } => {
                if let Some(comment) = self.comments.get_mut(comment)
                    && !comment.replies.iter().any(|known| known.id == *reply)
                {
                    comment.replies.push(Reply {
                        id: *reply,
                        body: body.clone(),
                        author: author.clone(),
                        at: *at,
                    });
                }
            }
            ReviewEvent::CommentResolved { comment, by, at } => {
                if let Some(comment) = self.comments.get_mut(comment) {
                    comment.resolved = Some(Resolution {
                        by: by.clone(),
                        at: *at,
                    });
                }
            }
            ReviewEvent::CommentReopened { comment } => {
                if let Some(comment) = self.comments.get_mut(comment) {
                    comment.resolved = None;
                }
            }
            ReviewEvent::CommentDeleted { comment } => {
                self.comments.remove(comment);
            }
            event => return self.fold_rest(event),
        }
        self
    }

    /// [`ReviewState::fold`] for everything but comments.
    fn fold_rest(mut self, event: &ReviewEvent) -> Self {
        match event {
            ReviewEvent::FileViewed { path, content } => {
                self.viewed.0.insert(path.clone(), *content);
            }
            ReviewEvent::FileUnviewed { path } => {
                self.viewed.0.remove(path);
            }
            ReviewEvent::TodoAdded { todo, text } => {
                if !self.todos.iter().any(|known| known.id == *todo) {
                    self.todos.push(Todo {
                        id: *todo,
                        text: text.clone(),
                        done: false,
                    });
                }
            }
            ReviewEvent::TodoToggled { todo, done } => {
                if let Some(todo) = self.todos.iter_mut().find(|known| known.id == *todo) {
                    todo.done = *done;
                }
            }
            ReviewEvent::TodoRemoved { todo } => self.todos.retain(|known| known.id != *todo),
            ReviewEvent::PullRequestLinked { pr } => {
                self.pr = Some(PrRecord {
                    pr: pr.clone(),
                    state: None,
                });
            }
            ReviewEvent::PullRequestStateChanged { number, state } => {
                if let Some(record) = self
                    .pr
                    .as_mut()
                    .filter(|record| record.pr.number == *number)
                {
                    record.state = Some(state.clone());
                }
            }
            ReviewEvent::ClosedOut {
                number,
                issue,
                unconnected,
                further,
                base,
                archived,
            } => {
                self.closed_out.entry(*number).or_insert_with(|| CloseOut {
                    issue: *issue,
                    unconnected: *unconnected,
                    further: further.clone(),
                    base: base.clone(),
                    archived: *archived,
                });
            }
            ReviewEvent::CommentAdded { .. }
            | ReviewEvent::CommentReplied { .. }
            | ReviewEvent::CommentResolved { .. }
            | ReviewEvent::CommentReopened { .. }
            | ReviewEvent::CommentDeleted { .. } => {}
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{ReviewEvent, ReviewState};
    use crate::review::anchor::{Anchor, Side};
    use crate::review::closing::{ClosingFate, ClosingIssue, ClosingIssues};
    use crate::review::comment::CommentAuthor;
    use crate::review::merge::{IssueCloseOut, LocalBaseSync};
    use crate::review::pr::{PrRef, PrState};
    use crate::review::{CommentId, ContentHash, ReplyId, TodoId};
    use crate::{BranchName, RepoPath};

    fn path() -> RepoPath {
        RepoPath::parse("src/lib.rs").unwrap()
    }

    fn added(n: u128) -> ReviewEvent {
        ReviewEvent::CommentAdded {
            comment: CommentId::from_uuid(uuid(n)),
            path: path(),
            anchor: Anchor {
                side: Side::New,
                line: Some(3),
                content: ContentHash::from_bytes([7; 20]),
                line_hash: None,
                before: Vec::new(),
                after: Vec::new(),
                excerpt: "fn main() {}".to_owned(),
            },
            body: format!("comment {n}"),
            author: CommentAuthor::User,
            at: 10,
        }
    }

    fn uuid(n: u128) -> ensemblr_base::__private::Uuid {
        ensemblr_base::__private::Uuid::from_u128(n)
    }

    fn fold(events: &[ReviewEvent]) -> ReviewState {
        events
            .iter()
            .fold(ReviewState::default(), ReviewState::fold)
    }

    #[test]
    fn a_comment_is_added_replied_to_resolved_reopened_and_deleted() {
        let id = CommentId::from_uuid(uuid(1));
        let reply = ReviewEvent::CommentReplied {
            comment: id,
            reply: ReplyId::from_uuid(uuid(2)),
            body: "done".to_owned(),
            author: CommentAuthor::User,
            at: 11,
        };
        let resolved = ReviewEvent::CommentResolved {
            comment: id,
            by: CommentAuthor::User,
            at: 12,
        };

        let state = fold(&[added(1), reply.clone(), reply, resolved]);
        let comment = &state.comments[&id];
        assert_eq!(comment.body, "comment 1");
        assert_eq!(comment.replies.len(), 1);
        assert_eq!(
            comment.resolved.as_ref().map(|resolved| resolved.at),
            Some(12)
        );

        let state = state.fold(&ReviewEvent::CommentReopened { comment: id });
        assert_eq!(state.comments[&id].resolved, None);
        let state = state.fold(&ReviewEvent::CommentDeleted { comment: id });
        assert!(state.comments.is_empty());
    }

    #[test]
    fn a_second_add_of_the_same_comment_keeps_the_first() {
        let mut second = added(1);
        if let ReviewEvent::CommentAdded { body, .. } = &mut second {
            "other".clone_into(body);
        }

        let state = fold(&[added(1), second]);

        assert_eq!(state.comments.values().next().unwrap().body, "comment 1");
    }

    #[test]
    fn events_about_what_isnt_there_change_nothing() {
        let ghost = CommentId::from_uuid(uuid(9));
        let events = [
            ReviewEvent::CommentResolved {
                comment: ghost,
                by: CommentAuthor::User,
                at: 1,
            },
            ReviewEvent::TodoToggled {
                todo: TodoId::from_uuid(uuid(9)),
                done: true,
            },
            ReviewEvent::PullRequestStateChanged {
                number: 4,
                state: PrState::Open,
            },
        ];

        assert_eq!(fold(&events), ReviewState::default());
    }

    #[test]
    fn viewed_todos_the_pull_request_and_its_close_out_fold() {
        let todo = TodoId::from_uuid(uuid(3));
        let pr = PrRef {
            number: 7,
            url: "https://github.com/o/r/pull/7".to_owned(),
            head: BranchName::new("feature").unwrap(),
            base: BranchName::new("main").unwrap(),
        };
        let closed = ReviewEvent::ClosedOut {
            number: 7,
            issue: IssueCloseOut::Closed,
            unconnected: None,
            further: ClosingIssues::default(),
            base: LocalBaseSync::FastForwarded,
            archived: false,
        };
        let state = fold(&[
            ReviewEvent::FileViewed {
                path: path(),
                content: ContentHash::from_bytes([1; 20]),
            },
            ReviewEvent::TodoAdded {
                todo,
                text: "write the changelog".to_owned(),
            },
            ReviewEvent::TodoToggled { todo, done: true },
            ReviewEvent::PullRequestLinked { pr },
            ReviewEvent::PullRequestStateChanged {
                number: 7,
                state: PrState::Merged { at: 5 },
            },
            closed.clone(),
            closed,
        ]);

        assert!(
            state
                .viewed
                .is_viewed(&path(), Some(ContentHash::from_bytes([1; 20])))
        );
        assert!(state.todos[0].done);
        assert_eq!(
            state.pr.and_then(|record| record.state),
            Some(PrState::Merged { at: 5 })
        );
        assert_eq!(state.closed_out.len(), 1);

        let state = fold(&[
            ReviewEvent::TodoAdded {
                todo,
                text: "x".to_owned(),
            },
            ReviewEvent::TodoRemoved { todo },
            ReviewEvent::FileViewed {
                path: path(),
                content: ContentHash::from_bytes([1; 20]),
            },
            ReviewEvent::FileUnviewed { path: path() },
        ]);
        assert_eq!(state, ReviewState::default());
    }

    #[test]
    fn an_event_is_written_tagged_by_what_happened() {
        let json = serde_json::to_value(ReviewEvent::TodoRemoved {
            todo: TodoId::from_uuid(uuid(3)),
        })
        .unwrap();

        assert_eq!(json["review"], "todo_removed");
    }

    /// Verifies a close-out recorded before `unconnected` existed, with the
    /// value nothing returns any more, still reads.
    #[test]
    fn an_old_deferred_close_out_still_reads() {
        let old = r#"{"issue":"deferred","base":{"outcome":"up_to_date"},"archived":false}"#;

        let read: super::CloseOut = serde_json::from_str(old).unwrap();

        assert_eq!(read.issue, IssueCloseOut::Deferred);
        assert_eq!(read.unconnected, None);
        assert!(read.further.is_empty());
    }

    /// Verifies a record from before the closing lines were read still reads,
    /// and that a close-out naming no further issue is written as before.
    #[test]
    fn a_close_out_without_further_issues_reads_and_writes_as_before() {
        let old = r#"{"review":"closed_out","number":7,"issue":"closed","base":{"outcome":"up_to_date"},"archived":false}"#;

        let read: ReviewEvent = serde_json::from_str(old).unwrap();

        let ReviewEvent::ClosedOut { further, .. } = &read else {
            panic!("expected a close-out, got {read:?}");
        };
        assert!(further.is_empty());
        assert_eq!(serde_json::to_string(&read).unwrap(), old);
    }

    #[test]
    fn a_close_out_keeps_the_further_issues_it_names() {
        let further = ClosingIssues {
            issues: vec![ClosingIssue {
                name: "PS-2".to_owned(),
                url: None,
                fate: ClosingFate::NotFound,
                reason: None,
            }],
            unnamed: 3,
        };
        let event = ReviewEvent::ClosedOut {
            number: 7,
            issue: IssueCloseOut::Closed,
            unconnected: None,
            further: further.clone(),
            base: LocalBaseSync::UpToDate,
            archived: false,
        };
        let json = serde_json::to_string(&event).unwrap();

        let state = fold(&[serde_json::from_str(&json).unwrap()]);

        assert_eq!(state.closed_out[&7].further, further);
    }
}
