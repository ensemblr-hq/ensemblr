//! The GitLab hosts `glab` is signed in to, from the Setup report: what Open
//! repository lists and what Quick start's owners come from.

use ensemblr_client::settings::Followed;
use ensemblr_client::{Client, ClientError};
use ensemblr_core::EnvironmentId;
use ensemblr_core::setup::{CheckId, CheckState, Fact, SetupReport};
use ensemblr_runtime::Io;
use gpui::{Context, Task};
use tokio::sync::mpsc;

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

/// What of a Setup report the forge lists depend on: whether the sign-in
/// checks have settled, whether `gh` passes and the `glab` hosts.
fn forge_key(report: &SetupReport) -> (bool, bool, Vec<String>) {
    let github = report
        .checks
        .iter()
        .find(|check| check.id == CheckId::GhSignedIn)
        .is_some_and(|check| check.state.passes());
    (settled(report), github, signed_in_hosts(Some(report)))
}

/// Follows the Setup report of the daemon `client` is connected to, for as
/// long as the receiver lives: which forge hosts that Environment, not this
/// computer, is signed in to. A report arrives first, then one each time the
/// sign-in checks settle or the hosts change, however late a slow `glab`
/// answers; a failure arrives once and ends the feed.
///
/// # Arguments
///
/// * `io`: the runtime the subscription runs on.
/// * `client`: the connection to the Environment's daemon.
fn follow_setup(
    io: &Io,
    client: Client,
) -> mpsc::UnboundedReceiver<Result<SetupReport, ClientError>> {
    io.forward(move |sender| async move {
        let mut subscription = match client.subscribe_setup().await {
            Ok(subscription) => subscription,
            Err(error) => {
                let _gone = sender.send(Err(error));
                return;
            }
        };
        let mut latest = subscription.start().clone();
        let mut sent = forge_key(&latest);
        if sender.send(Ok(latest.clone())).is_err() {
            return;
        }
        loop {
            match subscription.next().await {
                Ok(followed) => latest = absorb(latest, followed),
                Err(error) => {
                    let _gone = sender.send(Err(error));
                    return;
                }
            }
            let key = forge_key(&latest);
            if key != sent {
                sent = key;
                if sender.send(Ok(latest.clone())).is_err() {
                    return;
                }
            }
        }
    })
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

/// Follows the Setup report of `env` through `client` on `io`, as
/// [`follow_setup`] does, handing each answer to `discovered` on the view
/// until the view goes. Returns the task, which the view keeps.
pub(super) fn follow_into<V: 'static>(
    io: &Io,
    client: Client,
    env: EnvironmentId,
    discovered: fn(&mut V, EnvironmentId, Result<SetupReport, ClientError>, &mut Context<'_, V>),
    cx: &mut Context<'_, V>,
) -> Task<()> {
    let mut feed = follow_setup(io, client);
    cx.spawn(async move |this, cx| {
        while let Some(answer) = feed.recv().await {
            if this
                .update(cx, |this, cx| discovered(this, env, answer, cx))
                .is_err()
            {
                return;
            }
        }
    })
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

/// A settled Setup report whose only sign-in is `glab` on each of `hosts`,
/// `gh` signed out, for the dialogs' tests.
#[cfg(test)]
pub(super) fn glab_report(hosts: &[&str]) -> SetupReport {
    let mut report = pending_glab_report(hosts);
    for check in &mut report.checks {
        check.state = if check.id == CheckId::GhSignedIn {
            CheckState::Failed(ensemblr_core::setup::CheckProblem::GhSignedOut)
        } else {
            CheckState::Passed
        };
    }
    report
}

/// The report of a cold daemon: the same checks, still pending, for the
/// dialogs' tests.
#[cfg(test)]
pub(super) fn pending_glab_report(hosts: &[&str]) -> SetupReport {
    use ensemblr_core::setup::{Check, HostAccount, Role, TokenSource};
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
        let mut latest = pending_glab_report(&[]);
        assert!(!settled(&latest));
        latest = absorb(latest, Followed::Disconnected);
        assert!(!settled(&latest));
        latest = absorb(latest, Followed::Resubscribed(passed));
        assert!(settled(&latest));
        assert_eq!(signed_in_hosts(Some(&latest)), ["gitlab.com"]);
    }

    #[test]
    fn a_slow_sign_in_is_a_change_worth_sending_but_a_timestamp_is_not() {
        let cold = pending_glab_report(&[]);
        let mut late = pending_glab_report(&["gitlab.com"]);
        assert_ne!(forge_key(&cold), forge_key(&late), "a late host is news");
        let before = forge_key(&late);
        for check in &mut late.checks {
            check.checked_at_ms = Some(7);
        }
        assert_eq!(
            forge_key(&late),
            before,
            "a re-run with the same answer is not"
        );
        for check in &mut late.checks {
            check.state = CheckState::Passed;
        }
        assert_ne!(forge_key(&late), before, "settling is news");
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
