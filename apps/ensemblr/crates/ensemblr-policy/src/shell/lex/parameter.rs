//! The `${…}` bodies Strict vouches for, and nothing else: bash and zsh
//! give `${…}` a grammar too rich to refuse form by form (an assignment, a
//! subscript, an offset or an indirection evaluates arithmetic, which runs
//! `a[$(cmd)]`; a transformation or a zsh flag runs what the value holds),
//! so Strict allows only a name, a length, or a default, alternative,
//! strip or replacement whose word is literal text, `$name` or `${name}`.

use super::Violation;

pub(super) const UNREADABLE: Violation = Violation {
    message: "Only a plain `${name}`, a length (`${#name}`), or a default, alternative, strip or \
              replacement whose text is literal (`${name:-text}`, `${name%.rs}`, \
              `${name//a/b}`) can be read ahead of time; a `${…}` that assigns, subscripts, \
              slices, transforms or nests more can run commands.",
};

/// Whether Strict can vouch for `body`, a `${…}` between its braces:
/// `name`, `#name`, a special parameter (`${1}`, `${@}`, `${!}`), or a name
/// or positional, one of `:-`, `-`, `:+`, `+`, `%`, `#`, `/`, and a
/// [`plain_word`].
pub(super) fn readable(body: &[u8]) -> bool {
    match body {
        [special] if special.is_ascii_digit() || b"@*#?$!-".contains(special) => return true,
        [b'#', name @ ..] if name_len(name) == name.len() && !name.is_empty() => return true,
        _ => {}
    }
    let head = match name_len(body) {
        0 => body.iter().take_while(|byte| byte.is_ascii_digit()).count(),
        len => len,
    };
    match body.get(head..) {
        Some([]) => head > 0,
        Some([b':', b'-' | b'+', word @ ..] | [b'-' | b'+' | b'%' | b'#' | b'/', word @ ..]) => {
            head > 0 && plain_word(word)
        }
        _ => false,
    }
}

/// Literal text with `$name` and `${name}` in it: no quote, escape,
/// backtick, newline, subscript, paren, redirection or other brace, so
/// nothing in it evaluates, substitutes or nests.
fn plain_word(word: &[u8]) -> bool {
    let mut rest = word;
    while let Some((&byte, after)) = rest.split_first() {
        rest = match byte {
            b'$' => match after {
                [b'{', inner @ ..] => {
                    let len = name_len(inner);
                    match inner.get(len..) {
                        Some([b'}', tail @ ..]) if len > 0 => tail,
                        _ => return false,
                    }
                }
                _ => match name_len(after) {
                    0 => return false,
                    len => after.get(len..).unwrap_or_default(),
                },
            },
            b'\'' | b'"' | b'\\' | b'`' | b'\n' | b'[' | b']' | b'(' | b')' | b'{' | b'}'
            | b'<' | b'>' => return false,
            _ => after,
        };
    }
    true
}

/// How long the shell name `bytes` starts with is: a letter or `_`, then
/// letters, digits and `_`.
pub(super) fn name_len(bytes: &[u8]) -> usize {
    match bytes.first() {
        Some(&byte) if byte == b'_' || byte.is_ascii_alphabetic() => bytes
            .iter()
            .take_while(|&&byte| byte == b'_' || byte.is_ascii_alphanumeric())
            .count(),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::readable;

    #[test]
    fn names_lengths_and_literal_defaults_strips_and_replacements_read() {
        for body in [
            "HOME",
            "_",
            "1",
            "10",
            "@",
            "!",
            "#",
            "#x",
            "x:-default",
            "x-a",
            "x:+a b",
            "x+a",
            "1:-a",
            "x%.rs",
            "x%%.*",
            "x##*/",
            "x//a/b",
            "x/#a/b",
            "x:-$y",
            "XDG:-${HOME}/.config",
            "x:-~/a:b",
        ] {
            assert!(readable(body.as_bytes()), "{body}");
        }
    }

    #[test]
    fn everything_else_is_refused() {
        for body in [
            "",
            "x@P",
            "y:-${_@P}",
            "y:-${x:-a}",
            "x:=a",
            "x=a",
            "HOME:x:1",
            "HOME:1",
            "x[i]",
            "#x[0]",
            "!x",
            "!_",
            "x:?a",
            "x:-$(id)",
            "x:-`id`",
            "x:-$[1]",
            "x:-$((1))",
            "x:-<(id)",
            "x:-a[$y]",
            "x:-'a'",
            "x:-\"a\"",
            "HOME\\\n:1:3",
            "_@\\\nP",
            "x:-a\nb",
            "(e)x",
            "~x",
            "=x",
            "^x",
            "x:-$~y",
            "x:h",
            "x:|y",
        ] {
            assert!(!readable(body.as_bytes()), "{body:?}");
        }
    }
}
