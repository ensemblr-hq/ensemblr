//! Whether the user is signed in to Claude Code, and how, from
//! `claude auth status --json`.
//!
//! Claude Code checks its own credentials and reports only the outcome;
//! Concierge never reads them (ADR 0001).

use concierge_harness::LoginStatus;
use serde::Deserialize;

/// How Claude Code reaches a model.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AuthMethod {
    /// A claude.ai login, on a Claude subscription.
    ClaudeAi,
    /// An API key, such as `ANTHROPIC_API_KEY`.
    ApiKey {
        /// Where the key comes from, when Claude Code says: the variable's
        /// name, or a key its own login made.
        source: Option<String>,
    },
    /// A cloud provider, such as Amazon Bedrock or Google Vertex AI.
    CloudProvider {
        /// Claude Code's name for it: `bedrock`, `vertex`, `foundry`.
        provider: String,
    },
    /// A method this crate doesn't know, by Claude Code's name for it, or
    /// empty when it named none.
    Other(String),
}

/// Who Claude Code is signed in as.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Account {
    /// How it reaches a model.
    pub method: AuthMethod,
    /// The account's email, for a claude.ai or Anthropic Console login.
    pub email: Option<String>,
    /// The organization the account belongs to.
    pub organization: Option<String>,
    /// The Claude plan, such as `pro` or `max`.
    pub subscription: Option<String>,
}

/// What `claude auth status` says.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AuthStatus {
    /// Claude Code can make requests, as this account.
    LoggedIn(Account),
    /// Nothing lets it make requests.
    LoggedOut,
}

impl AuthStatus {
    /// Whether the user is logged in, without who as.
    #[must_use]
    pub const fn login(&self) -> LoginStatus {
        match self {
            Self::LoggedIn(_) => LoginStatus::LoggedIn,
            Self::LoggedOut => LoginStatus::LoggedOut,
        }
    }
}

/// Reads `claude auth status --json`, as Claude Code 2.1.296 prints it. It
/// exits non-zero when logged out, so only its output counts. `None` when
/// the output says nothing of a login.
pub(crate) fn parse_auth_status(stdout: &[u8]) -> Option<AuthStatus> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Printed {
        logged_in: bool,
        auth_method: Option<String>,
        api_provider: Option<String>,
        api_key_source: Option<String>,
        email: Option<String>,
        org_name: Option<String>,
        subscription_type: Option<String>,
    }

    let printed: Printed = serde_json::from_slice(stdout).ok()?;
    if !printed.logged_in {
        return Some(AuthStatus::LoggedOut);
    }
    let method = match printed.auth_method.as_deref() {
        Some("claude.ai") => AuthMethod::ClaudeAi,
        Some("api_key") => AuthMethod::ApiKey {
            source: printed.api_key_source,
        },
        Some("third_party") => AuthMethod::CloudProvider {
            provider: printed.api_provider.unwrap_or_default(),
        },
        other => AuthMethod::Other(other.unwrap_or_default().to_owned()),
    };
    Some(AuthStatus::LoggedIn(Account {
        method,
        email: printed.email.filter(|email| !email.is_empty()),
        organization: printed.org_name.filter(|name| !name.is_empty()),
        subscription: printed.subscription_type.filter(|plan| !plan.is_empty()),
    }))
}

#[cfg(test)]
mod tests {
    use super::{Account, AuthMethod, AuthStatus, parse_auth_status};

    fn logged_in(stdout: &[u8]) -> Account {
        match parse_auth_status(stdout) {
            Some(AuthStatus::LoggedIn(account)) => account,
            other => panic!("not logged in: {other:?}"),
        }
    }

    #[test]
    fn a_logged_out_cli_reads_as_logged_out() {
        // What Claude Code 2.1.296 prints, minus its paths.
        let stdout = br#"{"loggedIn": false, "authMethod": "none", "apiProvider": "firstParty"}"#;

        assert_eq!(parse_auth_status(stdout), Some(AuthStatus::LoggedOut));
    }

    #[test]
    fn a_claude_ai_login_names_its_account_and_plan() {
        let account = logged_in(
            br#"{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty",
                 "email": "ada@example.com", "orgId": "1234", "orgName": "Analytical Engines",
                 "subscriptionType": "max"}"#,
        );

        assert_eq!(
            account,
            Account {
                method: AuthMethod::ClaudeAi,
                email: Some("ada@example.com".to_owned()),
                organization: Some("Analytical Engines".to_owned()),
                subscription: Some("max".to_owned()),
            }
        );
    }

    #[test]
    fn an_api_key_says_where_it_comes_from() {
        let account = logged_in(
            br#"{"loggedIn": true, "authMethod": "api_key", "apiProvider": "firstParty",
                 "apiKeySource": "ANTHROPIC_API_KEY"}"#,
        );

        assert_eq!(
            account.method,
            AuthMethod::ApiKey {
                source: Some("ANTHROPIC_API_KEY".to_owned())
            }
        );
        assert_eq!(account.email, None);
    }

    #[test]
    fn bedrock_and_vertex_count_as_logged_in_through_their_provider() {
        for provider in ["bedrock", "vertex"] {
            let stdout = format!(
                r#"{{"loggedIn": true, "authMethod": "third_party", "apiProvider": "{provider}"}}"#
            );

            assert_eq!(
                logged_in(stdout.as_bytes()).method,
                AuthMethod::CloudProvider {
                    provider: provider.to_owned()
                }
            );
        }
    }

    #[test]
    fn a_method_this_crate_does_not_know_is_kept_by_name() {
        let account = logged_in(br#"{"loggedIn": true, "authMethod": "oauth_token"}"#);
        assert_eq!(account.method, AuthMethod::Other("oauth_token".to_owned()));

        let account = logged_in(br#"{"loggedIn": true}"#);
        assert_eq!(account.method, AuthMethod::Other(String::new()));
    }

    #[test]
    fn output_without_a_login_state_is_not_read_as_either() {
        for stdout in [
            b"".as_slice(),
            b"Usage: claude auth",
            br#"{"authMethod": "none"}"#,
        ] {
            assert_eq!(parse_auth_status(stdout), None);
        }
    }
}
