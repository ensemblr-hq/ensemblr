//! Restart Agent: ends a Session's Harness process, which the next message
//! resumes (phase 23). A user action, allowed in every mode.

use gpui::{AnyWindowHandle, App, Entity};

use super::timeline::SessionTimeline;
use crate::command::failures::Facts;
use crate::state::toast;

impl SessionTimeline {
    /// Asks the daemon to restart `timeline`'s Session's Harness when it
    /// runs. A refusal is told in a toast on `window`; success needs
    /// nothing, as the Session's summary follows.
    pub(crate) fn restart_harness(timeline: &Entity<Self>, window: AnyWindowHandle, cx: &mut App) {
        let request = timeline.read_with(cx, |timeline, _| {
            let runs =
                Facts::of(timeline).permits(crate::command::failures::FailureCommand::Restart);
            let (client, io) = (timeline.client.clone()?, timeline.io.clone()?);
            runs.then_some((client, io, timeline.session))
        });
        let Some((client, io, session)) = request else {
            return;
        };
        let restarting = io.run(async move { client.restart_harness(session).await });
        cx.spawn(async move |cx| match restarting.await {
            Some(Ok(_)) => {}
            Some(Err(error)) => {
                tracing::warn!(%error, "restarting a Session's Harness failed");
                cx.update(|cx| toast::push(window, toast::refusal(&error), cx));
            }
            None => {
                let text =
                    crate::strings::failures::of(&ensemblr_client::ClientError::Disconnected);
                cx.update(|cx| toast::error(window, text, cx));
            }
        })
        .detach();
    }

    /// Asks the daemon to stop `timeline`'s Session's turn, for the Not
    /// responding popover's Stop. A refusal is told in a toast on `window`.
    pub(crate) fn stop_turn(timeline: &Entity<Self>, window: AnyWindowHandle, cx: &mut App) {
        let request = timeline.read_with(cx, |timeline, _| {
            Some((
                timeline.client.clone()?,
                timeline.io.clone()?,
                timeline.session,
            ))
        });
        let Some((client, io, session)) = request else {
            return;
        };
        let stopping = io.run(async move { client.interrupt_session(session).await });
        cx.spawn(async move |cx| {
            if let Some(Err(error)) = stopping.await {
                tracing::warn!(%error, "stopping a Session's turn failed");
                cx.update(|cx| toast::push(window, toast::refusal(&error), cx));
            }
        })
        .detach();
    }
}
