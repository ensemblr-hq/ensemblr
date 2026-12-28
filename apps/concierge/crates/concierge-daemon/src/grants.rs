//! Grants on the daemon's side: turning what a client asks for into an
//! [`Access`], and saying whether this machine can provide each one
//! (ADR 0008, ADR 0022).

use concierge_core::{Access, AccessLevel, Grant, GrantNeedsHigherAccess, Harness};
use concierge_protocol::{Failure, FailureKind, GrantAvailability, GrantStatus};
use ensemblr_claude::Cli;

use crate::computer_use::Broker;

/// What a Task below the floor of a Grant is told.
pub(crate) fn refused(error: GrantNeedsHigherAccess) -> Failure {
    Failure::new(FailureKind::GrantNeedsHigherAccess, error.to_string())
}

/// Refuses a Grant a Task on `harness` can't use.
///
/// # Errors
///
/// [`FailureKind::InvalidRequest`] for the first such Grant in `grants`,
/// naming the Harness it needs.
pub(crate) fn require_working(grants: &[Grant], harness: Harness) -> Result<(), Failure> {
    match grants.iter().find(|grant| !grant.works_on(harness)) {
        None => Ok(()),
        Some(grant) => Err(Failure::new(
            FailureKind::InvalidRequest,
            format!("{grant} needs Claude Code, and this Task runs on {harness}."),
        )),
    }
}

/// The Access of a new Task at `level` that holds `grants`. Every Access the
/// daemon builds from what a client sent comes through here or through
/// [`Task::with_grant`](concierge_core::Task::with_grant), so none can hold a
/// Grant its level doesn't permit.
///
/// # Errors
///
/// [`FailureKind::GrantNeedsHigherAccess`] for the first Grant the level
/// doesn't permit.
pub(crate) fn access_with(level: AccessLevel, grants: &[Grant]) -> Result<Access, Failure> {
    grants
        .iter()
        .try_fold(Access::new(level), |access, grant| {
            access.with_grant(*grant)
        })
        .map_err(refused)
}

/// Whether each Grant can work on this machine. `cli` is the located
/// `claude`, or `None` when there is none; `broker` holds Computer use.
pub(crate) async fn check(cli: Option<&Cli>, broker: &Broker) -> Vec<GrantStatus> {
    vec![
        GrantStatus {
            grant: Grant::BrowserControl,
            availability: browser_control(cli).await,
        },
        GrantStatus {
            grant: Grant::ComputerUse,
            availability: computer_use_on(broker).await,
        },
    ]
}

/// Browser control needs a `claude` that has `--chrome`. Whether the Chrome
/// extension is installed and signed in is Claude Code's to know; the
/// daemon can't see it.
async fn browser_control(cli: Option<&Cli>) -> GrantAvailability {
    const UPDATE: &str = "Update Claude Code to use Browser control: this version has no --chrome.";
    let Some(cli) = cli else {
        return GrantAvailability::Unavailable {
            reason: "Claude Code isn't installed.".to_owned(),
        };
    };
    match cli.supports_chrome().await {
        Ok(true) => GrantAvailability::Available,
        Ok(false) => GrantAvailability::Unavailable {
            reason: UPDATE.to_owned(),
        },
        Err(error) => GrantAvailability::Unavailable {
            reason: format!(
                "Couldn't ask Claude Code whether it supports Browser control. ({error})"
            ),
        },
    }
}

/// What a Task is told when `concierge-computer-use-mcp` isn't next to
/// the daemon.
const NOT_INSTALLED: &str = "Computer use isn't installed.";

/// Whether `broker` can run Computer use here. The desktop is asked only
/// when the MCP server is installed; the backend keeps its answer for a
/// while, so this stays cheap.
async fn computer_use_on(broker: &Broker) -> GrantAvailability {
    let installed = broker.mcp().is_some();
    let desktop = if installed {
        broker.availability().await
    } else {
        Ok(())
    };
    computer_use(installed, desktop)
}

/// Computer use needs its MCP server installed and a desktop whose portals
/// offer the screen, the input and the kill switch (ADR 0022). `desktop` is
/// the backend's answer, which says what is missing.
fn computer_use(installed: bool, desktop: Result<(), String>) -> GrantAvailability {
    if !installed {
        return GrantAvailability::Unavailable {
            reason: NOT_INSTALLED.to_owned(),
        };
    }
    match desktop {
        Ok(()) => GrantAvailability::Available,
        Err(reason) => GrantAvailability::Unavailable { reason },
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, Grant};
    use concierge_protocol::{FailureKind, GrantAvailability};

    use super::{NOT_INSTALLED, access_with, computer_use};

    #[test]
    fn a_grant_the_level_permits_is_held() {
        let access = access_with(AccessLevel::FolderAccess, &[Grant::BrowserControl]).unwrap();

        assert!(access.grants().contains(Grant::BrowserControl));
        assert_eq!(access.level(), AccessLevel::FolderAccess);
    }

    #[test]
    fn a_grant_below_its_floor_fails_with_its_own_kind_and_the_core_message() {
        let failure = access_with(
            AccessLevel::HomeAccess,
            &[Grant::BrowserControl, Grant::ComputerUse],
        )
        .unwrap_err();

        assert_eq!(failure.kind, FailureKind::GrantNeedsHigherAccess);
        assert!(failure.message.contains("Computer use needs Full access"));
    }

    #[test]
    fn computer_use_is_available_with_its_server_on_a_desktop_that_can_run_it() {
        assert_eq!(computer_use(true, Ok(())), GrantAvailability::Available);
    }

    #[test]
    fn computer_use_says_what_the_desktop_lacks() {
        let reason = "Your desktop's portal doesn't offer Remote Desktop.";

        assert_eq!(
            computer_use(true, Err(reason.to_owned())),
            GrantAvailability::Unavailable {
                reason: reason.to_owned()
            }
        );
    }

    #[test]
    fn computer_use_without_its_server_is_not_installed_whatever_the_desktop() {
        for desktop in [Ok(()), Err("No desktop portal is running.".to_owned())] {
            assert_eq!(
                computer_use(false, desktop),
                GrantAvailability::Unavailable {
                    reason: NOT_INSTALLED.to_owned()
                }
            );
        }
    }
}
