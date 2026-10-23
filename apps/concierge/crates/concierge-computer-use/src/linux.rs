//! The Linux backend: the xdg-desktop-portal `ScreenCast` and `RemoteDesktop`
//! portals for the screen and input, and the `GlobalShortcuts` portal for
//! the kill switch (ADR 0022).
//!
//! - [`PortalBackend`] starts one combined `RemoteDesktop` session with a
//!   `ScreenCast` monitor source per Computer use session. The compositor
//!   asks the user every time; nothing is persisted. Screenshots come from
//!   the session's `PipeWire` stream (`capture`), input goes in through the
//!   portal's `Notify*` calls. libei through the `reis` crate is the
//!   upgrade path for input.
//! - [`PortalKillSwitch`] binds one shortcut, `CTRL+ALT+SHIFT+Escape` unless
//!   the user picks another, for the length of each session (`shortcut`).
//! - [`PortalBackend`]'s [`Backend::availability`] reads what the portal frontend offers
//!   without showing anything (`probe`).
//!
//! Every portal call goes over a session bus connection of the daemon's
//! own, registered as [`APP_ID`] so the desktop can name who asks.

mod capture;
mod probe;
mod session;
mod shortcut;

use std::time::{Duration, Instant};

use ashpd::{AppID, register_host_app_with_connection};

use crate::backend::{Backend, BackendError, BackendSession, BoxFuture};
// The frames both backends share, here as `super::frame` for `capture` and
// `session`.
use crate::frame;
use crate::kill_switch::{Armed, KillSwitch, KillSwitchError};

/// The app id the daemon gives the portal. Its desktop entry,
/// `dev.soldunov.concierge.daemon.desktop`, is installed with the daemon
/// and hidden from menus.
pub const APP_ID: &str = "dev.soldunov.concierge.daemon";

/// How long the compositor's dialogs, for screen sharing and for the kill
/// switch's shortcut, wait for the user. Running out fails closed.
const PORTAL_PATIENCE: Duration = Duration::from_secs(120);

/// A session bus connection for the portals, registered as [`APP_ID`]. A
/// portal older than the host Registry, or one that refuses the id, still
/// serves the connection, so that isn't a failure.
async fn connection() -> Result<zbus::Connection, String> {
    let connection = zbus::Connection::session().await.map_err(|error| {
        format!(
            "Concierge can't reach the session bus, so it can't find a desktop portal ({error})."
        )
    })?;
    match APP_ID.parse::<AppID>() {
        Ok(app_id) => {
            if let Err(error) = register_host_app_with_connection(connection.clone(), app_id).await
            {
                tracing::debug!(%error, "the portal didn't take the daemon's app id");
            }
        }
        Err(error) => tracing::debug!(%error, "the daemon's app id isn't one the portal takes"),
    }
    Ok(connection)
}

/// The portal backend.
#[derive(Debug, Default)]
pub struct PortalBackend {
    probe: probe::Cache,
}

impl PortalBackend {
    /// The backend for this desktop session. It talks to nothing until
    /// asked.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            probe: probe::Cache::new(),
        }
    }
}

impl Backend for PortalBackend {
    fn availability(&self) -> BoxFuture<'_, Result<(), String>> {
        Box::pin(async move {
            if let Some(answer) = self.probe.fresh(Instant::now()) {
                return answer;
            }
            let answer = probe::probe().await;
            self.probe.keep(Instant::now(), answer.clone());
            answer
        })
    }

    fn start_session(&self) -> BoxFuture<'_, Result<Box<dyn BackendSession>, BackendError>> {
        Box::pin(async {
            let session: Box<dyn BackendSession> = Box::new(session::start().await?);
            Ok(session)
        })
    }
}

/// The kill switch over the `GlobalShortcuts` portal.
#[derive(Debug, Clone, Default)]
pub struct PortalKillSwitch {}

impl PortalKillSwitch {
    /// The kill switch for this desktop session.
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }
}

impl KillSwitch for PortalKillSwitch {
    fn arm(&self) -> BoxFuture<'_, Result<Armed, KillSwitchError>> {
        Box::pin(shortcut::arm())
    }
}
