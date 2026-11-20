//! "Run now" on a Machine that isn't one of an Automation's Run machines,
//! and a Run machine starting the Run (ADR 0078, 0092).

use std::sync::Arc;
use std::time::Duration;

use concierge_core::{AccountChoice, Automation, AutomationId};
use concierge_protocol::{Failure, FailureKind};
use concierge_store::Thing;
use ensemblr_sync::wire::{RunRequest, RunRequestId, RunRequestInfo};

use super::ServerSession;
use super::hub::{Delivery, Lane};
use crate::account::explain;
use crate::registry::{Registry, Shared};

/// How long a run request waits for this Machine's log to catch up with the
/// server: on the asking Machine, so the Automation as saved there reaches
/// the server before the request; on a Run machine that can't place the
/// request, so an edit that made it one comes down first. Past it, the
/// request goes on without.
const CATCH_UP_PATIENCE: Duration = Duration::from_secs(10);

/// Asks each Run machine of `automation` to start a Run, through the Sync
/// server. Returns the names of the Machines the server took a request
/// for; one it refused, such as a Machine signed out since, is left out.
///
/// # Errors
///
/// [`FailureKind::SyncServer`] when this Machine isn't signed in to the
/// Automation's Account, or the server took no request, saying why.
pub(crate) async fn request(
    shared: &Shared,
    automation: &Automation,
) -> Result<Vec<String>, Failure> {
    let Some(session) = super::session_for(shared, &Thing::Automation(automation.id())) else {
        return Err(Failure::new(
            FailureKind::SyncServer,
            format!(
                "“{}” doesn't run on this Machine. Sign in to the Account to ask the Machines it \
                 runs on to run it.",
                automation.name()
            ),
        ));
    };
    // An Automation saved here a moment ago has to reach the server before
    // the Run machines hear of the request, or they couldn't place it.
    shared
        .sync
        .catch_up(session.account, CATCH_UP_PATIENCE)
        .await;
    let mut asked = Vec::new();
    let mut refused = None;
    for &machine in automation.machines().chosen().unwrap_or_default() {
        let name = super::machine_name(shared, machine);
        let request = RunRequest {
            automation: automation.id().uuid(),
            home: machine,
        };
        match session.client.request_run(&session.token, &request).await {
            Ok(_) => {
                tracing::info!(automation = %automation.id(), machine = %name, "asked a Run machine to run an Automation");
                asked.push(name);
            }
            Err(error) => {
                tracing::warn!(automation = %automation.id(), machine = %name, %error, "couldn't ask a Run machine to run an Automation");
                refused.get_or_insert(error);
            }
        }
    }
    match refused {
        Some(error) if asked.is_empty() => Err(Failure::new(
            FailureKind::SyncServer,
            explain(&error, session.client.address()),
        )),
        _ => Ok(asked),
    }
}

/// Starts a Run for each run request `session`'s server holds for this
/// Machine. When the server can't be asked, the next round that syncs asks
/// again.
pub(super) async fn start_waiting(registry: &Arc<Registry>, session: &ServerSession, lane: &Lane) {
    match session.client.run_requests(&session.token).await {
        Ok(waiting) => {
            for request in waiting.requests {
                start_requested(registry, session, lane, request).await;
            }
        }
        Err(error) => {
            tracing::warn!(%error, "couldn't ask the Sync server for waiting run requests");
            lane.leave_run_requests();
        }
    }
}

/// Starts the Run `request` asks for, as "Run now" does here, then tells
/// the server it was seen. A Run that started, or one that can never start,
/// is seen; one the daemon couldn't start for now, as it is stopping, is left
/// for the server to deliver again.
pub(super) async fn start_requested(
    registry: &Arc<Registry>,
    session: &ServerSession,
    lane: &Lane,
    request: RunRequestInfo,
) {
    let id = request.id;
    match lane.take_run_request(id) {
        Delivery::Fresh => {
            if !start(registry, session, request).await {
                lane.untake_run_request(id);
                return;
            }
            lane.settle_run_request(id);
        }
        // The delivery that started it answers the server.
        Delivery::InFlight => return,
        Delivery::Settled => {}
    }
    if let Err(error) = session.client.ack_run_request(&session.token, id).await {
        tracing::warn!(%error, "couldn't tell the Sync server a run request was seen");
    }
}

/// The receipt of a started Run, kept in the store's meta in the Run's own
/// transaction, so a request the server delivers again, after a restart or
/// while the first delivery still waits to start, starts no second Run.
fn receipt_key(id: RunRequestId) -> String {
    format!("run-request:{id}")
}

/// Starts the Run `request` asks for. Returns whether the request is settled:
/// the Run started (now or before, by its receipt), or the request can never
/// start one. When this Machine doesn't run the Automation as the Account
/// knows it, the log catches up first: the asking Machine may have made it,
/// or picked this Machine for it, in events that haven't come down yet. If it
/// still isn't placed, the request is dropped when the log did catch up, and
/// left for the server to deliver again when it didn't.
async fn start(registry: &Arc<Registry>, session: &ServerSession, request: RunRequestInfo) -> bool {
    let asked_by = request.requested_by.name;
    let automation = AutomationId::from_uuid(request.automation);
    if !placed(registry, session, automation).await {
        let caught_up = registry
            .shared
            .sync
            .catch_up(session.account, CATCH_UP_PATIENCE)
            .await;
        if !placed(registry, session, automation).await {
            if caught_up {
                tracing::warn!(automation = %request.automation, %asked_by, "a Run another Machine asked for doesn't run on this Machine for the Account that asked; dropping the request");
                return true;
            }
            tracing::warn!(automation = %request.automation, %asked_by, "a Run another Machine asked for can't start before the log catches up; the Sync server asks again");
            return false;
        }
    }
    match registry
        .start_requested_run(
            automation,
            receipt_key(request.id),
            AccountChoice::Account(session.account),
        )
        .await
    {
        Ok(Some(_)) => {
            tracing::info!(automation = %request.automation, %asked_by, "started a Run another Machine asked for");
            true
        }
        Ok(None) => {
            tracing::info!(automation = %request.automation, %asked_by, "a Run another Machine asked for already started; not starting it again");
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

/// Whether `automation` lives in the Account of `session` and this Machine
/// is one of its Run machines there. A request that fails for another
/// reason isn't worth waiting on the log for.
async fn placed(registry: &Registry, session: &ServerSession, automation: AutomationId) -> bool {
    let here = session.stream;
    let home = registry
        .shared
        .store
        .home_now(&Thing::Automation(automation));
    home == AccountChoice::Account(session.account)
        && registry
            .automation(automation)
            .await
            .is_ok_and(|automation| automation.runs_on(here))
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

    use ensemblr_sync::wire::RunRequestId;
    use uuid::Uuid;

    use super::{is_permanent, receipt_key};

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

    #[test]
    fn each_run_request_has_a_receipt_of_its_own() {
        let one = RunRequestId::from_uuid(Uuid::from_u128(1));
        let two = RunRequestId::from_uuid(Uuid::from_u128(2));
        assert_eq!(receipt_key(one), receipt_key(one));
        assert_ne!(receipt_key(one), receipt_key(two));
        assert!(receipt_key(one).starts_with("run-request:"));
    }
}
