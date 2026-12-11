//! What the bundle never carries: phase 14's redaction set first (every
//! secret put into a process this run, and the live control tokens, each
//! as `[redacted:NAME]`), then Ensemblr 0.2's live control token, the home
//! folder (as `~`), the user's name and the GitHub login.

use std::path::PathBuf;

use crate::config::FORGE_VARIABLES;
use crate::shared::Shared;

/// The variable that carries Ensemblr 0.2's control token, which the
/// daemon may have inherited.
const CONTROL_TOKEN: &str = "ENSEMBLR_CONTROL_TOKEN";

/// A name shorter than this is too common a run of letters to replace.
const SHORTEST_NAME: usize = 3;

/// The whole strings the bundle hides: Ensemblr 0.2's control token, and the
/// value of each forge token variable (ADR 0240), whether the login shell
/// set it or the daemon inherited it. Hosts, directories and protocols are
/// no credentials and stay readable.
///
/// # Arguments
///
/// * `shared` - The daemon's state, which holds the login shell's forge
///   variables.
///
/// # Returns
///
/// The strings to replace, empty ones included.
fn secret_strings(shared: &Shared) -> Vec<String> {
    let mut secrets: Vec<String> = std::env::var(CONTROL_TOKEN).ok().into_iter().collect();
    shared.config.login.for_each(|name, value| {
        if name.contains("TOKEN") {
            secrets.push(value.to_owned());
        }
    });
    secrets.extend(
        FORGE_VARIABLES
            .iter()
            .filter(|name| name.contains("TOKEN"))
            .filter_map(|name| std::env::var(name).ok()),
    );
    secrets
}

/// The replacements, in the order they apply.
#[derive(Debug, Default)]
pub(crate) struct Redaction {
    /// Phase 14's set: each value by its name, longest first.
    values: Vec<(String, Vec<u8>)>,
    /// Whole strings: tokens.
    secrets: Vec<String>,
    /// The home folder.
    home: Option<PathBuf>,
    /// Names replaced where they stand as a word: the user's, the login.
    names: Vec<(String, &'static str)>,
}

impl Redaction {
    /// Returns the secrets and account names `shared` knows to hide.
    pub(crate) fn of(shared: &Shared) -> Self {
        let home = ensemblr_protocol::places::home();
        let user = std::env::var("USER")
            .ok()
            .or_else(|| home.as_ref()?.file_name()?.to_str().map(str::to_owned));
        let login = shared.state.gh_login.get().cloned().flatten();
        let mut names: Vec<(String, &'static str)> = Vec::new();
        names.extend(user.map(|user| (user, "<user>")));
        names.extend(login.map(|login| (login, "<github-login>")));
        names.extend(
            shared
                .review
                .hosts
                .accounts()
                .into_iter()
                .filter_map(|account| account.user.map(|user| (user, "<gitlab-login>"))),
        );
        let (report, _) = crate::setup::snapshot(shared);
        names.extend(report.checks.iter().flat_map(|check| {
            check.facts.iter().flat_map(|fact| match fact {
                ensemblr_core::setup::Fact::Account(user) => vec![(user.clone(), "<account>")],
                ensemblr_core::setup::Fact::Accounts(accounts) => accounts
                    .iter()
                    .filter_map(|account| account.user.clone().map(|user| (user, "<forge-login>")))
                    .collect(),
                _ => Vec::new(),
            })
        }));
        Self {
            values: crate::integrations::secrets::pairs(shared, None),
            secrets: secret_strings(shared),
            home,
            names,
        }
    }

    /// `text` without what this hides.
    pub(crate) fn apply(&self, text: &str) -> String {
        let mut text = if self.values.is_empty() {
            text.to_owned()
        } else {
            let mut redactor = ensemblr_core::terminal::Redactor::with(self.values.clone());
            let mut out = Vec::with_capacity(text.len());
            redactor.finish(text.as_bytes(), &mut out);
            String::from_utf8_lossy(&out).into_owned()
        };
        for secret in self.secrets.iter().filter(|secret| !secret.is_empty()) {
            text = text.replace(secret.as_str(), "<redacted>");
        }
        if let Some(home) = self.home.as_ref().and_then(|home| home.to_str()) {
            let home = home.trim_end_matches('/');
            if !home.is_empty() {
                text = text.replace(home, "~");
            }
        }
        for (name, instead) in &self.names {
            if !name.is_empty()
                && (instead == &"<forge-login>"
                    || instead == &"<account>"
                    || name.chars().count() >= SHORTEST_NAME)
            {
                text = words(&text, name, instead);
            }
        }
        text
    }
}

/// `text` with `name` replaced by `instead` wherever it stands as a word:
/// not inside a longer run of letters, digits, `-` or `_`.
fn words(text: &str, name: &str, instead: &str) -> String {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || matches!(c, '-' | '_'));
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once(name) {
        out.push_str(head);
        if part(head.chars().next_back()) || part(tail.chars().next()) {
            out.push_str(name);
        } else {
            out.push_str(instead);
        }
        rest = tail;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Redaction, words};

    #[test]
    fn bundle_redacts_secrets_tokens_home_and_accounts() {
        let redaction = Redaction {
            values: vec![("API_KEY".to_owned(), b"sk-live-42".to_vec())],
            secrets: vec!["tok-123456".to_owned()],
            home: Some(PathBuf::from("/home/alice/")),
            names: vec![
                ("alice".to_owned(), "<user>"),
                ("alice-gh".to_owned(), "<github-login>"),
            ],
        };
        let text = "token tok-123456 in /home/alice/Ensemblr; user alice, \
                    login alice-gh, malice stays, alice_x stays, key sk-live-42";

        let redacted = redaction.apply(text);

        assert_eq!(
            redacted,
            "token <redacted> in ~/Ensemblr; user <user>, login <github-login>, \
             malice stays, alice_x stays, key [redacted:API_KEY]"
        );
    }

    /// Checks account redaction handles absent and short logins without hanging.
    #[test]
    fn empty_accounts_are_skipped_and_short_logins_are_redacted() {
        let redaction = Redaction {
            names: vec![
                (String::new(), "<forge-login>"),
                ("ab".into(), "<forge-login>"),
            ],
            ..Redaction::default()
        };
        assert_eq!(redaction.apply("login ab"), "login <forge-login>");
    }

    #[test]
    fn a_name_is_replaced_only_as_a_word() {
        assert_eq!(words("bob bobby bob.", "bob", "<u>"), "<u> bobby <u>.");
        assert_eq!(words("", "bob", "<u>"), "");
    }
}
