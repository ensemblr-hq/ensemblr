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
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
pub fn detect(cursor_line: &str) -> Option<String> {
    let _ = cursor_line;
    unimplemented!("phase 9, Builder B")
}
