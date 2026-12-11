//! A forge's setup as plain data: GitHub's and GitLab's CLI checks read as
//! one forge each, for the Git pane's cards. Both forges are first-class and
//! either alone is enough, so every function here treats them alike.

use std::path::PathBuf;

use ensemblr_core::forge::Forge;
use ensemblr_core::setup::{Check, CheckId, Fact, HostAccount, SetupReport};

use crate::model::onboarding::check;

/// The forges, in the order every screen lists them.
pub(crate) const BOTH: [Forge; 2] = [Forge::Github, Forge::Gitlab];

/// What a forge's CLI found, as its two checks report it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    /// The CLI's version.
    pub(crate) version: Option<String>,
    /// The executable that ran.
    pub(crate) program: Option<PathBuf>,
    /// The CLI's global git protocol, `https` or `ssh`.
    pub(crate) protocol: Option<String>,
    /// The accounts it is signed in to, one per host.
    pub(crate) accounts: Vec<HostAccount>,
}

/// The CLI's own name, as a terminal knows it.
pub(crate) const fn cli(forge: Forge) -> &'static str {
    match forge {
        Forge::Github => "gh",
        Forge::Gitlab => "glab",
    }
}

/// The two checks of `forge`: its CLI is installed, then signed in.
pub(crate) const fn ids(forge: Forge) -> [CheckId; 2] {
    match forge {
        Forge::Github => [CheckId::GhInstalled, CheckId::GhSignedIn],
        Forge::Gitlab => [CheckId::GlabInstalled, CheckId::GlabSignedIn],
    }
}

/// The check that says where `forge` stands: its install while that fails,
/// else its sign-in. `None` before the daemon reported either.
///
/// # Arguments
///
/// * `report`: the setup report.
/// * `forge`: the forge asked about.
pub(crate) fn lead(report: &SetupReport, forge: Forge) -> Option<&Check> {
    let [installed, signed_in] = ids(forge);
    let installed = check(report, installed)?;
    if installed.state.passes() {
        check(report, signed_in).or(Some(installed))
    } else {
        Some(installed)
    }
}

/// What `forge`'s checks found: the version, program and git protocol from
/// the install check, the accounts from the sign-in check while it passes.
///
/// # Arguments
///
/// * `report`: the setup report.
/// * `forge`: the forge asked about.
pub(crate) fn facts(report: &SetupReport, forge: Forge) -> Facts {
    let [installed, signed_in] = ids(forge);
    let mut found = Facts::default();
    for fact in check(report, installed).map_or(&[][..], |check| check.facts.as_slice()) {
        match fact {
            Fact::Version(version) => found.version = Some(version.clone()),
            Fact::Program(path) => found.program = Some(path.clone()),
            Fact::GitProtocol(protocol) => found.protocol = Some(protocol.clone()),
            _ => {}
        }
    }
    if let Some(signed_in) = check(report, signed_in).filter(|check| check.state.passes()) {
        for fact in &signed_in.facts {
            if let Fact::Accounts(accounts) = fact {
                found.accounts.clone_from(accounts);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use ensemblr_core::forge::Forge;
    use ensemblr_core::setup::{
        CheckId, CheckProblem, CheckState, Fact, HostAccount, Role, TokenSource,
    };

    use super::{cli, facts, lead};
    use crate::model::onboarding::testing::{all_but_linear, check};

    fn gitlab_report(
        installed: CheckState,
        signed_in: CheckState,
    ) -> ensemblr_core::setup::SetupReport {
        let mut report = all_but_linear();
        let mut installed = check(CheckId::GlabInstalled, installed);
        installed.facts = vec![
            Fact::Version("1.50.0".to_owned()),
            Fact::Program("/usr/bin/glab".into()),
            Fact::GitProtocol("ssh".to_owned()),
        ];
        let mut signed_in = check(CheckId::GlabSignedIn, signed_in);
        signed_in.role = Role::Optional;
        signed_in.facts = vec![Fact::Accounts(vec![HostAccount {
            host: "gitlab.com".to_owned(),
            user: Some("ada".to_owned()),
            source: TokenSource::Environment {
                variable: "GITLAB_TOKEN".to_owned(),
            },
        }])];
        report.checks.extend([installed, signed_in]);
        report
    }

    #[test]
    fn a_ready_forge_reports_its_version_program_protocol_and_accounts() {
        let report = gitlab_report(CheckState::Passed, CheckState::Passed);
        let found = facts(&report, Forge::Gitlab);
        assert_eq!(found.version.as_deref(), Some("1.50.0"));
        assert_eq!(found.protocol.as_deref(), Some("ssh"));
        assert_eq!(found.program, Some("/usr/bin/glab".into()));
        assert_eq!(found.accounts.len(), 1);
        assert_eq!(cli(Forge::Gitlab), "glab");
    }

    #[test]
    fn accounts_show_only_while_the_sign_in_passes() {
        let signed_out = CheckState::Failed(CheckProblem::GlabSignedOut { hosts: Vec::new() });
        let report = gitlab_report(CheckState::Passed, signed_out);
        assert_eq!(facts(&report, Forge::Gitlab).accounts, Vec::new());
    }

    #[test]
    fn the_install_leads_until_it_passes() {
        let missing = CheckState::Failed(CheckProblem::GlabMissing);
        let report = gitlab_report(missing, CheckState::Pending);
        assert_eq!(
            lead(&report, Forge::Gitlab).map(|check| check.id),
            Some(CheckId::GlabInstalled)
        );
        let report = gitlab_report(CheckState::Passed, CheckState::Pending);
        assert_eq!(
            lead(&report, Forge::Gitlab).map(|check| check.id),
            Some(CheckId::GlabSignedIn)
        );
    }
}
