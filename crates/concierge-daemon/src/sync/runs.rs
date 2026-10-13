//! "Run now" on a Machine that isn't an Automation's Home machine, and the
//! Home machine starting the Run (ADR 0078).

use std::sync::Arc;

use concierge_core::{Automation, RunCause};
use concierge_protocol::{Failure, FailureKind};
use concierge_sync::client::SyncClient;
use concierge_sync::wire::{MachineToken, RunRequest, RunRequestInfo};

use super::hub::Delivery;
use crate::account::explain;
use crate::registry::{Registry, Shared};

/// Asks the Home machine of `automation` to start a Run, through the Sync
/// server. Returns the name of the Home machine.
///
/// # Errors
///
/// [`FailureKind::SyncServer`] when this Machine isn't signed in to an
/// Account or the server can't be reached or refuses, saying which.
pub(crate) async fn request(shared: &Shared, automation: &Automation) -> Result<String, Failure> {
    let home = super::machine_name(shared, automation.home_machine());
    let Some(session) = super::session(shared).await else {
        return Err(Failure::new(
            FailureKind::SyncServer,
            format!(
                "“{}” runs on {home}, not on this Machine. Sign in to the Account to ask {home} \
                 to run it.",
                automation.name()
            ),
        ));
    };
    let request = RunRequest {
        automation: automation.id(),
        home: automation.home_machine(),
    };
    session
        .client
        .request_run(&session.token, &request)
        .await
        .map_err(|error| {
            Failure::new(
                FailureKind::SyncServer,
                explain(&error, session.client.address()),
            )
        })?;
    tracing::info!(automation = %automation.id(), %home, "asked the Home machine to run an Automation");
    Ok(home)
}

/// Starts a Run for each run request the server holds for this Machine.
pub(super) async fn start_waiting(registry: &Arc<Registry>) {
    let Some((client, token)) = registry.shared.account.session().await else {
        return;
    };
    match client.run_requests(&token).await {
        Ok(waiting) => {
            for request in waiting.requests {
                start_requested(registry, &client, &token, request).await;
            }
        }
        Err(error) => {
            tracing::warn!(%error, "couldn't ask the Sync server for waiting run requests");
        }
    }
}

/// Starts the Run `request` asks for, as "Run now" does here, then tells
/// the server it was seen. A Run that started, or one that can never start,
/// is seen; one the daemon couldn't start for now, as it is stopping, is left
/// for the server to deliver again.
pub(super) async fn start_requested(
    registry: &Arc<Registry>,
    client: &SyncClient,
    token: &MachineToken,
    request: RunRequestInfo,
) {
    let id = request.id;
    match registry.shared.sync.take_run_request(id) {
        Delivery::Fresh => {
            if !start(registry, request).await {
                registry.shared.sync.untake_run_request(id);
                return;
            }
            registry.shared.sync.settle_run_request(id);
        }
        // The delivery that started it answers the server.
        Delivery::InFlight => return,
        Delivery::Settled => {}
    }
    if let Err(error) = client.ack_run_request(token, id).await {
        tracing::warn!(%error, "couldn't tell the Sync server a run request was seen");
    }
}

/// Starts the Run `request` asks for. Returns whether the request is settled:
/// the Run started, or the request can never start one.
async fn start(registry: &Arc<Registry>, request: RunRequestInfo) -> bool {
    let asked_by = request.requested_by.name;
    match registry
        .start_run(request.automation, RunCause::RunNow, Vec::new())
        .await
    {
        Ok(_) => {
            tracing::info!(automation = %request.automation, %asked_by, "started a Run another Machine asked for");
            true
        }
        Err(failure) if is_permanent(&failure) => {
            tracing::warn!(automation = %request.automation, %asked_by, %failure, "a Run another Machine asked for can't start; dropping the request");
            true
        }
        Err(failure) => {
            tracing::warn!(automation = %request.automation, %asked_by, %failure, "couldn't start a Run another Machine asked for; the Sync server asks again");
            false
        }
    }
}

/// Whether a request that failed with `failure` fails again however often it
/// is tried: its Automation is gone, or isn't this Machine's to run.
fn is_permanent(failure: &Failure) -> bool {
    matches!(
        failure.kind,
        FailureKind::UnknownAutomation | FailureKind::InvalidRequest
    )
}

#[cfg(test)]
mod tests {
    use concierge_protocol::{Failure, FailureKind};

    use super::is_permanent;

    #[test]
    fn a_request_for_an_automation_that_is_gone_or_not_ours_is_never_tried_again() {
        for kind in [FailureKind::UnknownAutomation, FailureKind::InvalidRequest] {
            assert!(is_permanent(&Failure::new(kind, "no")), "{kind:?}");
        }
    }

    #[test]
    fn a_request_refused_while_the_daemon_stops_is_left_for_the_next_delivery() {
        assert!(!is_permanent(&Failure::new(
            FailureKind::Internal,
            "Concierge is restarting. Send it again in a moment."
        )));
    }
}
