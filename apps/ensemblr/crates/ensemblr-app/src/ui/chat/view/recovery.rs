//! The recoveries of a failure row, a notice and the start block (phase 23):
//! New Session and Open Connectors act on the chat tabs themselves, the
//! rest on the open tab's composer.

use gpui::{App, Context, WeakEntity, Window};

use super::ChatTabsView;
use crate::command::chat::Recover;
use crate::model::chat::failure::Recovery;
use crate::ui::chat::composer::ComposerView;

/// Hands `recover`, pressed in a row of `chat`, straight to those chat tabs.
/// A dispatched action travels from the keyboard focus, so it would never
/// reach them while the focus is elsewhere (the sidebar, a terminal); it is
/// the way only for a press with no chat tabs known, from `window`.
pub(crate) fn send(
    chat: Option<&WeakEntity<ChatTabsView>>,
    recover: Recover,
    window: &mut Window,
    cx: &mut App,
) {
    match chat.and_then(WeakEntity::upgrade) {
        Some(chat) => chat.update(cx, |chat, cx| chat.recover(&recover, cx)),
        None => window.dispatch_action(Box::new(recover), cx),
    }
}

impl ChatTabsView {
    /// Runs `recover` on the open tab: on the chat tabs themselves when
    /// [`Self::recover_here`] takes it, on its composer otherwise.
    pub(crate) fn recover(&mut self, recover: &Recover, cx: &mut Context<'_, Self>) {
        if self.recover_here(recover, cx) {
            return;
        }
        if let Some(composer) = self.composer_state(cx) {
            let (recovery, turn) = (recover.recovery, recover.turn);
            composer.update(cx, |composer, cx| match recover.echo {
                Some(echo) => composer.recover_echo(recovery, echo, cx),
                None => composer.recover(recovery, turn, cx),
            });
        }
    }

    /// Runs `recover` when it is New Session or Open Connectors, and says
    /// whether it was: New Session opens a draft tab beside the open one
    /// with the failed prompt in it and the Session's model, Open
    /// Connectors opens the composer's Connectors panel.
    fn recover_here(&mut self, recover: &Recover, cx: &mut Context<'_, Self>) -> bool {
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
            app.chat_mut().open_new_session_draft(
                summary.workspace,
                prompt.unwrap_or_default(),
                pick,
            );
            cx.notify();
        });
    }
}
