//! The chat tab's requests (phase 8): storing an attachment for its
//! composer, the `@` file search, moving the tab among its Workspace's,
//! the Workspace's saved Session summaries to attach, and the slash
//! commands a draft's `/` lists.
//! One [`crate::Request::ChatTab`] carries them, and one
//! [`crate::Response::ChatTab`] the answers that aren't a Session's
//! summary.
//!
//! Sending stays `Request::SendMessage`, which carries a
//! [`ensemblr_core::message::Message`] with its attachments in place.

use std::path::PathBuf;

use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::SlashCommandInfo;

/// The most matches one [`ChatTabRequest::SearchFiles`] answers.
pub const SEARCH_MAX: u16 = 50;

/// A chat tab's request. The comment on each names its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "chat_tab", rename_all = "snake_case")]
pub enum ChatTabRequest {
    /// Store or reference an attachment for a live Workspace's composer, at
    /// once, before any message names it → `ChatTab(Attached)`. Equal bytes
    /// under an equal name are stored once.
    StoreAttachment {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What to attach.
        source: AttachmentSource,
    },
    /// The Workspace's files and folders that match `query`, best first →
    /// `ChatTab(FileMatches)`. An empty query lists the top of the tree.
    SearchFiles {
        /// The Workspace.
        workspace: WorkspaceId,
        /// What the user typed after `@`.
        query: String,
        /// The most matches, at most [`SEARCH_MAX`].
        limit: u16,
    },
    /// Move a Session's chat tab before the tab of `before`, or last →
    /// `Session` (its summary, with its new rank).
    MoveSession {
        /// The Session.
        session: SessionId,
        /// The Session whose tab it goes before; `None` puts it last.
        #[serde(default)]
        before: Option<SessionId>,
    },
    /// The Session summaries saved in a Workspace's
    /// `.context/summaries/`, newest first → `ChatTab(Summaries)`. A
    /// Workspace with none, or whose worktree is gone, answers an empty
    /// list.
    ListSummaries {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// The slash commands `harness` offers in a Workspace before any of
    /// its Sessions says → `ChatTab(Commands)`: what its last Session there
    /// listed, else what the Harness listed when the daemon probed it.
    /// `None` names the Harness a new Session opens on.
    ListCommands {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The Harness.
        #[serde(default)]
        harness: Option<HarnessId>,
    },
}

/// A chat tab's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "chat_tab", rename_all = "snake_case")]
pub enum ChatTabResponse {
    /// The attachment, stored or referenced.
    Attached {
        /// It.
        attachment: Attachment,
    },
    /// Files and folders that matched.
    FileMatches {
        /// Best first.
        matches: Vec<FileMatch>,
        /// How far the Workspace's index is.
        state: IndexState,
    },
    /// A Workspace's saved Session summaries.
    Summaries {
        /// Newest first.
        summaries: Vec<SavedSummary>,
    },
    /// The slash commands a Harness offers there; empty when it never
    /// listed any.
    Commands {
        /// As the Harness lists them.
        commands: Vec<SlashCommandInfo>,
    },
}

/// A Session summary an agent recorded with `set_summary`, saved as a
/// Markdown file in its Workspace's `.context/summaries/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSummary {
    /// The Session it summarises, when the file names one.
    #[serde(default)]
    pub session: Option<SessionId>,
    /// Its title, from the file's `# ` line.
    pub title: String,
    /// When it was captured, in milliseconds since the Unix epoch: the
    /// file's own line, or when it was last written.
    pub captured_at: i64,
    /// The file, relative to the worktree, to attach as a Workspace path.
    pub path: PathBuf,
}

/// What to attach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum AttachmentSource {
    /// A file or folder of the Workspace, relative to its worktree:
    /// referenced where it is, never copied.
    Workspace {
        /// Its path in the worktree.
        path: PathBuf,
    },
    /// A file dropped or picked, absolute: copied into the store up to
    /// [`ensemblr_core::attachment::COPY_MAX`], referenced where it is
    /// above that. A picture the app pasted goes through a temporary file
    /// it asks the daemon to remove once stored, so no image travels in a
    /// frame.
    External {
        /// The file.
        path: PathBuf,
        /// The app wrote it for this, so the daemon removes it once stored;
        /// such a file is always copied, up to
        /// [`ensemblr_core::attachment::STORE_MAX`].
        #[serde(default)]
        remove_after: bool,
    },
    /// A file the app uploaded ([`crate::UploadRequest`]), copied into the
    /// store and its upload removed (ADR 0193).
    Uploaded {
        /// The finished upload.
        upload: ensemblr_core::UploadId,
        /// The name the attachment shows.
        name: String,
    },
    /// Text to store: a long paste, a terminal selection (phase 9), a diff
    /// or review threads written out (phase 10), an issue (phase 14).
    Text {
        /// The text.
        text: String,
        /// What it is: `text`, `terminal_selection`, `diff`,
        /// `review_threads` or `issue`.
        kind: AttachmentKind,
        /// What to call it: a terminal selection after its pane, so equal
        /// bytes from two panes stay two attachments.
        name: String,
    },
}

/// Why an attachment couldn't be stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum AttachmentProblem {
    /// The file can't be read, or is gone.
    Unreadable {
        /// The file.
        path: PathBuf,
    },
    /// It is larger than the store takes.
    TooLarge {
        /// Its size.
        bytes: u64,
        /// The most the store takes.
        cap: u64,
    },
    /// A folder outside the Workspace (phase 11): it isn't attached, and
    /// the app offers to link it instead.
    FolderOutsideWorkspace {
        /// The folder.
        path: PathBuf,
    },
}

/// One file or folder that matched a search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMatch {
    /// Its path in the worktree.
    pub path: PathBuf,
    /// It is a folder.
    pub dir: bool,
    /// The character positions of `path`'s text that matched, for the
    /// popup to bold.
    pub positions: Vec<u32>,
}

/// How far a Workspace's file index is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum IndexState {
    /// It is being walked: what matched so far.
    Building,
    /// It holds every file and folder git doesn't ignore.
    Ready,
    /// It stopped at its cap: what is past it doesn't match.
    Capped {
        /// The most paths it holds.
        cap: u32,
    },
}
