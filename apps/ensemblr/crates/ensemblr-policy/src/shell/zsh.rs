//! What only zsh expands, runs or writes, which the strict lexer refuses.
//! Codex runs a command under the user's login shell, zsh on macOS, so a
//! lexer that models bash alone passes `${(e)x}` as a plain variable.
//!
//! Harmless in zsh and left alone: history expansion (`!`, off in a shell
//! started with `-c`), `~[name]` (calls the user's own hook) and glob
//! operators (`^`, `~`, `**`) in a word. Glob qualifiers and `=(…)` need a
//! `(`, which the lexer already refuses as a subshell, and a `${…}` flag or
//! switch is outside the plain forms the lexer's `parameter` allows.

use super::lex::Violation;

pub(super) const PARAMETER_FLAGS: Violation = Violation {
    message: "A zsh parameter switch (`$~x`, `$=x`, `$^x`) changes how the value expands: \
              globs, splits or spreads it.",
};
pub(super) const EQUALS_EXPANSION: Violation = Violation {
    message: "A zsh `=name` word expands to a command's path; quote it or write the path.",
};

/// Whether `next`, the byte after a word's first `=`, makes it `=name`.
pub(super) fn names_command(next: Option<u8>) -> bool {
    next.is_some_and(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'/' | b'+' | b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::names_command;

    #[test]
    fn only_a_name_after_the_equals_is_a_command_path() {
        assert!(names_command(Some(b'l')));
        assert!(names_command(Some(b'/')));
        assert!(!names_command(Some(b'=')));
        assert!(!names_command(Some(b' ')));
        assert!(!names_command(None));
    }
}
