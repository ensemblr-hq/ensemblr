//! The Continue at reset switch of a rate-limit row (phase 23): asks the
//! daemon to arm or disarm it. The Session's summary carries the answer
//! back; a refusal is said in the row.

use gpui::{App, Entity};

use super::timeline::SessionTimeline;
use crate::strings::failures;

impl SessionTimeline {
    /// Asks the daemon to turn Continue at reset `on` for `timeline`'s
    /// Session. A refusal, such as nothing waiting for a reset, is kept
    /// for the row to say; a press that goes through clears the last one.
    pub(crate) fn set_continue_at_reset(timeline: &Entity<Self>, on: bool, cx: &mut App) {
        let request = timeline.read_with(cx, |timeline, _| {
            let (client, io) = (timeline.client.clone()?, timeline.io.clone()?);
            Some((client, io, timeline.session))
        });
        let Some((client, io, session)) = request else {
            return;
        };
        let asking = io.run(async move { client.continue_at_reset(session, on).await });
        let timeline = timeline.clone();
        cx.spawn(async move |cx| {
            let refused = match asking.await {
                Some(Ok(_)) => None,
                Some(Err(error)) => {
                    tracing::warn!(%error, "turning Continue at reset on or off failed");
                    Some(failures::of(&error))
                }
                None => Some(failures::of(&ensemblr_client::ClientError::Disconnected)),
            };
            cx.update(|cx| {
                timeline.update(cx, |timeline, cx| {
                    timeline.continue_refused = refused;
                    timeline.bump();
                    cx.notify();
                });
            });
        })
        .detach();
    }
}
