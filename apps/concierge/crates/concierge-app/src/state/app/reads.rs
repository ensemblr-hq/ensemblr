//! Reading from the daemon in the background: the part the Projects, the
//! Automations and the Runs share.

use std::future::Future;

use concierge_client::{Client, ClientError};
use gpui::{Context, Task};

use super::AppState;

impl AppState {
    /// Calls the daemon with `call` on the runtime, then runs `done` here
    /// with what it listed, or with `None` when it couldn't, after logging
    /// why. `settled` runs first either way, to put the returned task away.
    /// Nothing the user asked for failed, so there is no notice; the caller
    /// reads again when it matters.
    ///
    /// Nothing happens, and `None` comes back, when there is no client.
    pub(super) fn read<T, F>(
        &self,
        what: &'static str,
        call: impl FnOnce(Client) -> F,
        settled: impl FnOnce(&mut Self) + 'static,
        done: impl FnOnce(&mut Self, Option<T>, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) -> Option<Task<()>>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let client = self.client.clone()?;
        let read = self.io.run(call(client));
        Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            // The state is gone when the app is quitting.
            let _gone = this.update(cx, |this, cx| {
                settled(this);
                match read {
                    Some(Ok(listed)) => done(this, Some(listed), cx),
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't read the {what}");
                        done(this, None, cx);
                    }
                    // The runtime is shutting down with the app.
                    None => {}
                }
            });
        }))
    }
}
