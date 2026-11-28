//! The recoveries of a failure row that act on the chat tabs themselves
//! rather than on the composer (phase 23): New Session and Open Connectors.

use gpui::Context;

use super::ChatTabsView;
use crate::command::chat::Recover;
use crate::model::chat::failure::Recovery;
use crate::ui::chat::composer::ComposerView;

impl ChatTabsView {
    /// Runs `recover` when it is New Session or Open Connectors, and says
    /// whether it was: New Session opens a draft tab beside the open one
    /// with the failed prompt in it and the Session's model, Open
    /// Connectors opens the composer's Connectors panel.
    pub(super) fn recover_here(&mut self, recover: &Recover, cx: &mut Context<'_, Self>) -> bool {
        match recover.recovery {
            Recovery::NewSession => {
                self.new_session_from(recover.turn, cx);
                true
            }
            Recovery::OpenConnectors => {
                if let Some((_, composer)) =
                    self.shown.as_ref().and_then(|shown| shown.composer.clone())
                {
                    composer.update(cx, ComposerView::open_connectors);
                }
                true
            }
            _ => false,
        }
    }

    /// Opens a draft tab with the prompt of `turn` of the open Session, on
    /// its model and Thinking level. The old Session stays, readable.
    fn new_session_from(&mut self, turn: u32, cx: &mut Context<'_, Self>) {
        let Some(timeline) = self
            .current()
            .and_then(|tabs| tabs.read(cx).timeline().cloned())
        else {
            return;
        };
        let (prompt, summary) = timeline.read_with(cx, |timeline, _| {
            (timeline.prompt(turn), timeline.summary().cloned())
        });
        let Some(summary) = summary else {
            return;
        };
        let pick = (summary.model.clone(), summary.thinking);
        self.app.update(cx, |app, cx| {
            app.open_new_session_draft(summary.workspace, prompt.unwrap_or_default(), pick);
            cx.notify();
        });
    }
}
