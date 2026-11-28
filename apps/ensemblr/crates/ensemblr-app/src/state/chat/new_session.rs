//! New Session from a start block or a failure row (phase 23): a draft
//! tab on the same model, in the same Workspace, with the failed prompt in
//! its draft. The old Session stays, readable.

use ensemblr_core::message::Message;
use ensemblr_core::{ThinkingLevel, WorkspaceId};

use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::state::app::AppState;

impl AppState {
    /// Opens a draft tab in `workspace`, active, whose draft holds `message`
    /// and picks `model` at `thinking` (`None`: the defaults), and returns
    /// its key. The model carries the Harness, so the Session that opens
    /// runs on the same one.
    pub(crate) fn open_new_session_draft(
        &mut self,
        workspace: WorkspaceId,
        message: Message,
        (model, thinking): (Option<String>, Option<ThinkingLevel>),
    ) -> TabKey {
        let number = crate::state::chat::tabs::next_draft();
        let key = TabKey::Draft(number);
        let chat = self.chat_mut();
        let tabs = chat.workspaces.entry(workspace).or_default();
        tabs.drafts.push(number);
        tabs.active = Some(key);
        chat.drafts.insert(
            key,
            Draft {
                cursor: message.text.len(),
                message,
                model,
                thinking,
                ..Draft::default()
            },
        );
        key
    }
}
