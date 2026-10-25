//! `config.json` read through `ensemblr_core::config`, its last good copy
//! kept when an edit breaks it, read again whenever `live::Live::config_changes`
//! ticks. Phase 4 never writes it (phase 4, Builder C).
//!
//! Phase 15 (Builder A) makes this module the config service and the one
//! writer of `config.json` in the daemon: [`patch`] applies changes a key
//! at a time, atomically, refusing a file that doesn't parse (ADR 0107);
//! [`subscribe`] follows the file, its diagnostics and the root; an edit
//! from outside reaches subscribers after the watcher's debounce, and the
//! daemon's own write is published once. Phase 12's `update_app_settings`
//! goes through [`patch_as_agent`], never a writer of its own.

use std::io;
use std::path::Path;
use std::sync::{Arc, Weak};

use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::{self, UserConfig};
use ensemblr_protocol::{Failure, RequestId, Response};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// The config service's state: the last good config with its raw value,
/// the file's state and hash, the revision, the subscribers, and the lock
/// every write holds (Builder A fills it in).
#[derive(Debug)]
pub(crate) struct Service {}

impl Service {
    /// The service for a daemon run with `config`; it reads nothing yet.
    pub(crate) fn new(config: &Config) -> Self {
        let _ = config;
        Self {}
    }
}

/// Opens a config subscription → `ConfigSubscribed`, then `config_changed`
/// updates.
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Result<Response, Failure> {
    let _ = (shared, subscriber);
    Err(Failure::Unsupported)
}

/// Ends `subscription` on `connection`, if it is a config subscription.
/// Whether it was.
pub(crate) fn unsubscribe(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let _ = (shared, connection, subscription);
    false
}

/// Ends every config subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Arc<Shared>, connection: ConnectionId) {
    let _ = (shared, connection);
}

/// Applies `changes` from the user, all or none: the new revision.
///
/// # Errors
///
/// `settings_unparseable` for a file that doesn't parse, whose bytes stay
/// as they were; `setting_locked`, `invalid_setting`,
/// `config_changed_on_disk`, `write_failed`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A writes the file off the runtime's workers"
)]
pub(crate) async fn patch(
    shared: &Arc<Shared>,
    changes: Vec<ConfigChange>,
) -> Result<u64, Failure> {
    let _ = (shared, changes);
    Err(Failure::Unsupported)
}

/// [`patch`] for an agent, through phase 12's `update_app_settings`: a
/// change to a setting whose `AgentAccess` isn't `ReadWrite` is refused
/// with `setting_not_writable`, and nothing is written.
///
/// # Errors
///
/// As [`patch`], and `setting_not_writable`.
#[expect(dead_code, reason = "phase 12's update_app_settings calls it")]
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A writes the file off the runtime's workers"
)]
pub(crate) async fn patch_as_agent(
    shared: &Arc<Shared>,
    changes: Vec<ConfigChange>,
) -> Result<u64, Failure> {
    let _ = (shared, changes);
    Err(Failure::Unsupported)
}

/// The wizard is done: `app.onboarding.completedAt` becomes now, by the
/// daemon's clock, through [`patch`].
///
/// # Errors
///
/// As [`patch`].
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A writes it through patch"
)]
pub(crate) async fn finish_onboarding(shared: &Arc<Shared>) -> Result<(), Failure> {
    let _ = shared;
    Err(Failure::Unsupported)
}

/// The config at `path`: the defaults when there is no file, `None` when it
/// can't be read or doesn't parse, so the caller keeps what it had.
pub(crate) fn read(path: &Path) -> Option<UserConfig> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Some(UserConfig::default()),
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read config.json; keeping the last good copy");
            return None;
        }
    };
    match config::parse(&text) {
        Ok(loaded) => {
            for diagnostic in &loaded.diagnostics {
                tracing::warn!(%diagnostic, path = %path.display(), "config.json");
            }
            Some(loaded.config)
        }
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "keeping the last good config.json");
            None
        }
    }
}

/// Reads `config.json` again on every tick of the watcher, until the
/// daemon stops.
pub(crate) fn follow(shared: &Arc<Shared>) {
    let weak: Weak<Shared> = Arc::downgrade(shared);
    let mut changes = shared.live.config_changes();
    let task = tokio::spawn(async move {
        while changes.changed().await.is_ok() {
            let Some(shared) = weak.upgrade() else {
                return;
            };
            if let Some(config) = read(&shared.config.places.config_file()) {
                shared.state.set_user_config(config);
                crate::terminals::config_changed(&shared);
            }
        }
    });
    shared.state.keep_task(task.abort_handle());
}
