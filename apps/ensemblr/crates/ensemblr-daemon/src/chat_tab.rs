//! The chat tab's requests (phase 8), each sent to the part that owns it:
//! attachments to `attachments` (Builder C), the `@` search to
//! `files::index`, a tab's place to `sessions::tabs` (Builder A) and the
//! Workspace's saved Session summaries to `summaries`, and the slash
//! commands a draft lists to `sessions::harnesses`.
//! `sessions::handle` sends them here.

use std::sync::Arc;

use ensemblr_protocol::{ChatTabRequest, ChatTabResponse, Failure, Response, SEARCH_MAX};

use crate::shared::Shared;
use crate::{attachments, files, sessions, summaries};

/// The answer to a chat tab's `request`.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: ChatTabRequest,
) -> Result<Response, Failure> {
    match request {
        ChatTabRequest::StoreAttachment { workspace, source } => {
            let attachment = attachments::store(shared, workspace, source).await?;
            Ok(Response::ChatTab(ChatTabResponse::Attached { attachment }))
        }
        ChatTabRequest::SearchFiles {
            workspace,
            query,
            limit,
        } => {
            if limit == 0 || limit > SEARCH_MAX {
                return Err(Failure::InvalidRequest {
                    field: "limit".to_owned(),
                });
            }
            let (matches, state) =
                files::index::search(shared, workspace, &query, limit, true).await?;
            Ok(Response::ChatTab(ChatTabResponse::FileMatches {
                matches,
                state,
            }))
        }
        ChatTabRequest::MoveSession { session, before } => {
            let summary = sessions::tabs::move_session(shared, session, before).await?;
            Ok(Response::Session { summary })
        }
        ChatTabRequest::ListSummaries { workspace } => {
            let summaries = summaries::list(shared, workspace).await?;
            Ok(Response::ChatTab(ChatTabResponse::Summaries { summaries }))
        }
        ChatTabRequest::ListCommands { workspace, harness } => {
            let harnesses = &shared.sessions.harnesses;
            let harness = harness.or_else(|| {
                let config = shared.state.user_config();
                harnesses
                    .choose(None, None, &config)
                    .ok()
                    .map(|choice| choice.harness)
            });
            let commands = harness
                .map(|harness| harnesses.commands(workspace, harness))
                .unwrap_or_default();
            let commands = sessions::factory::merge(commands);
            Ok(Response::ChatTab(ChatTabResponse::Commands { commands }))
        }
    }
}
