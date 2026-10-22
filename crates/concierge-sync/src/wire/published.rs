//! Published copies, and removing a Task from the server for good
//! (ADR 0079, 0095).
//!
//! The daemon builds a copy from the Task's history as a [`PublishedCopy`],
//! renders its page, and encrypts the page and each file under the copy's
//! key (ADR 0098). It uploads the files as blobs and posts a
//! [`PublishedUpload`]. The server keeps the ciphertext and serves it under
//! [`published_page_path`] with a fixed page that decrypts it in the
//! browser; the key travels after the address's `#`, which a browser never
//! sends.

use concierge_core::TaskId;
use concierge_event::BlobHash;
use serde::{Deserialize, Serialize};

/// Published copies: `POST` a [`PublishedUpload`], answered with the new
/// copy's [`PublishedCopyInfo`]; `GET` with `?task=` answers
/// [`PublishedCopies`], the asking Account's copies of that Task, newest
/// first, as [`published_list_path`] builds it; `DELETE
/// /v1/published/{id}`, as [`published_copy_path`] builds it, unpublishes
/// one of the Account's copies and its files, answered `204 No Content`.
/// [`NotAllowed`](super::ErrorKind::NotAllowed) when the server's config
/// turns publishing off, or the Task was removed from the server.
pub const PUBLISHED_PATH: &str = "/v1/published";

/// Removes a Task from the server for good: `DELETE /v1/tasks/{task}`, as
/// [`task_path`] builds it, answered `204 No Content`. The server replaces
/// every event of the Task with a tombstone, drops its blobs and Published
/// copies, and stores any later event of it as a tombstone too.
/// [`NotAllowed`](super::ErrorKind::NotAllowed) when another Account
/// started the Task.
pub const TASKS_PATH: &str = "/v1/tasks";

/// Where a Published copy's page is on the server, before its id.
pub const PUBLISHED_PAGE_PREFIX: &str = "/p/";

/// The most bytes one copy's encrypted page may hold.
pub const MAX_PUBLISHED_DOCUMENT: usize = 32 * 1024 * 1024;

/// The most bytes the server reads from the body of one [`PublishedUpload`]:
/// the page in base64, and room for its list of files.
pub const MAX_PUBLISHED_BODY: usize = MAX_PUBLISHED_DOCUMENT / 3 * 4 + 4 * 1024 * 1024;

/// How long a copy's id is: 32 random bytes in URL-safe base64 without
/// padding.
pub const PUBLISHED_ID_LENGTH: usize = 43;

/// The longest text one entry of a copy keeps, in bytes. The daemon cuts a
/// longer one at a character boundary and says so in the text.
pub const MAX_PUBLISHED_TEXT: usize = 64 * 1024;

/// The path of the page of the copy `id`, `/p/{id}`.
#[must_use]
pub fn published_page_path(id: &str) -> String {
    format!("{PUBLISHED_PAGE_PREFIX}{id}")
}

/// The path that lists the asking Account's copies of `task`.
#[must_use]
pub fn published_list_path(task: TaskId) -> String {
    format!("{PUBLISHED_PATH}?task={task}")
}

/// The path that unpublishes the copy `id`.
#[must_use]
pub fn published_copy_path(id: &str) -> String {
    format!("{PUBLISHED_PATH}/{id}")
}

/// The path that removes `task` from the server for good.
#[must_use]
pub fn task_path(task: TaskId) -> String {
    format!("{TASKS_PATH}/{task}")
}

/// A copy as the Machine sends it: everything in it is encrypted under the
/// copy's key, which the server never sees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedUpload {
    /// The copy's id, which the Machine chose and derived the copy's key
    /// from: [`PUBLISHED_ID_LENGTH`] characters of URL-safe base64. The
    /// server refuses one it already holds.
    pub id: String,
    /// The Task.
    #[serde(with = "super::id")]
    pub task: TaskId,
    /// The encrypted page in standard base64: a 12-byte nonce, then
    /// AES-256-GCM ciphertext and tag, with no associated data. At most
    /// [`MAX_PUBLISHED_DOCUMENT`] bytes before base64.
    pub document: String,
    /// The files that have bytes, each by its number on the page and the
    /// blob of its encrypted bytes, which the Machine uploaded first.
    #[serde(default)]
    pub files: Vec<PublishedUploadFile>,
}

/// One file of a [`PublishedUpload`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedUploadFile {
    /// Its number on the page: `GET /p/{id}/files/{number}` serves it.
    pub number: u32,
    /// The blob that holds its encrypted bytes, named by their SHA-256.
    #[serde(with = "super::id")]
    pub blob: BlobHash,
}

/// A Task as it stood when the user published it: what a reader of its page
/// sees, and nothing else. The Machine renders the page from it; it never
/// reaches the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedCopy {
    /// The Task.
    #[serde(with = "super::id")]
    pub task: TaskId,
    /// Its title, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Whether Claude was still at work in the Task when it was published.
    #[serde(default)]
    pub working: bool,
    /// What happened, in the order of the Task's history.
    pub entries: Vec<PublishedEntry>,
    /// The files the entries name by their place in this list.
    #[serde(default)]
    pub files: Vec<PublishedFile>,
}

/// One thing that happened in a published Task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedEntry {
    /// When, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The Subagent it is part of, by the call that started it, as in the
    /// Task's history (ADR 0053). `None` for the user's and Claude's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent: Option<String>,
    /// What happened.
    pub kind: PublishedEntryKind,
}

/// What happened, as a copy keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum PublishedEntryKind {
    /// A message the user sent. It starts a turn.
    UserMessage {
        /// What it says, as the user typed it.
        text: String,
        /// The email address of the Account that sent it, when that isn't
        /// the publishing Account: a Collaborator, or the Account that
        /// started a Task shared with it (ADR 0086).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sender: Option<String>,
    },
    /// A message from Claude, or from a Subagent, in Markdown.
    ClaudeMessage {
        /// What it says.
        text: String,
    },
    /// Claude, or a Subagent, called a tool.
    ToolCall {
        /// Ties the call to its result.
        call: String,
        /// The tool's name.
        tool: String,
        /// Its input, as JSON.
        input: String,
    },
    /// A tool call finished. For a call that started a Subagent, the
    /// Subagent's answer.
    ToolResult {
        /// The call it answers.
        call: String,
        /// What the tool returned.
        output: String,
        /// Whether the tool reported an error, or the call was refused.
        failed: bool,
        /// Whether the call never ran because someone or a rule refused it.
        #[serde(default)]
        refused: bool,
    },
    /// Claude asked the user Questions.
    Questions {
        /// Each Question with its answer, in the order Claude asked them.
        questions: Vec<PublishedQuestion>,
        /// Whether the user declined to answer them all.
        declined: bool,
    },
    /// What a slash command Claude Code runs itself printed, in Markdown.
    CommandOutput {
        /// The command, without the slash, when Claude Code named it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        /// What it printed.
        text: String,
    },
    /// The Task created or changed one of the copy's files.
    Output {
        /// The file, by its place in [`PublishedCopy::files`].
        file: u32,
        /// Whether the Task made the file, rather than changed one that was
        /// there.
        created: bool,
    },
    /// Something a newer daemon publishes that this crate doesn't know.
    /// The page leaves it out.
    #[serde(other)]
    Unknown,
}

/// One of Claude's Questions with its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedQuestion {
    /// Its short label.
    pub header: String,
    /// The whole question.
    pub question: String,
    /// What the user answered, or `None` when they left it unanswered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// The note the user added, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// A file in the Task's Scratch that a copy shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedFile {
    /// Where it is in the Scratch, its parts joined by `/`, such as
    /// `report/summary.md`.
    pub path: String,
    /// How many bytes it holds.
    pub size: u64,
    /// The blob that holds its encrypted bytes, which the daemon uploaded
    /// before it published the copy. `None` for a file over the server's
    /// limit on one file, which the page lists without its bytes.
    #[serde(
        default,
        with = "super::opt_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub blob: Option<BlobHash>,
}

/// A Published copy of a Task, as its Account lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedCopyInfo {
    /// Its id, which its address carries: 43 characters of URL-safe base64.
    pub id: String,
    /// Its address without the key, when the server's config says where
    /// people reach it. `None` otherwise: the daemon puts
    /// [`published_page_path`] after the address it signed in at. Either
    /// way the daemon adds `#` and the copy's key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// When it was published, in milliseconds since the Unix epoch.
    pub published: i64,
}

/// The asking Account's copies of one Task, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedCopies {
    /// The copies.
    pub copies: Vec<PublishedCopyInfo>,
}

#[cfg(test)]
mod tests {
    use concierge_event::BlobHash;
    use serde_json::json;

    use super::{
        PublishedCopy, PublishedEntry, PublishedEntryKind, PublishedFile, PublishedUpload,
        PublishedUploadFile, published_page_path, task_path,
    };

    const TASK: &str = "00000000-0000-0000-0000-000000000001";

    #[test]
    fn a_copy_reads_back_as_written_and_names_its_files_by_place() {
        let copy = PublishedCopy {
            task: TASK.parse().unwrap(),
            title: Some("Trip".to_owned()),
            working: false,
            entries: vec![
                PublishedEntry {
                    at: 5,
                    subagent: None,
                    kind: PublishedEntryKind::UserMessage {
                        text: "<b>hi</b>".to_owned(),
                        sender: None,
                    },
                },
                PublishedEntry {
                    at: 6,
                    subagent: None,
                    kind: PublishedEntryKind::Output {
                        file: 0,
                        created: true,
                    },
                },
            ],
            files: vec![PublishedFile {
                path: "plan.md".to_owned(),
                size: 3,
                blob: Some(BlobHash::of(b"abc")),
            }],
        };
        let written = serde_json::to_value(&copy).unwrap();

        assert_eq!(
            written,
            json!({
                "task": TASK,
                "title": "Trip",
                "working": false,
                "entries": [
                    { "at": 5, "kind": { "type": "user_message", "text": "<b>hi</b>" } },
                    { "at": 6, "kind": { "type": "output", "file": 0, "created": true } },
                ],
                "files": [{
                    "path": "plan.md",
                    "size": 3,
                    "blob": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                }],
            })
        );
        assert_eq!(
            serde_json::from_value::<PublishedCopy>(written).unwrap(),
            copy
        );
    }

    #[test]
    fn an_upload_carries_the_id_the_ciphertext_and_the_blobs_by_number() {
        let upload = PublishedUpload {
            id: "a".repeat(43),
            task: TASK.parse().unwrap(),
            document: "AAEC".to_owned(),
            files: vec![PublishedUploadFile {
                number: 2,
                blob: BlobHash::of(b"abc"),
            }],
        };
        let written = serde_json::to_value(&upload).unwrap();

        assert_eq!(
            written,
            json!({
                "id": "a".repeat(43),
                "task": TASK,
                "document": "AAEC",
                "files": [{
                    "number": 2,
                    "blob": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
                }],
            })
        );
        assert_eq!(
            serde_json::from_value::<PublishedUpload>(written).unwrap(),
            upload
        );
    }

    #[test]
    fn an_entry_of_a_kind_this_version_does_not_know_reads_as_unknown() {
        let entry: PublishedEntry =
            serde_json::from_value(json!({ "at": 1, "kind": { "type": "hologram" } })).unwrap();

        assert_eq!(entry.kind, PublishedEntryKind::Unknown);
    }

    #[test]
    fn the_paths_name_the_copy_and_the_task() {
        assert_eq!(published_page_path("abc"), "/p/abc");
        assert_eq!(
            task_path(TASK.parse().unwrap()),
            format!("/v1/tasks/{TASK}")
        );
    }
}
