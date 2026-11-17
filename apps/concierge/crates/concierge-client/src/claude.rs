//! The words for what the daemon checks about the user's `claude`, so the
//! Linux UI's setup screen and Diagnostics, the Mac app and the diagnostics
//! report say it the same way (ADR 0050).

use concierge_protocol::{AuthMethod, ClaudeAccount, ClaudeCheck, SignInMethod};

/// How Claude Code reaches a model, in a few words that follow "with":
/// "Claude Max", "an API key from `ANTHROPIC_API_KEY`", "Amazon Bedrock".
#[must_use]
pub fn how_signed_in(account: &ClaudeAccount) -> String {
    match &account.method {
        AuthMethod::ClaudeAi => account.subscription.as_deref().map_or_else(
            || "a Claude subscription".to_owned(),
            |plan| format!("Claude {}", capitalised(plan)),
        ),
        AuthMethod::ApiKey {
            source: Some(source),
        } => format!("an API key from {source}"),
        AuthMethod::ApiKey { source: None } => "an API key".to_owned(),
        AuthMethod::CloudProvider { provider } => provider_name(provider),
        AuthMethod::Other { name } if name.is_empty() => "Claude Code's own setup".to_owned(),
        AuthMethod::Other { name } => name.clone(),
    }
}

/// Who Claude Code is signed in as, and how, as a line of its own:
/// "ada@example.com · Claude Max", or "Amazon Bedrock" for a login that
/// names no account.
#[must_use]
pub fn signed_in_as(account: &ClaudeAccount) -> String {
    let how = how_signed_in(account);
    account.email.as_ref().map_or_else(
        || capitalised(&how),
        |email| format!("{email} · {}", capitalised(&how)),
    )
}

/// The version of `claude`, and whether Concierge supports it: "2.1.296",
/// or "2.1.250, older than 2.1.290". `None` when it said none.
#[must_use]
pub fn version_text(check: &ClaudeCheck) -> Option<String> {
    Some(versioned(
        check.version.as_deref()?,
        check.outdated,
        &check.oldest_supported,
    ))
}

/// `version`, followed by the oldest one Concierge supports when it is
/// `outdated`. Every Harness's version reads this way.
pub(crate) fn versioned(version: &str, outdated: bool, oldest_supported: &str) -> String {
    if outdated {
        format!("{version}, older than {oldest_supported}")
    } else {
        version.to_owned()
    }
}

/// What a sign-in signs in to: "a Claude subscription", "the Anthropic
/// Console".
#[must_use]
pub const fn sign_in_target(method: SignInMethod) -> &'static str {
    match method {
        SignInMethod::Subscription => "a Claude subscription",
        SignInMethod::Console => "the Anthropic Console",
        SignInMethod::Browser => "your account",
    }
}

/// The command that signs in from a terminal, for when the browser doesn't
/// open: Codex's for [`SignInMethod::Browser`].
#[must_use]
pub const fn sign_in_command(method: SignInMethod) -> &'static str {
    match method {
        SignInMethod::Subscription => "claude auth login",
        SignInMethod::Console => "claude auth login --console",
        SignInMethod::Browser => "codex login",
    }
}

/// The cloud provider Claude Code calls `provider`, by its own name.
fn provider_name(provider: &str) -> String {
    match provider {
        "bedrock" => "Amazon Bedrock".to_owned(),
        "vertex" => "Google Vertex AI".to_owned(),
        "foundry" => "Microsoft Foundry".to_owned(),
        "" => "a cloud provider".to_owned(),
        other => other.to_owned(),
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use concierge_protocol::{AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus};

    use super::{how_signed_in, signed_in_as, version_text};

    fn account(method: AuthMethod) -> ClaudeAccount {
        ClaudeAccount {
            method,
            email: None,
            organization: None,
            subscription: None,
        }
    }

    #[test]
    fn a_claude_login_names_its_plan_and_account() {
        let max = ClaudeAccount {
            email: Some("ada@example.com".to_owned()),
            subscription: Some("max".to_owned()),
            ..account(AuthMethod::ClaudeAi)
        };

        assert_eq!(how_signed_in(&max), "Claude Max");
        assert_eq!(signed_in_as(&max), "ada@example.com · Claude Max");
        assert_eq!(
            how_signed_in(&account(AuthMethod::ClaudeAi)),
            "a Claude subscription"
        );
    }

    #[test]
    fn an_api_key_and_a_cloud_provider_say_how_without_an_account() {
        let key = account(AuthMethod::ApiKey {
            source: Some("ANTHROPIC_API_KEY".to_owned()),
        });
        let bedrock = account(AuthMethod::CloudProvider {
            provider: "bedrock".to_owned(),
        });
        let vertex = account(AuthMethod::CloudProvider {
            provider: "vertex".to_owned(),
        });

        assert_eq!(signed_in_as(&key), "An API key from ANTHROPIC_API_KEY");
        assert_eq!(signed_in_as(&bedrock), "Amazon Bedrock");
        assert_eq!(how_signed_in(&vertex), "Google Vertex AI");
        assert_eq!(
            how_signed_in(&account(AuthMethod::Other {
                name: String::new()
            })),
            "Claude Code's own setup"
        );
    }

    #[test]
    fn an_outdated_version_says_what_concierge_needs() {
        let mut check = ClaudeCheck {
            status: ClaudeStatus::Ready,
            program: None,
            version: Some("2.1.250".to_owned()),
            oldest_supported: "2.1.290".to_owned(),
            outdated: true,
            account: None,
            sign_in: None,
            fixes: concierge_protocol::Fixes::default(),
            restarting: false,
        };
        assert_eq!(
            version_text(&check).as_deref(),
            Some("2.1.250, older than 2.1.290")
        );

        check.outdated = false;
        check.version = Some("2.1.296".to_owned());
        assert_eq!(version_text(&check).as_deref(), Some("2.1.296"));

        check.version = None;
        assert_eq!(version_text(&check), None);
    }
}
