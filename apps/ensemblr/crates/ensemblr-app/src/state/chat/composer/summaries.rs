//! The Workspace's saved Session summaries (`.context/summaries/`): listed
//! by the daemon when the composer opens and again when its attach menu
//! does, and offered to attach without the chat's own Session's or one
//! attached now (`model::chat::summaries`).

use std::path::PathBuf;

use ensemblr_client::SavedSummary;
use gpui::{App, Context};

use super::ComposerState;
use crate::model::chat::TabKey;
use crate::model::chat::summaries::choices;

impl ComposerState {
    /// Asks the daemon for the Workspace's saved summaries; once they are
    /// in, the composer redraws if they changed, then `then` runs, as the
    /// attach menu rebuilds itself. Nothing happens offline.
    pub(crate) fn load_summaries(
        &self,
        cx: &mut Context<'_, Self>,
        then: impl FnOnce(&mut App) + 'static,
    ) {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (
            app.client_of_workspace(self.workspace).cloned(),
            app.io().cloned(),
        ) else {
            return;
        };
        let workspace = self.workspace;
        let listing = io.run(async move { client.list_summaries(workspace).await });
        cx.spawn(async move |this, cx| {
            match listing.await {
                Some(Ok(saved)) => {
                    let _closed = this.update(cx, |this, cx| {
                        if this.summaries != saved {
                            this.summaries = saved;
                            cx.notify();
                        }
                    });
                }
                Some(Err(error)) => {
                    tracing::debug!(?error, "couldn't list the Workspace's saved summaries");
                }
                None => {}
            }
            cx.update(then);
        })
        .detach();
    }

    /// The summaries this chat may attach, newest first: not its own
    /// Session's, nor one in the field now, on its way there, or in the
    /// tray.
    pub(crate) fn summary_choices(&self, cx: &App) -> Vec<SavedSummary> {
        let own = match self.tab {
            TabKey::Session(session) => Some(session),
            TabKey::Draft(_) => None,
        };
        choices(&self.summaries, own, &self.attached_paths(cx))
            .into_iter()
            .cloned()
            .collect()
    }

    /// What is attached now, by path: the field's tokens as the draft
    /// holds them, the summaries on their way into it, and the tray. A
    /// token deleted or sent has left the draft, so it no longer counts.
    pub(super) fn attached_paths(&self, cx: &App) -> Vec<PathBuf> {
        let field = self
            .app
            .read(cx)
            .chat()
            .drafts
            .get(&self.tab)
            .into_iter()
            .flat_map(|draft| &draft.message.tokens)
            .map(|token| &token.attachment);
        let tray = self.tray.iter().filter_map(|item| item.attachment.as_ref());
        field
            .chain(tray)
            .map(|attachment| attachment.path.clone())
            .chain(self.summaries_storing.values().cloned())
            .collect()
    }
}
