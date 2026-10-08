//! What a daemon starts with.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_claude::Cli;

use crate::notify::{Notifier, SilentNotifier};

/// Where the daemon keeps its socket, history, Project directories and
/// Scratch, and what it runs.
#[derive(Clone)]
pub struct Config {
    /// The socket clients connect to. Its directory is made private to the
    /// user.
    pub socket: PathBuf,
    /// The data directory, which must exist: the history database is
    /// `concierge.db` in it, every Project's directory is under `projects/`
    /// and every Task's Scratch under `scratch/`.
    pub data: PathBuf,
    /// The user's home directory: where a Task outside any Project runs at
    /// Home and Full access.
    pub home: PathBuf,
    /// The user's `claude`, or `None` when it couldn't be found. Every Task
    /// then fails to start with a message that says so.
    pub cli: Option<Cli>,
    /// What raises a notification for a permission request nobody is
    /// watching.
    pub notifier: Arc<dyn Notifier>,
}

impl Config {
    /// A configuration that raises no notifications;
    /// [`Config::with_notifier`] sets one.
    #[must_use]
    pub fn new(
        socket: impl Into<PathBuf>,
        data: impl Into<PathBuf>,
        home: impl Into<PathBuf>,
        cli: Option<Cli>,
    ) -> Self {
        Self {
            socket: socket.into(),
            data: data.into(),
            home: home.into(),
            cli,
            notifier: Arc::new(SilentNotifier),
        }
    }

    /// This configuration with `notifier` raising its notifications.
    #[must_use]
    pub fn with_notifier(self, notifier: Arc<dyn Notifier>) -> Self {
        Self { notifier, ..self }
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("socket", &self.socket)
            .field("data", &self.data)
            .field("home", &self.home)
            .field("cli", &self.cli)
            .finish_non_exhaustive()
    }
}
