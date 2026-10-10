//! The daemon itself, and what it keeps rather than one Task: its build,
//! restarting it, its diagnostics, search and the state of `claude`.

use concierge_protocol::{ClaudeStatus, Diagnostics, Request, Response, SearchHit};

use super::Client;
use crate::error::ClientError;

// The daemon itself: which build it is, and restarting it.
impl Client {
    /// The version of the daemon this client talks to (`0.1.0`), as it said
    /// in its welcome. The protocol matching doesn't make the daemon the
    /// same build as this client's program: a UI updated under a running
    /// daemon compares the two to tell the user to restart it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn daemon_version(&self) -> Result<String, ClientError> {
        Ok(self.connection().await?.daemon_version().to_owned())
    }

    /// Asks the daemon to restart so an upgraded binary replaces it. Without
    /// `now` it waits until no Task is working or waiting for an answer;
    /// with `now` it stops at once, interrupting the turns in progress,
    /// which resume on the next message. Returns how many Tasks the daemon
    /// waits for, zero when it stops at once.
    ///
    /// A systemd user unit or a launchd agent starts it again; nothing
    /// brings back a daemon that nobody supervises.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn restart_daemon(&self, now: bool) -> Result<u32, ClientError> {
        match self.request(Request::RestartWhenIdle { now }).await? {
            Response::Restarting { waiting } => Ok(waiting),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// What the daemon knows about itself, the user's `claude` and this
    /// machine: its version, uptime and socket, where it keeps things and
    /// how much space they take, and which Grants and sandbox work here.
    /// Measuring the space can take a moment on a large Scratch.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn diagnostics(&self) -> Result<Diagnostics, ClientError> {
        match self.request(Request::Diagnostics).await? {
            Response::Diagnostics { diagnostics } => Ok(*diagnostics),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Withdraws a restart that still waits for Tasks to finish.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn cancel_daemon_restart(&self) -> Result<(), ClientError> {
        self.done(Request::CancelRestart).await
    }

    /// The restart that was asked for and hasn't happened yet, by any
    /// client: `Some` with how many Tasks it waits for now (zero when it is
    /// about to happen), or `None` when none is pending. A client that
    /// connects while a restart waits shows it with this.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn daemon_restart_status(&self) -> Result<Option<u32>, ClientError> {
        match self.request(Request::RestartStatus).await? {
            Response::Restarting { waiting } => Ok(Some(waiting)),
            Response::Done => Ok(None),
            _ => Err(ClientError::Unexpected),
        }
    }
}

// Questions about everything the daemon keeps rather than one Task.
impl Client {
    /// Searches every Task's history. Returns the best matches first, at
    /// most `limit` of them (the daemon caps it). A query with no
    /// searchable words matches nothing.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn search(
        &self,
        query: impl Into<String>,
        limit: u32,
    ) -> Result<Vec<SearchHit>, ClientError> {
        let request = Request::Search {
            query: query.into(),
            limit,
        };
        match self.request(request).await? {
            Response::SearchResults { hits } => Ok(hits),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Asks whether the user's `claude` is installed and logged in, so Tasks
    /// can run.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// `claude` that is missing or logged out is an `Ok` answer.
    pub async fn check_claude(&self) -> Result<ClaudeStatus, ClientError> {
        match self.request(Request::CheckClaude).await? {
            Response::Claude { status } => Ok(status),
            _ => Err(ClientError::Unexpected),
        }
    }
}
