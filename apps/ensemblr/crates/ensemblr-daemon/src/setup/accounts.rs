//! Who a program is signed in as, for the Harnesses tab and the GitHub rows
//! to show. The bundle never prints it (ADR 0050): an account's email is
//! personal data, and `Fact::Account` is the only place it travels.

use std::path::Path;
use std::time::Duration;

use ensemblr_claude::{AuthStatus, Cli};
use ensemblr_core::setup::Fact;

/// How long `claude auth status` gets.
const LIMIT: Duration = Duration::from_secs(10);

/// The login `gh auth status` names, from a line such as
/// `✓ Logged in to github.com account octocat (keyring)`.
pub(super) fn gh_account(text: &str) -> Option<Fact> {
    text.lines()
        .find_map(|line| line.split_once(" account ").map(|(_, rest)| rest))
        .and_then(|rest| rest.split_whitespace().next())
        .map(|login| Fact::Account(login.to_owned()))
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
            .map(|account| ensemblr_core::setup::HostAccount {
                host: account.host.clone(),
                user: account.user.clone(),
                source: account.source.clone(),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_core::setup::Fact;

    use super::gh_account;

    #[test]
    fn the_login_comes_from_the_status_line() {
        let text = "github.com\n  ✓ Logged in to github.com account octocat (keyring)\n  - Active account: true";

        assert_eq!(gh_account(text), Some(Fact::Account("octocat".to_owned())));
        assert_eq!(gh_account("You are not logged in"), None);
    }
}
