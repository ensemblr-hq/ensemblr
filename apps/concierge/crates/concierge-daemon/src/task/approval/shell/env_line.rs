//! The line of `env -S`, split as GNU and BSD `env` split it. It is not the
//! shell's syntax: `;`, `>`, `*`, `~` and backticks are characters like any
//! other.

use std::str::CharIndices;

use super::super::lex::Word;
use super::is_name;

/// What separates arguments outside quotes.
const SPACES: [char; 6] = [' ', '\t', '\n', '\x0b', '\x0c', '\r'];

/// The arguments `env` splits `value`, an `env -S` line, into.
///
/// An argument that holds `${NAME}`, or an expansion of a dynamic value, is
/// dynamic.
///
/// Returns `None` for a line `env` refuses or this reader doesn't model: an
/// escape it doesn't know, `\c` inside double quotes, a `$` without
/// `{NAME}`, or an unfinished quote.
pub(super) fn split(value: &Word) -> Option<Vec<Word>> {
    let line = value.text.as_str();
    let mut words = Vec::new();
    let mut open: Option<(usize, Word)> = None;
    let mut quote = None;
    let mut characters = line.char_indices();
    let mut end = line.len();
    while let Some((at, character)) = characters.next() {
        let rest = characters.as_str();
        if quote.is_none() {
            let underscore = character == '\\' && rest.starts_with('_');
            if underscore || SPACES.contains(&character) {
                characters
                    .by_ref()
                    .take(usize::from(underscore))
                    .for_each(drop);
                words.extend(open.take().map(|open| close(open, line, at, value.dynamic)));
                continue;
            }
            if (character == '#' && open.is_none()) || (character == '\\' && rest.starts_with('c'))
            {
                end = at;
                break;
            }
        }
        let expands = character == '$' && quote != Some('\'');
        if expands && !value.dynamic && !names_variable(rest) {
            return None;
        }
        let read = match character {
            '\'' | '"' if quote.is_none() => {
                quote = Some(character);
                None
            }
            _ if quote == Some(character) => {
                quote = None;
                None
            }
            '\\' => Some(escaped(&mut characters, quote)?),
            _ => Some(character),
        };
        let (_, word) = open.get_or_insert_with(|| (at, Word::default()));
        word.text.extend(read);
        word.dynamic |= expands;
    }
    words.extend(open.map(|open| close(open, line, end, value.dynamic)));
    quote.is_none().then_some(words)
}

/// The argument `open`, which started at its index in `line` and ends at
/// `end`, with what was written for it. `outer_dynamic` says whether the
/// shell filled in part of the line.
fn close(open: (usize, Word), line: &str, end: usize, outer_dynamic: bool) -> Word {
    let (start, word) = open;
    Word {
        raw: line.get(start..end).unwrap_or_default().to_owned(),
        dynamic: word.dynamic || (outer_dynamic && word.text.contains(['$', '`'])),
        ..word
    }
}

/// The character `env` reads for a backslash, `rest` being what follows it,
/// inside `quote`. Takes from `rest` what the escape covers, and returns
/// `None` for an escape `env` refuses.
///
/// BSD `env` reads a backslash before a character of [`SPACES`] as that
/// character; GNU `env` refuses it.
fn escaped(rest: &mut CharIndices<'_>, quote: Option<char>) -> Option<char> {
    let next = rest.as_str().chars().next();
    if quote == Some('\'') && !matches!(next, Some('\\' | '\'')) {
        return Some('\\');
    }
    rest.next();
    match next? {
        '_' => Some(' '),
        'f' => Some('\x0c'),
        'n' => Some('\n'),
        'r' => Some('\r'),
        't' => Some('\t'),
        'v' => Some('\x0b'),
        literal @ ('"' | '#' | '$' | '\'' | '\\') => Some(literal),
        space => SPACES.contains(&space).then_some(space),
    }
}

/// Whether `rest`, what follows a `$`, is the `{NAME}` `env` expands.
fn names_variable(rest: &str) -> bool {
    rest.strip_prefix('{')
        .and_then(|rest| rest.split_once('}'))
        .is_some_and(|(name, _)| is_name(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The texts `line` splits into, or `None` when it can't be read.
    fn texts(line: &str) -> Option<Vec<String>> {
        let value = Word {
            text: line.to_owned(),
            ..Word::default()
        };
        Some(split(&value)?.into_iter().map(|word| word.text).collect())
    }

    #[test]
    fn a_line_splits_as_env_splits_it() {
        let cases: &[(&str, &[&str])] = &[
            (
                "a\x0bb\x0cc\rd\te\nf g",
                &["a", "b", "c", "d", "e", "f", "g"],
            ),
            (r"a\_b", &["a", "b"]),
            (r"\_\_", &[]),
            (r#""a\_b""#, &["a b"]),
            (r"'a\_b\c\n'", &[r"a\_b\c\n"]),
            (r"'a\\b\'c'", &[r"a\b'c"]),
            (r"a\fb\nc\rd\te\vf", &["a\x0cb\nc\rd\te\x0bf"]),
            (r#""a\fb\nc\rd\te\vf""#, &["a\x0cb\nc\rd\te\x0bf"]),
            (r#"a\"\#\$\'\\b"#, &[r##"a"#$'\b"##]),
            (
                "a\\ b\\\tc\\\nd\\\re\\\x0bf\\\x0cg",
                &["a b\tc\nd\re\x0bf\x0cg"],
            ),
            (r"a\cb c", &["a"]),
            (r"a \c b", &["a"]),
            (r#"a\c""#, &["a"]),
            ("a#b #c d", &["a#b"]),
            ("'' #c", &[""]),
            (r"\_#c a", &[]),
            (r"\# #c", &["#"]),
            (r#""a # b" ''"#, &["a # b", ""]),
            ("a;b >c *", &["a;b", ">c", "*"]),
            ("${X} a${_1}b '${1}'", &["${X}", "a${_1}b", "${1}"]),
        ];
        for (line, words) in cases {
            assert_eq!(texts(line).as_deref(), Some(&owned(words)[..]), "{line:?}");
        }
    }

    /// `words` as owned strings.
    fn owned(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn a_line_env_refuses_is_not_read() {
        for line in [
            "a \\", r"a\q", r"a\0", r"a\é", r#""a\q""#, r#""a\c""#, "$X", "${X", "${}", "${1}",
            "\"a", "a'",
        ] {
            assert_eq!(texts(line), None, "{line:?}");
        }
    }

    #[test]
    fn what_env_or_the_shell_fills_in_is_dynamic() {
        for (line, outer, dynamic) in [
            ("${X}", false, true),
            ("'${X}'", false, false),
            (r"\$x", false, false),
            ("$x", true, true),
            ("'`x`'", true, true),
            ("x", true, false),
        ] {
            let value = Word {
                text: line.to_owned(),
                dynamic: outer,
                ..Word::default()
            };
            let words = split(&value).expect(line);
            assert_eq!(
                words.first().map(|word| word.dynamic),
                Some(dynamic),
                "{line:?}"
            );
        }
    }
}
