//! What the bundle never carries: Ensemblr 0.2's live control token, the
//! home folder (as `~`), the user's name and the GitHub login. Phase 14's
//! streaming redactor, fed every resolved secret, goes first once it lands;
//! this is the path and account pass after it.

use std::path::PathBuf;

use crate::shared::Shared;

/// The variable that carries Ensemblr 0.2's control token, which the
/// daemon may have inherited.
const CONTROL_TOKEN: &str = "ENSEMBLR_CONTROL_TOKEN";

/// A name shorter than this is too common a run of letters to replace.
const SHORTEST_NAME: usize = 3;

/// The replacements, in the order they apply.
#[derive(Debug, Default)]
pub(super) struct Redaction {
    /// Whole strings: tokens.
    secrets: Vec<String>,
    /// The home folder.
    home: Option<PathBuf>,
    /// Names replaced where they stand as a word: the user's, the login.
    names: Vec<(String, &'static str)>,
}

impl Redaction {
    /// What `shared`'s daemon knows to hide.
    pub(super) fn of(shared: &Shared) -> Self {
        let home = ensemblr_protocol::places::home();
        let user = std::env::var("USER")
            .ok()
            .or_else(|| home.as_ref()?.file_name()?.to_str().map(str::to_owned));
        let login = shared.state.gh_login.get().cloned().flatten();
        let mut names: Vec<(String, &'static str)> = Vec::new();
        names.extend(user.map(|user| (user, "<user>")));
        names.extend(login.map(|login| (login, "<github-login>")));
        Self {
            secrets: std::env::var(CONTROL_TOKEN).ok().into_iter().collect(),
            home,
            names,
        }
    }

    /// `text` without what this hides.
    pub(super) fn apply(&self, text: &str) -> String {
        let mut text = text.to_owned();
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
            if name.chars().count() >= SHORTEST_NAME {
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
            secrets: vec!["tok-123456".to_owned()],
            home: Some(PathBuf::from("/home/alice/")),
            names: vec![
                ("alice".to_owned(), "<user>"),
                ("alice-gh".to_owned(), "<github-login>"),
            ],
        };
        let text = "token tok-123456 in /home/alice/Ensemblr-next; user alice, \
                    login alice-gh, malice stays, alice_x stays";

        let redacted = redaction.apply(text);

        assert_eq!(
            redacted,
            "token <redacted> in ~/Ensemblr-next; user <user>, login <github-login>, \
             malice stays, alice_x stays"
        );
    }

    #[test]
    fn a_name_is_replaced_only_as_a_word() {
        assert_eq!(words("bob bobby bob.", "bob", "<u>"), "<u> bobby <u>.");
        assert_eq!(words("", "bob", "<u>"), "");
    }
}
