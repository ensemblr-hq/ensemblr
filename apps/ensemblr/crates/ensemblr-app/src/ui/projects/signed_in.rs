//! The GitLab hosts `glab` is signed in to, from the Setup report: what Open
//! repository lists and what Quick start's owners come from.

use std::time::Duration;

use ensemblr_client::settings::Followed;
use ensemblr_client::{Client, ClientError};
use ensemblr_core::setup::{CheckId, CheckState, Fact, SetupReport};

/// How long a dialog follows a cold daemon's Setup checks before it settles
/// for what it has.
const SETTLE_LIMIT: Duration = Duration::from_secs(30);

/// Whether the forge sign-in checks have run: a cold daemon reports them
/// pending or running, with no hosts yet.
///
/// # Arguments
///
/// * `report`: a Setup report.
pub(super) fn settled(report: &SetupReport) -> bool {
    report
        .checks
        .iter()
        .filter(|check| matches!(check.id, CheckId::GhSignedIn | CheckId::GlabSignedIn))
        .all(|check| !matches!(check.state, CheckState::Pending | CheckState::Running))
}

/// The Setup report of the daemon `client` is connected to: which forge
/// hosts that Environment, not this computer, is signed in to. Follows the
/// subscription until the sign-in checks settle, so a cold daemon's pending
/// checks never read as "no hosts"; after [`SETTLE_LIMIT`] it returns what it
/// has.
///
/// # Arguments
///
/// * `client`: the connection to the Environment's daemon.
///
/// # Errors
///
/// A [`ClientError`] when the daemon can't be reached or refuses.
pub(super) async fn setup_report(client: Client) -> Result<SetupReport, ClientError> {
    let mut subscription = client.subscribe_setup().await?;
    let deadline = tokio::time::Instant::now() + SETTLE_LIMIT;
    let mut latest = subscription.current().clone();
    while !settled(&latest) {
        match tokio::time::timeout_at(deadline, subscription.next()).await {
            Ok(followed) => latest = absorb(latest, followed?),
            Err(_elapsed) => break,
        }
    }
    Ok(latest)
}

/// The report after `followed`: a change replaces it, a dropped connection
/// keeps it.
///
/// # Arguments
///
/// * `latest`: the report so far.
/// * `followed`: what the subscription just said.
fn absorb(latest: SetupReport, followed: Followed<SetupReport>) -> SetupReport {
    match followed {
        Followed::Changed(report) | Followed::Resubscribed(report) => report,
        Followed::Disconnected => latest,
    }
}

/// The hosts `glab` is signed in to, from the Setup report; none when it
/// isn't signed in or the daemon hasn't said.
///
/// # Arguments
///
/// * `report`: the latest Setup report, if the daemon sent one.
pub(super) fn signed_in_hosts(report: Option<&SetupReport>) -> Vec<String> {
    let mut hosts: Vec<String> = report
        .and_then(|report| report.checks.iter().find(|c| c.id == CheckId::GlabSignedIn))
        .into_iter()
        .flat_map(|check| check.facts.iter())
        .filter_map(|fact| match fact {
            Fact::Accounts(accounts) => Some(accounts),
            _ => None,
        })
        .flatten()
        .map(|account| account.host.to_ascii_lowercase())
        .collect();
    hosts.dedup();
    hosts
}

/// A Setup report whose only sign-in is `glab` on each of `hosts`, `gh`
/// signed out, for the dialogs' tests.
#[cfg(test)]
pub(super) fn glab_report(hosts: &[&str]) -> SetupReport {
    use ensemblr_core::setup::{Check, CheckState, HostAccount, Role, TokenSource};
    let accounts = hosts
        .iter()
        .map(|host| HostAccount {
            host: (*host).to_owned(),
            user: None,
            source: TokenSource::Stored,
        })
        .collect();
    let check = |id, facts| Check {
        id,
        state: CheckState::Pending,
        role: Role::Needed,
        fixes: Vec::new(),
        facts,
        checked_at_ms: None,
        relevant: true,
    };
    SetupReport {
        checks: vec![
            check(CheckId::GhSignedIn, Vec::new()),
            check(CheckId::GlabSignedIn, vec![Fact::Accounts(accounts)]),
        ],
        ..SetupReport::default()
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::setup::{Check, HostAccount, Role, TokenSource};

    use super::*;

    #[test]
    fn a_cold_daemon_is_followed_until_its_checks_settle() {
        let mut passed = glab_report(&["gitlab.com"]);
        for check in &mut passed.checks {
            check.state = CheckState::Passed;
        }
        let mut latest = glab_report(&[]);
        assert!(!settled(&latest));
        latest = absorb(latest, Followed::Disconnected);
        assert!(!settled(&latest));
        latest = absorb(latest, Followed::Resubscribed(passed));
        assert!(settled(&latest));
        assert_eq!(signed_in_hosts(Some(&latest)), ["gitlab.com"]);
    }

    #[test]
    fn the_signed_in_hosts_come_from_the_glab_check() {
        let account = |host: &str| HostAccount {
            host: host.to_owned(),
            user: None,
            source: TokenSource::Stored,
        };
        let mut check = Check {
            id: CheckId::GlabSignedIn,
            state: CheckState::Pending,
            role: Role::Needed,
            fixes: Vec::new(),
            facts: vec![Fact::Accounts(vec![
                account("gitlab.com"),
                account("Git.Corp.Example"),
            ])],
            checked_at_ms: None,
            relevant: true,
        };
        let report = SetupReport {
            checks: vec![check.clone()],
            ..SetupReport::default()
        };
        assert_eq!(
            signed_in_hosts(Some(&report)),
            ["gitlab.com", "git.corp.example"]
        );
        check.facts.clear();
        assert_eq!(
            signed_in_hosts(Some(&SetupReport {
                checks: vec![check],
                ..SetupReport::default()
            })),
            Vec::<String>::new()
        );
        assert_eq!(signed_in_hosts(None), Vec::<String>::new());
    }
}
