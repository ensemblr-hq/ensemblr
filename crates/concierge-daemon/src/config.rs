//! What a daemon starts with.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use concierge_claude::Cli;
use concierge_sandbox::{Sandbox, Unavailable};

use crate::notify::{Notifier, SilentNotifier};

/// Where the daemon keeps its socket, history, Project directories and
/// Scratch, and what it runs.
#[derive(Clone)]
pub struct Config {
    /// The socket clients connect to. Its directory is made private to the
    /// user; every sandbox's session directory goes in it too.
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
    /// The sandbox Tasks below Full access run in, or why there's none. A
    /// Task below Full access then fails to start with that reason, which
    /// says what to change.
    pub sandbox: Result<Sandbox, Unavailable>,
    /// The user's sandbox settings, `sandbox.json`, read each time a
    /// sandbox is prepared. `None` means the defaults.
    pub sandbox_settings: Option<PathBuf>,
    /// The localhost port of the webhook server, which the URL of every
    /// Automation with a webhook Trigger points at.
    pub webhook_port: u16,
}

/// The port the webhook server listens on unless told otherwise.
const DEFAULT_WEBHOOK_PORT: u16 = 47831;

impl Config {
    /// A configuration that raises no notifications and has no sandbox;
    /// [`Config::with_notifier`] and [`Config::with_sandbox`] set them.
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
            sandbox: Err(Unavailable {
                reason: "the daemon was started without one".to_owned(),
                fix: "Tasks at Full access still run.".to_owned(),
            }),
            sandbox_settings: None,
            webhook_port: DEFAULT_WEBHOOK_PORT,
        }
    }

    /// This configuration with `notifier` raising its notifications.
    #[must_use]
    pub fn with_notifier(self, notifier: Arc<dyn Notifier>) -> Self {
        Self { notifier, ..self }
    }

    /// This configuration with `sandbox` for Tasks below Full access.
    #[must_use]
    pub fn with_sandbox(self, sandbox: Result<Sandbox, Unavailable>) -> Self {
        Self { sandbox, ..self }
    }

    /// This configuration with the webhook server on `port`.
    #[must_use]
    pub fn with_webhook_port(self, port: u16) -> Self {
        Self {
            webhook_port: port,
            ..self
        }
    }

    /// This configuration reading the user's sandbox settings from `path`.
    #[must_use]
    pub fn with_sandbox_settings(self, path: impl Into<PathBuf>) -> Self {
        Self {
            sandbox_settings: Some(path.into()),
            ..self
        }
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("socket", &self.socket)
            .field("data", &self.data)
            .field("home", &self.home)
            .field("cli", &self.cli)
            .field("sandbox", &self.sandbox)
            .field("sandbox_settings", &self.sandbox_settings)
            .field("webhook_port", &self.webhook_port)
            .finish_non_exhaustive()
    }
}
