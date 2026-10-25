//! Review comments: who wrote one (stamped by the daemon from the caller,
//! never taken from arguments), its thread of replies, whether it is
//! resolved, and the Markdown document "Add comment to chat" attaches
//! (Builder B).
use std::fmt::Write as _;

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
    let id = comment.id.to_string();
    let short = id.get(id.len().saturating_sub(8)..).unwrap_or(&id);
    let (place, line) = match placement {
        Placement::At { line } => (format!("{}:{}", comment.path, line + 1), Some(line + 1)),
        Placement::File | Placement::Outdated => (comment.path.to_string(), None),
    };
    let status = match (&comment.resolved, placement) {
        (Some(resolution), _) => format!("resolved by {}", author(&resolution.by)),
        (None, Placement::Outdated) => match comment.anchor.line {
            Some(line) => format!("unresolved, outdated (it was on line {})", line + 1),
            None => "unresolved, outdated".to_owned(),
        },
        (None, _) => "unresolved".to_owned(),
    };
    let mut markdown = format!(
        "# Review comment on `{place}`\n\n- Author: {}\n- Status: {status}\n",
        author(&comment.author)
    );
    if !comment.anchor.excerpt.is_empty() {
        markdown.push('\n');
        markdown.push_str(&fenced(&comment.anchor.excerpt));
    }
    markdown.push('\n');
    markdown.push_str(comment.body.trim_end());
    markdown.push('\n');
    if !comment.replies.is_empty() {
        markdown.push_str("\n## Replies\n");
        for reply in &comment.replies {
            let _infallible = write!(
                markdown,
                "\n### {}\n\n{}\n",
                author(&reply.author),
                reply.body.trim_end()
            );
        }
    }
    let file_name = match line {
        Some(line) => format!("review-{}-L{line}-{short}.md", comment.path.file_name()),
        None => format!("review-{}-{short}.md", comment.path.file_name()),
    };
    Document {
        file_name,
        markdown,
    }
}

/// How a document names `author`.
pub(crate) fn author(author: &CommentAuthor) -> String {
    match author {
        CommentAuthor::User => "the user".to_owned(),
        CommentAuthor::Agent { session } => format!("an agent (Session {session})"),
        CommentAuthor::Github { login, .. } => format!("@{login} on GitHub"),
    }
}

/// `text` as a fenced block, its fence longer than any run of backticks in
/// it, ending in a newline.
pub(crate) fn fenced(text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for character in text.chars() {
        run = if character == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}\n{}\n{fence}\n", text.trim_end_matches('\n'))
}

#[cfg(test)]
mod tests {
    use super::{Comment, CommentAuthor, Reply, Resolution, fenced, thread_document};
    use crate::review::anchor::{Anchor, Placement, Side};
    use crate::review::{CommentId, ContentHash, ReplyId};
    use crate::{RepoPath, SessionId};

    fn uuid(n: u128) -> ensemblr_base::__private::Uuid {
        ensemblr_base::__private::Uuid::from_u128(n)
    }

    fn comment() -> Comment {
        Comment {
            id: CommentId::from_uuid(uuid(0xabcd_ef12)),
            path: RepoPath::parse("src/lib.rs").unwrap(),
            anchor: Anchor {
                side: Side::New,
                line: Some(11),
                content: ContentHash::from_bytes([3; 20]),
                line_hash: None,
                before: Vec::new(),
                after: Vec::new(),
                excerpt: "let x = `y`;".to_owned(),
            },
            body: "Why not `z`?".to_owned(),
            author: CommentAuthor::Agent {
                session: SessionId::from_uuid(uuid(5)),
            },
            at: 1,
            replies: vec![Reply {
                id: ReplyId::from_uuid(uuid(6)),
                body: "Because.".to_owned(),
                author: CommentAuthor::User,
                at: 2,
            }],
            resolved: None,
        }
    }

    #[test]
    fn a_thread_document_has_the_place_the_author_the_excerpt_the_body_and_the_replies() {
        let document = thread_document(&comment(), Placement::At { line: 13 });

        assert_eq!(document.file_name, "review-lib.rs-L14-abcdef12.md");
        let markdown = &document.markdown;
        assert!(
            markdown.starts_with("# Review comment on `src/lib.rs:14`\n"),
            "{markdown}"
        );
        assert!(
            markdown.contains("- Author: an agent (Session "),
            "{markdown}"
        );
        assert!(markdown.contains("- Status: unresolved\n"), "{markdown}");
        assert!(markdown.contains("```\nlet x = `y`;\n```\n"), "{markdown}");
        assert!(markdown.contains("\nWhy not `z`?\n"), "{markdown}");
        assert!(
            markdown.ends_with("## Replies\n\n### the user\n\nBecause.\n"),
            "{markdown}"
        );
    }

    #[test]
    fn an_outdated_or_resolved_thread_says_so() {
        let outdated = thread_document(&comment(), Placement::Outdated);
        assert!(
            outdated
                .markdown
                .contains("- Status: unresolved, outdated (it was on line 12)"),
            "{}",
            outdated.markdown
        );
        assert_eq!(outdated.file_name, "review-lib.rs-abcdef12.md");

        let mut resolved = comment();
        resolved.resolved = Some(Resolution {
            by: CommentAuthor::User,
            at: 3,
        });
        let document = thread_document(&resolved, Placement::File);
        assert!(document.markdown.contains("- Status: resolved by the user"));
        assert!(document.markdown.contains("on `src/lib.rs`\n"));
    }

    #[test]
    fn a_fence_outgrows_the_backticks_inside_it() {
        assert_eq!(fenced("a ```` b"), "`````\na ```` b\n`````\n");
        assert_eq!(fenced("plain\n"), "```\nplain\n```\n");
    }
}
