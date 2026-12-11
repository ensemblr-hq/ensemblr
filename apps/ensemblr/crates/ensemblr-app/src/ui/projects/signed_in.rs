//! The GitLab hosts `glab` is signed in to, from the Setup report: what Open
//! repository lists and what Quick start's owners come from.

use ensemblr_core::setup::{CheckId, Fact, SetupReport};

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

#[cfg(test)]
mod tests {
    use ensemblr_core::setup::{Check, CheckState, HostAccount, Role, TokenSource};

    use super::*;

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
