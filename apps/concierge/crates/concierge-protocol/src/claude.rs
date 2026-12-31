//! Whether the user's `claude` can run Tasks, and signing in to it
//! (ADR 0050).

use std::path::PathBuf;

use ensemblr_base::ClaudeSignInFailure;
use serde::{Deserialize, Serialize};

use crate::fix::Fixes;

/// What the daemon found out about the user's `claude`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ClaudeStatus {
    /// `claude` is installed and logged in.
    Ready,
    /// `claude` is installed, but the user isn't logged in.
    LoggedOut,
    /// The daemon couldn't find `claude`.
    Missing,
    /// `claude` didn't say: it failed to run, or answered something
    /// unexpected.
    Unknown {
        /// What went wrong, in words a person can act on.
        message: String,
    },
}

/// Everything the daemon checks about the user's `claude`: whether it is
/// installed, recent enough and signed in. The Linux UI's setup screen and
/// Settings' Diagnostics both show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaudeCheck {
    /// Whether it can run Tasks: installed and logged in.
    pub status: ClaudeStatus,
    /// The program the daemon runs, or `None` when it found none.
    pub program: Option<PathBuf>,
    /// What `claude --version` said, or `None` when it said nothing usable.
    pub version: Option<String>,
    /// The oldest Claude Code version Concierge supports (`2.1.290`).
    pub oldest_supported: String,
    /// Whether `version` is older than `oldest_supported`. Tasks still run;
    /// the UIs offer an update.
    pub outdated: bool,
    /// Who it is logged in as, while it is.
    pub account: Option<ClaudeAccount>,
    /// The sign-in the daemon started, while it waits for the user or once
    /// it failed. A sign-in that worked shows as `account` instead.
    pub sign_in: Option<SignInProgress>,
    /// Installing it from here, and the Install the daemon started
    /// (ADR 0199).
    pub fixes: Fixes,
    /// The daemon started without a `claude`, has found this one, and
    /// restarts as soon as no Task is busy to run Tasks with it. Clients
    /// reconnect by themselves.
    pub restarting: bool,
}

/// Who Claude Code is logged in as, as `claude auth status` says. Claude
/// Code reports it; Concierge never reads its credentials (ADR 0001).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaudeAccount {
    /// How it reaches a model.
    pub method: AuthMethod,
    /// The account's email, for a Claude subscription or Console login.
    pub email: Option<String>,
    /// The organization the account belongs to.
    pub organization: Option<String>,
    /// The Claude plan, such as `pro` or `max`.
    pub subscription: Option<String>,
}

/// How Claude Code reaches a model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AuthMethod {
    /// A claude.ai login, on a Claude subscription.
    ClaudeAi,
    /// An API key.
    ApiKey {
        /// Where it comes from, when Claude Code says: the variable's name,
        /// such as `ANTHROPIC_API_KEY`, or a key its own login made.
        source: Option<String>,
    },
    /// A cloud provider.
    CloudProvider {
        /// Claude Code's name for it: `bedrock`, `vertex` or `foundry`.
        provider: String,
    },
    /// A method the daemon doesn't know, by Claude Code's name for it, or
    /// empty when it named none.
    Other {
        /// The name.
        name: String,
    },
}

/// Which kind of account `claude auth login` signs in to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignInMethod {
    /// A Claude subscription, through claude.ai. Claude Code's default.
    Subscription,
    /// The Anthropic Console, billed for API use.
    Console,
    /// The program's own browser sign-in, the only one Codex has.
    Browser,
    /// A code typed on a page the program names, the only one Muse Code has.
    DeviceCode,
}

/// The code a [`SignInMethod::DeviceCode`] sign-in shows, and where to type it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInCode {
    /// The one-time code.
    pub code: String,
    /// The page that takes it.
    pub url: String,
}

/// Where a sign-in the daemon started stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SignInProgress {
    /// `claude auth login` runs and waits for the user to finish in the
    /// browser it opened.
    Waiting {
        /// What it signs in to.
        method: SignInMethod,
        /// The last lines it printed, oldest first, for "Show details".
        lines: Vec<String>,
        /// The code and page, once a [`SignInMethod::DeviceCode`] sign-in
        /// has them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        code: Option<SignInCode>,
    },
    /// It ended without signing in.
    Failed {
        /// What it was signing in to.
        method: SignInMethod,
        /// Why, in English a person can act on.
        message: String,
        /// The same as data, for the app to word: a sign-in to Claude Code
        /// has it, one to Codex doesn't.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<ClaudeSignInFailure>,
        /// The last lines it printed, oldest first.
        lines: Vec<String>,
    },
}

#[cfg(test)]
mod tests {
    use ensemblr_base::ClaudeSignInFailure;
    use serde_json::json;

    use super::{
        AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, SignInMethod, SignInProgress,
    };
    use crate::fix::Fixes;

    #[test]
    fn a_check_reads_as_the_clients_expect() {
        let check = ClaudeCheck {
            status: ClaudeStatus::Ready,
            program: Some("/home/ada/.local/bin/claude".into()),
            version: Some("2.1.296".to_owned()),
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: Some(ClaudeAccount {
                method: AuthMethod::CloudProvider {
                    provider: "bedrock".to_owned(),
                },
                email: None,
                organization: None,
                subscription: None,
            }),
            sign_in: Some(SignInProgress::Failed {
                method: SignInMethod::Console,
                message: "claude auth login exited with code 1.".to_owned(),
                why: Some(ClaudeSignInFailure::Ended {
                    code: Some(1),
                    said: String::new(),
                }),
                lines: vec!["Error: no browser".to_owned()],
            }),
            fixes: Fixes::default(),
            restarting: false,
        };

        let value = serde_json::to_value(&check).unwrap();

        assert_eq!(
            value,
            json!({
                "status": {"state": "ready"},
                "program": "/home/ada/.local/bin/claude",
                "version": "2.1.296",
                "oldest_supported": "2.1.290",
                "outdated": false,
                "account": {
                    "method": {"kind": "cloud_provider", "provider": "bedrock"},
                    "email": null,
                    "organization": null,
                    "subscription": null,
                },
                "sign_in": {
                    "state": "failed",
                    "method": "console",
                    "message": "claude auth login exited with code 1.",
                    "why": {"why": "ended", "code": 1, "said": ""},
                    "lines": ["Error: no browser"],
                },
                "fixes": {"install_ways": [], "install": null},
                "restarting": false,
            })
        );
        assert_eq!(serde_json::from_value::<ClaudeCheck>(value).unwrap(), check);
    }
}
