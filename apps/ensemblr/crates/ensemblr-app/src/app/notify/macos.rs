//! macOS: notifications only log until phase 18 bundles the app, which
//! `UNUserNotificationCenter` needs (phase 7 Q8).

use tokio::sync::mpsc::{self, UnboundedReceiver};

use super::{Notice, Opens};
use crate::runtime::Io;

/// The notifier, which logs.
#[derive(Debug)]
pub(in crate::app) struct Notifier;

impl Notifier {
    /// The notifier, and the clicks that open a Workspace, of which there
    /// are none.
    pub(in crate::app) fn start(_io: &Io) -> (Self, UnboundedReceiver<Opens>) {
        let (_clicks, clicked) = mpsc::unbounded_channel();
        (Self, clicked)
    }

    /// Logs `notice`; the future it answers is ready at once.
    pub(in crate::app) fn post(&self, notice: Notice) -> impl Future<Output = ()> + use<> {
        self.post_with(notice, false)
    }

    /// Logs `notice`; with a bundle, `sound` would play the system's.
    #[expect(
        clippy::unused_self,
        clippy::needless_pass_by_value,
        reason = "the same call as Linux's, which raises the notice"
    )]
    pub(in crate::app) fn post_with(
        &self,
        notice: Notice,
        sound: bool,
    ) -> impl Future<Output = ()> + use<> {
        tracing::info!(summary = %notice.summary, body = %notice.body, sound, "a notification, logged until the app has a bundle");
        std::future::ready(())
    }
}
