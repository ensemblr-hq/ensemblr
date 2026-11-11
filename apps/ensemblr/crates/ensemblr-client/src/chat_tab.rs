//! [`Client`]'s chat tab requests (phase 8): sending a message with its
//! attachments, storing an attachment, the `@` file search, a page after a
//! point, moving a tab, and a Workspace's saved Session summaries.

use std::path::PathBuf;

use ensemblr_core::attachment::Attachment;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::timeline::TimelineSeq;
use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
use ensemblr_protocol::{
    AttachmentSource, ChatTabRequest, ChatTabResponse, FileMatch, IndexState, Request, Response,
    SavedSummary, SessionSummary, SlashCommandInfo, TimelinePage,
};

use crate::client::Client;
use crate::error::ClientError;

/// What a file search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMatches {
    /// Best first.
    pub matches: Vec<FileMatch>,
    /// How far the Workspace's index is.
    pub state: IndexState,
}

impl Client {
    /// Sends a Session `message`: it starts a turn, or, while one runs,
    /// does what `how` asks, config.json's behaviour for
    /// [`SendHow::Auto`].
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as
    /// with `invalid_request` for tokens that don't fit the text.
    pub async fn send(
        &self,
        session: SessionId,
        message: Message,
        how: SendHow,
    ) -> Result<Disposition, ClientError> {
        self.send_as(session, message, (how, None)).await
    }

    /// [`Client::send`], `message` named `prompt_id`: the recorded prompt
    /// carries the id back, so the copy the app shows while it is on its
    /// way becomes the recorded one.
    ///
    /// # Errors
    ///
    /// As [`Client::send`].
    pub async fn send_as(
        &self,
        session: SessionId,
        message: Message,
        (how, prompt_id): (SendHow, Option<PromptId>),
    ) -> Result<Disposition, ClientError> {
        let request = Request::SendMessage {
            prompt_id,
            session,
            message,
            how,
        };
        match self.request(request).await? {
            Response::Sent { disposition } => Ok(disposition),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Stores or references an attachment for `workspace`'s composer.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as
    /// with `attachment` when the file can't be read or is too large.
    pub async fn store_attachment(
        &self,
        workspace: WorkspaceId,
        source: AttachmentSource,
    ) -> Result<Attachment, ClientError> {
        let request = ChatTabRequest::StoreAttachment { workspace, source };
        match self.request(Request::ChatTab(request)).await? {
            Response::ChatTab(ChatTabResponse::Attached { attachment }) => Ok(attachment),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Attaches a file or folder of `workspace`, relative to its worktree.
    ///
    /// # Errors
    ///
    /// As [`Client::store_attachment`].
    pub async fn attach_path(
        &self,
        workspace: WorkspaceId,
        path: impl Into<PathBuf>,
    ) -> Result<Attachment, ClientError> {
        let source = AttachmentSource::Workspace { path: path.into() };
        self.store_attachment(workspace, source).await
    }

    /// `workspace`'s files and folders that match `query`, best first, at
    /// most `limit` ([`ensemblr_protocol::SEARCH_MAX`]).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn search_files(
        &self,
        workspace: WorkspaceId,
        query: impl Into<String>,
        limit: u16,
    ) -> Result<FileMatches, ClientError> {
        let request = ChatTabRequest::SearchFiles {
            workspace,
            query: query.into(),
            limit,
        };
        match self.request(Request::ChatTab(request)).await? {
            Response::ChatTab(ChatTabResponse::FileMatches { matches, state }) => {
                Ok(FileMatches { matches, state })
            }
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Moves a Session's chat tab before `before`'s, or last; its summary
    /// with its new rank.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn move_session(
        &self,
        session: SessionId,
        before: Option<SessionId>,
    ) -> Result<SessionSummary, ClientError> {
        let request = ChatTabRequest::MoveSession { session, before };
        self.session(Request::ChatTab(request)).await
    }

    /// The Session summaries saved in `workspace`'s `.context/summaries/`,
    /// newest first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_summaries(
        &self,
        workspace: WorkspaceId,
    ) -> Result<Vec<SavedSummary>, ClientError> {
        let request = ChatTabRequest::ListSummaries { workspace };
        match self.request(Request::ChatTab(request)).await? {
            Response::ChatTab(ChatTabResponse::Summaries { summaries }) => Ok(summaries),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The slash commands `harness` (`None`: the one a new Session opens
    /// on) offers in `workspace` before any Session there says: for a
    /// draft's `/`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_commands(
        &self,
        workspace: WorkspaceId,
        harness: Option<HarnessId>,
    ) -> Result<Vec<SlashCommandInfo>, ClientError> {
        let request = ChatTabRequest::ListCommands { workspace, harness };
        match self.request(Request::ChatTab(request)).await? {
            Response::ChatTab(ChatTabResponse::Commands { commands }) => Ok(commands),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The `limit` entries of a Session's timeline after `after`, oldest
    /// first: a window coming back down to the latest.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn read_timeline_after(
        &self,
        session: SessionId,
        after: TimelineSeq,
        limit: u32,
    ) -> Result<TimelinePage, ClientError> {
        let request = Request::ReadTimeline {
            session,
            before: None,
            after: Some(after),
            limit,
        };
        match self.request(request).await? {
            Response::Timeline { page } => Ok(page),
            _ => Err(ClientError::Unexpected),
        }
    }
}
