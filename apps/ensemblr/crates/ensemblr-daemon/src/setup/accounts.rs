//! Who a program is signed in as, for the Harnesses tab and the GitHub rows
//! to show. The bundle never prints it (ADR 0050): an account's email is
//! personal data. Setup carries identities as `Fact::Account` or `Fact::Accounts`.

use std::path::Path;
use std::time::Duration;

use ensemblr_claude::{AuthStatus, Cli};
use ensemblr_core::setup::{Fact, HostAccount, TokenSource};

/// How long `claude auth status` gets.
const LIMIT: Duration = Duration::from_secs(10);

/// Returns the github.com account and token source named in `text` from `gh auth status`.
pub(super) fn gh_account(text: &str) -> Option<Fact> {
    let (line, login) = text.lines().find_map(|line| {
        let (_, rest) = line.split_once("Logged in to github.com account ")?;
        Some((line, rest.split_whitespace().next()?))
    })?;
    let source = line
        .trim()
        .strip_suffix(')')
        .and_then(|line| line.rsplit_once('('))
        .map(|(_, source)| source)
        .filter(|source| matches!(*source, "GH_TOKEN" | "GITHUB_TOKEN"))
        .map_or(TokenSource::Stored, |variable| TokenSource::Environment {
            variable: variable.to_owned(),
        });
    Some(Fact::Accounts(vec![HostAccount {
        host: "github.com".to_owned(),
        user: Some(login.to_owned()),
        source,
    }]))
}

/// [`claude_account`] for the program a probe found, if it found one.
pub(super) async fn claude_account_of(program: Option<&Path>) -> Option<Fact> {
    claude_account(program?).await
}

/// The email, else the organization, Claude Code says it is signed in as.
async fn claude_account(program: &Path) -> Option<Fact> {
    let status = tokio::time::timeout(LIMIT, Cli::at(program).auth_status())
        .await
        .ok()?
        .ok()?;
    let AuthStatus::LoggedIn(account) = status else {
        return None;
    };
    account.email.or(account.organization).map(Fact::Account)
}

/// Converts glab's successful `accounts` into the host facts shown by Setup.
pub(super) fn glab_accounts(accounts: &[crate::glab::GlabHost]) -> Fact {
    Fact::Accounts(
        accounts
            .iter()
            .filter(|account| account.user.is_some())
            .map(|account| HostAccount {
                host: account.host.clone(),
                user: account.user.clone(),
                source: account.source.clone(),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_core::setup::{Fact, HostAccount, TokenSource};

    use super::gh_account;

    /// Checks stored and environment-backed public GitHub accounts from status text.
    #[test]
    fn the_login_comes_from_the_status_line() {
        let text = "github.com\n  ✓ Logged in to github.com account octocat (keyring)\n  - Active account: true";

        for (label, source) in [
            ("keyring", TokenSource::Stored),
            (
                "GH_TOKEN",
                TokenSource::Environment {
                    variable: "GH_TOKEN".into(),
                },
            ),
            (
                "GITHUB_TOKEN",
                TokenSource::Environment {
                    variable: "GITHUB_TOKEN".into(),
                },
            ),
        ] {
            assert_eq!(
                gh_account(&text.replace("keyring", label)),
                Some(Fact::Accounts(vec![HostAccount {
                    host: "github.com".into(),
                    user: Some("octocat".into()),
                    source,
                }]))
            );
        }
        assert_eq!(gh_account("You are not logged in"), None);
    }
}
