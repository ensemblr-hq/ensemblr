//! The daemon itself, and what it keeps rather than one Task: its build,
//! restarting it, its diagnostics, search and the state of `claude`.

use concierge_core::Harness;
use concierge_protocol::{
    Diagnostics, FixAction, HarnessFix, Request, Response, SearchHit, SetupCheck, SignInMethod,
};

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

    /// Asks whether the user's `claude`, `codex` and `pi` are installed,
    /// recent enough and logged in, so Tasks can run, and how a sign-in the
    /// daemon started goes.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// Harness that is missing or logged out is an `Ok` answer.
    pub async fn check_setup(&self) -> Result<SetupCheck, ClientError> {
        match self.request(Request::CheckSetup).await? {
            Response::Setup { check } => Ok(*check),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Has the daemon run `fix` for a Harness: its Install or its Sign-in,
    /// or stop one (ADR 0199). [`Client::check_setup`] says how it goes.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached, or refuses: the
    /// program isn't there to sign in to, an Install is already running,
    /// or the Machine installs nothing.
    pub async fn fix_harness(&self, fix: HarnessFix) -> Result<(), ClientError> {
        self.done(Request::FixHarness(fix)).await
    }

    /// Has the daemon start `claude auth login` for `method`, which opens
    /// the browser for the user to sign in. [`Client::check_setup`] says
    /// how it goes.
    ///
    /// # Errors
    ///
    /// As [`Client::fix_harness`].
    pub async fn sign_in_claude(&self, method: SignInMethod) -> Result<(), ClientError> {
        self.fix_harness(HarnessFix {
            harness: Harness::ClaudeCode,
            action: FixAction::SignIn { method },
        })
        .await
    }

    /// Stops the sign-in the daemon started for Claude Code, if one waits.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn cancel_sign_in(&self) -> Result<(), ClientError> {
        self.fix_harness(HarnessFix {
            harness: Harness::ClaudeCode,
            action: FixAction::StopSignIn,
        })
        .await
    }
}
