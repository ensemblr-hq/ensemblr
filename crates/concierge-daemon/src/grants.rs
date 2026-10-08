//! Grants on the daemon's side: turning what a client asks for into an
//! [`Access`], and saying whether this machine can provide each one
//! (ADR 0008, ADR 0022).

use concierge_claude::Cli;
use concierge_core::{Access, AccessLevel, Grant, GrantNeedsHigherAccess};
use concierge_protocol::{Failure, FailureKind, GrantAvailability, GrantStatus};

/// What a Task below the floor of a Grant is told.
pub(crate) fn refused(error: GrantNeedsHigherAccess) -> Failure {
    Failure::new(FailureKind::GrantNeedsHigherAccess, error.to_string())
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
/// `claude`, or `None` when there is none.
pub(crate) async fn check(cli: Option<&Cli>) -> Vec<GrantStatus> {
    vec![
        GrantStatus {
            grant: Grant::BrowserControl,
            availability: browser_control(cli).await,
        },
        GrantStatus {
            grant: Grant::ComputerUse,
            availability: computer_use(),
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
                "Couldn't ask Claude Code whether it supports Browser control: {error}"
            ),
        },
    }
}

/// Computer use needs the desktop portals and its own MCP server, which
/// come with the `concierge-computer-use` crate (ADR 0022). Until that
/// lands this says so; the next step replaces this function with the real
/// probe.
fn computer_use() -> GrantAvailability {
    GrantAvailability::Unavailable {
        reason: "Not available yet.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, Grant};
    use concierge_protocol::{FailureKind, GrantAvailability};

    use super::{access_with, computer_use};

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
    fn computer_use_is_unavailable_until_its_backend_exists() {
        assert!(matches!(
            computer_use(),
            GrantAvailability::Unavailable { .. }
        ));
    }
}
