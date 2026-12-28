//! Its tab's prompts sent and not yet recorded (`model::chat::echo`): a
//! draft tab's timeline that shows only them, handing them in from
//! `AppState`, the ones its rows show, and the files they carry.

use ensemblr_core::SessionId;
use ensemblr_core::message::PromptId;
use ensemblr_core::timeline::EntryKind;
use gpui::Context;

use super::{SessionTimeline, Settled};
use crate::model::chat::ToolCalls;
use crate::model::chat::echo::{Echo, EchoState};
use crate::model::chat::timeline::Row;

impl SessionTimeline {
    /// A draft tab's timeline, following nothing: it shows the tab's
    /// first prompt on its way to `session`, which doesn't exist yet,
    /// until the tab becomes its Session's.
    pub(crate) fn echoes_only(session: SessionId, cx: &mut Context<'_, Self>) -> Self {
        let mut timeline = Self::empty(session, Vec::new(), Vec::new(), None, ToolCalls::default());
        timeline.settle();
        timeline.watch_scrolling(cx);
        timeline
    }

    /// The kind of the file at `path` a prompt it shows carries, recorded
    /// or still on its way.
    pub(crate) fn attachment_kind(
        &self,
        path: &std::path::Path,
    ) -> Option<ensemblr_core::attachment::AttachmentKind> {
        self.rows.iter().find_map(|row| {
            let tokens = match row {
                Row::Entry(entry) => match &entry.entry.kind {
                    EntryKind::UserPrompt { tokens, .. } => tokens,
                    _ => return None,
                },
                Row::Pending { message, .. } => &message.tokens,
                Row::LoadingOlder | Row::Live => return None,
            };
            tokens
                .iter()
                .find(|token| token.attachment.path == path)
                .map(|token| token.attachment.kind)
        })
    }

    /// Shows its tab's prompts sent and not yet recorded, `echoes`, at
    /// the end, as `AppState` keeps them. A new one brings the view to the
    /// newest entries, as Send does.
    pub(crate) fn set_echoes(&mut self, echoes: &[Echo], cx: &mut Context<'_, Self>) {
        if self.echoes == echoes {
            return;
        }
        let sent = echoes
            .iter()
            .any(|echo| !self.echoes.iter().any(|known| known.id == echo.id));
        self.echoes = echoes.to_vec();
        self.listed
            .retain(|listed| echoes.iter().any(|echo| echo.prompt_id == *listed));
        if sent {
            self.jump_to_latest(cx);
        }
        self.hand_over();
        self.settle();
        self.report(cx);
        cx.notify();
    }

    /// Notes the prompt ids the queue holds now as seen in it, so a queued
    /// echo shows only once it left the queue, not before it got there.
    pub(super) fn note_queued(&mut self) {
        let queued = self.queued_ids();
        for id in queued {
            if !self.listed.contains(&id) {
                self.listed.push(id);
            }
        }
        self.hand_over();
    }

    /// Lets go of each failed echo the queue holds: its row owns the message
    /// now, and only why it waits is left to say.
    fn hand_over(&mut self) {
        let queued = self.queued_ids();
        let settled = &mut self.settled;
        self.echoes.retain(|echo| match &echo.state {
            EchoState::Failed(why) if queued.contains(&echo.prompt_id) => {
                settled.gone.push(echo.id);
                settled.said.push(why.clone());
                false
            }
            _ => true,
        });
    }

    /// Settles the copies of messages taken to edit whose answer was lost,
    /// on a view the daemon sent since: one the queue still holds goes, the
    /// others go back to the composer. A recorded one is gone already.
    pub(super) fn settle_lost(&mut self) {
        let queued = self.queued_ids();
        let settled = &mut self.settled;
        self.echoes.retain(|echo| {
            if echo.state != EchoState::Lost {
                return true;
            }
            if queued.contains(&echo.prompt_id) {
                settled.gone.push(echo.id);
            } else {
                settled.back.push(echo.id);
            }
            false
        });
    }

    /// Tells `AppState` what became of the echoes, through `cx`.
    pub(super) fn report(&mut self, cx: &mut Context<'_, Self>) {
        if self.settled != Settled::default() {
            cx.emit(std::mem::take(&mut self.settled));
        }
    }

    /// The prompt ids its Session's queue holds now.
    fn queued_ids(&self) -> Vec<PromptId> {
        self.detail
            .iter()
            .flat_map(|detail| &detail.queue)
            .filter_map(|queued| queued.prompt_id)
            .collect()
    }

    /// The echoes its rows show: a queued one only once it left the queue.
    pub(super) fn shown_echoes(&self) -> impl Iterator<Item = &Echo> {
        let queued = self.queued_ids();
        let at_work = self.at_work();
        self.echoes
            .iter()
            .filter(move |echo| echo.shows(&queued, &self.listed, at_work))
    }
}
