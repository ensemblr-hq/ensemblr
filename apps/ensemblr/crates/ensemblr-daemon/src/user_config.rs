//! `config.json` read through `ensemblr_core::config`, its last good copy
//! kept when an edit breaks it, read again whenever `live::Live::config_changes`
//! ticks. Phase 4 never writes it (phase 4, Builder C).

use std::io;
use std::path::Path;
use std::sync::{Arc, Weak};

use ensemblr_core::config::{self, UserConfig};

use crate::shared::Shared;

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
            }
        }
    });
    shared.state.keep_task(task.abort_handle());
}
