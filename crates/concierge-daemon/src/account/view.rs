//! What the clients see of where this Machine stands.

use concierge_core::MachineId;
use concierge_protocol::{AccountMachine, AccountStatus, PendingSignIn, SignedInAccount};

use super::State;

/// What the clients see of `state`.
pub(super) fn view(state: &State, this: MachineId) -> AccountStatus {
    match state {
        State::SignedOut { notice } => AccountStatus::SignedOut {
            notice: notice.clone(),
        },
        State::CodeSent(pending) => AccountStatus::CodeSent(PendingSignIn {
            server: pending.client.address().to_string(),
            email: pending.email.to_string(),
            new_account: pending.new_account,
            expires_at: pending.expires_at,
        }),
        State::SignedIn(session) => AccountStatus::SignedIn(SignedInAccount {
            server: session.saved.server.clone(),
            email: session.saved.email.clone(),
            machines: session
                .machines
                .iter()
                .map(|machine| AccountMachine {
                    id: machine.id,
                    name: machine.name.clone(),
                    this: machine.id == this,
                    signed_in: machine.signed_in,
                    last_seen: machine.last_seen,
                })
                .collect(),
            problem: session.problem.clone(),
            sync: session.sync.clone(),
        }),
    }
}
