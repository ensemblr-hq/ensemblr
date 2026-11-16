//! What only zsh expands, runs or writes, which the strict lexer refuses.
//! Codex runs a command under the user's login shell, zsh on macOS, so a
//! lexer that models bash alone passes `${(e)x}` as a plain variable.
//!
//! Harmless in zsh and left alone: history expansion (`!`, off in a shell
//! started with `-c`), `~[name]` (calls the user's own hook), `${x:|y}`,
//! `${x:*y}` and glob operators (`^`, `~`, `**`) in a word. Glob qualifiers
//! and `=(…)` need a `(`, which the lexer already refuses as a subshell.

use super::lex::{ARITHMETIC, Violation};

pub(super) const PARAMETER_FLAGS: Violation = Violation {
    message: "A zsh parameter flag or switch (`${(e)…}`, `${~x}`, `${=x}`, `$~x`, `$=x`) can \
              evaluate or glob what the value holds.",
};
pub(super) const EQUALS_EXPANSION: Violation = Violation {
    message: "A zsh `=name` word expands to a command's path; quote it or write the path.",
};

/// Why a `${…}` body can't be vouched for beyond bash's own refusals: the
/// old arithmetic form `$[…]` inside it, or a zsh switch.
pub(super) fn parameter_violation(inner: &[u8]) -> Option<Violation> {
    if inner.windows(2).any(|pair| pair == b"$[") {
        Some(ARITHMETIC)
    } else if parameter_switch(inner) {
        Some(PARAMETER_FLAGS)
    } else {
        None
    }
}

/// A `${…}` body that starts with, or holds a nested one that starts with,
/// a flag group `(…)` or one of the `~`, `=`, `^` switches; or holds `$~x`,
/// `$=x` or `$^x`.
fn parameter_switch(inner: &[u8]) -> bool {
    /// Nested spellings; a `${(` also covers a flag group after a `${`.
    const NESTED: [&[u8]; 7] = [b"${(", b"${~", b"${=", b"${^", b"$~", b"$=", b"$^"];
    matches!(inner.first(), Some(b'(' | b'~' | b'=' | b'^'))
        || NESTED
            .iter()
            .any(|needle| inner.windows(needle.len()).any(|window| window == *needle))
}

/// Whether `next`, the byte after a word's first `=`, makes it `=name`.
pub(super) fn names_command(next: Option<u8>) -> bool {
    next.is_some_and(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'/' | b'+' | b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::{
        ARITHMETIC, PARAMETER_FLAGS, names_command, parameter_switch, parameter_violation,
    };

    #[test]
    fn a_body_is_refused_for_the_old_arithmetic_form_or_a_switch() {
        assert_eq!(parameter_violation(b"x:-$[1]"), Some(ARITHMETIC));
        assert_eq!(parameter_violation(b"(e)x"), Some(PARAMETER_FLAGS));
        assert_eq!(parameter_violation(b"x:-$y"), None);
    }

    #[test]
    fn a_switch_or_flag_group_opens_the_body() {
        for inner in ["(e)x", "~x", "=x", "^x", "x:-${(e)y}", "x:-$~y", "x:-$=y"] {
            assert!(parameter_switch(inner.as_bytes()), "{inner}");
        }
        for inner in ["x", "#x", "x:-$y", "x%.rs", "x//a/b", "!x", "x:-(e)"] {
            assert!(!parameter_switch(inner.as_bytes()), "{inner}");
        }
    }

    #[test]
    fn only_a_name_after_the_equals_is_a_command_path() {
        assert!(names_command(Some(b'l')));
        assert!(names_command(Some(b'/')));
        assert!(!names_command(Some(b'=')));
        assert!(!names_command(Some(b' ')));
        assert!(!names_command(None));
    }
}
