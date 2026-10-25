//! The password prompt a setup or run script waits at (Ensemblr 0.2 ADR
//! 0078): its cursor line names a password or passphrase and ends in a
//! colon. That covers `sudo`, `sudo-rs`, `doas`, `ssh` and git over HTTPS,
//! in English and in the common translations. Phase 9, Builder B.

/// The longest prompt recognised, in characters.
pub const MAX_PROMPT: usize = 200;

/// The prompt on `cursor_line`, the text of the row the cursor is on,
/// trimmed: `None` unless it ends in `:` or `：` and names, in any case,
/// `password`, `passphrase`, `passwort`, `mot de passe`, `contraseña`,
/// `пароль` or `κωδικός`, within [`MAX_PROMPT`] characters.
#[must_use]
pub fn detect(cursor_line: &str) -> Option<String> {
    let line = cursor_line.trim();
    if !(line.ends_with(':') || line.ends_with('：')) || line.chars().count() > MAX_PROMPT {
        return None;
    }
    let lower = line.to_lowercase();
    WORDS
        .iter()
        .any(|word| lower.contains(word))
        .then(|| line.to_owned())
}

/// What a prompt names, in lower case: English, German, French, Spanish,
/// Russian and Greek.
const WORDS: [&str; 7] = [
    "password",
    "passphrase",
    "passwort",
    "mot de passe",
    "contraseña",
    "пароль",
    "κωδικός",
];
