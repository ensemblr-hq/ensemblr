//! Trading the code for a token, and keeping the token.
//!
//! Once the server answers, it holds this Machine as signed in under the
//! token it sent, and refuses another sign-in for the Machine until it is
//! signed out (ADR 0011). So the call and the save of its answer run in a
//! task of their own that the request only waits for: a client that goes
//! away mid-request drops the wait, never the token.

use std::sync::Arc;

use concierge_core::SignInCode;
use concierge_protocol::{Failure, FailureKind};
use concierge_sync::client::SyncClient;
use concierge_sync::wire::{ErrorKind, MAX_MACHINE_NAME, SignInRequest};

use super::saved::{self, Saved};
use super::words::{code_stopped, invalid, sync_failure};
use super::{Asking, Inner, Me, Session, State, expire, lock, refuse_signed_in};

/// What a Machine whose host has no name is called.
const UNNAMED: &str = "Unnamed Machine";

impl Inner {
    /// Signs in with the code that is waiting, and answers with what the
    /// new session's first call needs.
    pub(super) async fn sign_in(self: Arc<Self>, code: &str) -> Result<Asking, Failure> {
        let (pending, client, request) = {
            let mut state = self.state.lock().await;
            expire(&mut state);
            refuse_signed_in(&state)?;
            let State::CodeSent(pending) = &*state else {
                return Err(Failure::new(
                    FailureKind::InvalidRequest,
                    "No code is waiting. Send one first.",
                ));
            };
            let code = SignInCode::parse(code).map_err(|error| invalid(&error))?;
            let request = SignInRequest {
                email: pending.email.clone(),
                code,
                machine: self.machine,
                machine_name: machine_name(),
            };
            (pending.id, pending.client.clone(), request)
        };
        tokio::spawn(self.complete(pending, client, request))
            .await
            .map_err(|error| {
                tracing::error!(%error, "the sign-in stopped");
                Failure::new(FailureKind::Internal, "The sign-in stopped.")
            })?
    }

    /// Makes the sign-in call, saves the token it answers with and signs
    /// the Machine in here.
    async fn complete(
        self: Arc<Self>,
        pending: u64,
        client: SyncClient,
        request: SignInRequest,
    ) -> Result<Asking, Failure> {
        let signed = match client.sign_in(&request).await {
            Ok(signed) => signed,
            Err(error) => {
                if error.kind() == Some(ErrorKind::CodeExpired) {
                    let mut state = self.state.lock().await;
                    if matches!(&*state, State::CodeSent(waiting) if waiting.id == pending) {
                        *state = State::SignedOut {
                            notice: Some(code_stopped(&request.email)),
                        };
                    }
                }
                return Err(sync_failure(&error, client.address()));
            }
        };
        let saved = Saved {
            server: client.address().to_string(),
            email: signed.account.email.to_string(),
            account: signed.account.id.to_string(),
            token: signed.token,
        };
        if let Err(error) = saved::write(&self.file, &saved).await {
            tracing::error!(%error, file = %self.file.display(), "couldn't save the signed-in Account");
            // Signed in on the server but not here would leave the server
            // refusing this Machine's next sign-in.
            let _signed_out = client.sign_out_machine(&saved.token, self.machine).await;
            let mut state = self.state.lock().await;
            if matches!(&*state, State::CodeSent(waiting) if waiting.id == pending) {
                *state = State::SignedOut { notice: None };
            }
            return Err(Failure::new(
                FailureKind::Internal,
                format!(
                    "Couldn't save the Account in {}: {error}",
                    self.file.display()
                ),
            ));
        }
        tracing::info!(server = %saved.server, "signed in to an Account");
        let asking = Asking {
            id: self.next_id(),
            client: client.clone(),
            token: saved.token.clone(),
        };
        // Whatever happened here meanwhile, the server and account.json now
        // both say signed in under this token, and only one sign-in for
        // this Machine can succeed at a time.
        let mut state = self.state.lock().await;
        *lock(&self.me) = Me::of(&saved);
        *state = State::SignedIn(Session {
            id: asking.id,
            client,
            saved,
            machines: Vec::new(),
            problem: None,
            sync: None,
        });
        self.start_push(asking.client.clone(), asking.token.clone());
        Ok(asking)
    }
}

/// What the Account's other Machines call this one: the host name, cut to
/// what the server keeps.
pub(super) fn machine_name() -> String {
    let uname = rustix::system::uname();
    let host = uname.nodename().to_string_lossy();
    let host = host.trim();
    if host.is_empty() || host == "localhost" {
        UNNAMED.to_owned()
    } else {
        host.chars().take(MAX_MACHINE_NAME).collect()
    }
}
