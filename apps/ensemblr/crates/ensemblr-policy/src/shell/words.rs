//! What the tolerant readers (AFK's deny list and the heavy classifier)
//! share: a segment's words past its assignments and keywords, the
//! wrappers that run another command, and the shells that run a script.

use super::lex::Segment;

/// How deep `bash -c` and `nix develop -c` are followed.
pub(super) const MAX_DEPTH: u8 = 4;

/// `env`'s options whose value is the next word.
const ENV_VALUED: &[&str] = &["-u", "-C", "--unset", "--chdir"];

/// `flock`'s options whose value is the next word.
const FLOCK_VALUED: &[&str] = &["-w", "-E", "--timeout", "--conflict-exit-code"];

/// Words that come before a segment's command without being it.
const KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "do", "while", "until", "!", "{", "}",
];

/// The words `segment` runs: past its assignments and shell keywords.
pub(super) fn words(segment: &Segment) -> Vec<&str> {
    let mut head = true;
    segment
        .words
        .iter()
        .filter(|word| {
            head &= word.assignment || (word.literal && KEYWORDS.contains(&word.text.as_str()));
            !head
        })
        .map(|word| word.text.as_str())
        .collect()
}

/// A program's name without its directory.
pub(super) fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// `words` past the wrappers that run the command after them: `env`,
/// `time`, `nice`, `sudo`, `doas`, `timeout`, `nohup`, `exec`, `command`,
/// `builtin`, with their options, and `flock` with its lock file. An `env`
/// that splits its command out of a string stays, for [`inner`] to read.
pub(super) fn unwrap<'a, 'b>(mut words: &'b [&'a str]) -> &'b [&'a str] {
    while let Some((&head, rest)) = words.split_first() {
        words = match basename(head) {
            "env" => {
                if split_string(rest).is_some() {
                    return words;
                }
                let rest = options(rest, ENV_VALUED);
                let assignments = rest
                    .iter()
                    .take_while(|word| {
                        word.split_once('=')
                            .is_some_and(|(name, _)| !name.is_empty())
                    })
                    .count();
                rest.get(assignments..).unwrap_or_default()
            }
            "nice" => options(rest, &["-n", "--adjustment"]),
            "sudo" | "doas" => options(
                rest,
                &["-u", "-g", "-C", "-D", "-h", "-p", "-r", "-t", "-U"],
            ),
            "timeout" => {
                let rest = options(rest, &["-s", "-k", "--signal", "--kill-after"]);
                rest.get(1..).unwrap_or_default()
            }
            "flock" => options(rest, FLOCK_VALUED).get(1..).unwrap_or_default(),
            "time" | "nohup" | "exec" | "command" | "builtin" => options(rest, &[]),
            _ => return words,
        };
    }
    words
}

/// `words` past their leading options, `valued` ones with the word after.
pub(super) fn options<'a, 'b>(mut words: &'b [&'a str], valued: &[&str]) -> &'b [&'a str] {
    while let Some((&word, rest)) = words.split_first() {
        if word == "--" {
            return rest;
        }
        if !word.starts_with('-') || word == "-" {
            break;
        }
        words = if takes_next(word, valued) {
            rest.get(1..).unwrap_or_default()
        } else {
            rest
        };
    }
    words
}

/// Whether `option`, a word starting with `-`, takes the word after it as
/// its value: it is one of `valued`, or a cluster of short options whose
/// first valued letter is its last. A value written onto the letter is part
/// of the word.
fn takes_next(option: &str, valued: &[&str]) -> bool {
    if option.starts_with("--") {
        return valued.contains(&option);
    }
    let mut letters = option.chars().skip(1);
    let found = letters.any(|letter| {
        valued
            .iter()
            .any(|flag| flag.len() == 2 && flag.ends_with(letter))
    });
    found && letters.next().is_none()
}

/// The command line `env`'s `-S` (`--split-string`) holds among the options
/// in `args`, and the words after it, which `env` appends to it.
fn split_string<'a, 'b>(args: &'b [&'a str]) -> Option<(&'a str, &'b [&'a str])> {
    let mut args = args;
    while let Some((&word, rest)) = args.split_first() {
        if word == "--" || word == "-" || !word.starts_with('-') {
            return None;
        }
        let attached = match word.strip_prefix("--") {
            Some(long) => {
                let (name, value) = long
                    .split_once('=')
                    .map_or((long, None), |(name, value)| (name, Some(value)));
                long_match(&["--split-string"], name).map(|_| value.unwrap_or_default())
            }
            None => word
                .split_once('S')
                .filter(|(letters, _)| !letters.contains(['u', 'C']))
                .map(|(_, value)| value),
        };
        match attached {
            Some("") => return rest.split_first().map(|(&line, rest)| (line, rest)),
            Some(line) => return Some((line, rest)),
            None => {}
        }
        args = if takes_next(word, ENV_VALUED) {
            rest.get(1..).unwrap_or_default()
        } else {
            rest
        };
    }
    None
}

/// The words GNU `env -S` makes of `line`, by its own rules rather than a
/// shell's. Blanks and an unquoted `\_` separate words, and `\_` inside
/// double quotes is a space. Single quotes keep every backslash but the one
/// before `'` or `\`. A `#` starting a word, or an unquoted `\c`, ends the
/// line.
///
/// `${NAME}` stays as written, since its value isn't known here, and a line
/// `env` would refuse is still read as far as it goes.
fn env_split(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut chars = line.chars().peekable();
    while let Some(next) = chars.next() {
        let kept = match next {
            '\'' | '"' if quote.is_none() => {
                quote = Some(next);
                word.get_or_insert_default();
                continue;
            }
            _ if quote == Some(next) => {
                quote = None;
                continue;
            }
            ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r' if quote.is_none() => {
                words.extend(word.take());
                continue;
            }
            '#' if word.is_none() => break,
            '\\' if quote != Some('\'') || matches!(chars.peek(), Some('\'' | '\\')) => {
                match chars.next() {
                    Some('_') if quote.is_none() => {
                        words.extend(word.take());
                        continue;
                    }
                    Some('_') => ' ',
                    Some('c') if quote.is_none() => break,
                    Some('f') => '\x0c',
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    Some('v') => '\x0b',
                    Some(escaped) => escaped,
                    None => break,
                }
            }
            other => other,
        };
        word.get_or_insert_default().push(kept);
    }
    words.extend(word);
    words
}

/// What a shell or a dev shell runs instead of itself.
pub(super) enum Inner<'a, 'b> {
    /// `bash -c '<script>'`, or the `-c '<script>'` `flock` runs.
    Script(&'a str),
    /// `env` and the words it runs for `env -S '<line>' <args…>`: the line
    /// split, then the arguments as they are.
    Split(Vec<String>),
    /// `nix develop … -c <command…>`.
    Words(&'b [&'a str]),
}

/// What `words` runs inside a shell (`bash -c`, `sh -c`, `zsh -c`, …), a
/// dev shell (`nix develop -c`, `nix shell --command`), out of `env -S`'s
/// string or as `flock`'s `-c` script, which is what [`unwrap`] leaves of
/// it, if they do.
pub(super) fn inner<'a, 'b>(words: &'b [&'a str]) -> Option<Inner<'a, 'b>> {
    let (&head, rest) = words.split_first()?;
    match basename(head) {
        "bash" | "sh" | "zsh" | "dash" | "ksh" => {
            let mut rest = rest.iter();
            while let Some(&word) = rest.next() {
                if word.starts_with("--") {
                    continue;
                }
                let letters = word.strip_prefix('-')?;
                if letters.contains('c') {
                    return rest.next().map(|script| Inner::Script(script));
                }
                if letters.contains('o') {
                    rest.next();
                }
            }
            None
        }
        "env" => split_string(rest).map(|(line, after)| {
            Inner::Split(
                std::iter::once("env".to_owned())
                    .chain(env_split(line))
                    .chain(after.iter().map(|&word| word.to_owned()))
                    .collect(),
            )
        }),
        "-c" | "--command" => rest.first().map(|&script| Inner::Script(script)),
        "nix" if matches!(rest.first(), Some(&("develop" | "shell"))) => {
            let at = rest
                .iter()
                .position(|word| matches!(*word, "-c" | "--command"))?;
            Some(Inner::Words(rest.get(at + 1..).unwrap_or_default()))
        }
        _ => None,
    }
}

/// What one segment's `words` run: the shell script or dev-shell command
/// they hold, read by `nested` or `run` one level deeper, or else the
/// program they start, read by `program`.
///
/// # Arguments
///
/// * `words` - One segment's words, past its assignments and keywords.
/// * `depth` - How deep the shell nesting already is.
/// * `nested` - Reads a `-c` script one level deeper.
/// * `program` - Reads a program's basename and its arguments.
///
/// # Returns
///
/// What `nested` or `program` found, or `None` when `words` are empty.
pub(super) fn dispatch<T>(
    words: &[&str],
    depth: u8,
    nested: fn(&str, u8) -> Option<T>,
    program: fn(&str, &[&str]) -> Option<T>,
) -> Option<T> {
    let words = unwrap(words);
    if depth < MAX_DEPTH {
        match inner(words) {
            Some(Inner::Script(script)) => return nested(script, depth + 1),
            Some(Inner::Split(split)) => {
                return dispatch(&borrowed(&split), depth + 1, nested, program);
            }
            Some(Inner::Words(words)) => return dispatch(words, depth + 1, nested, program),
            None => {}
        }
    }
    let (&head, rest) = words.split_first()?;
    program(basename(head), rest)
}

/// `words` as the readers take them.
pub(super) fn borrowed(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

/// Whether a heredoc opened by `words` is read as commands: they run a
/// shell with no `-c` script, directly or inside a wrapper or dev shell.
fn feeds_shell(words: &[&str]) -> bool {
    let words = unwrap(words);
    match inner(words) {
        Some(Inner::Script(_)) => false,
        Some(Inner::Split(split)) => starts_shell(unwrap(&borrowed(&split))),
        Some(Inner::Words(words)) => feeds_shell(words),
        None => starts_shell(words),
    }
}

/// Whether the program `words` start with is a shell.
fn starts_shell(words: &[&str]) -> bool {
    words
        .first()
        .is_some_and(|&head| matches!(basename(head), "bash" | "sh" | "zsh" | "dash" | "ksh"))
}

/// Whether `segment` is a line of a heredoc's body that no shell reads: text
/// a command was given, not a command.
pub(super) fn is_data(segment: &Segment) -> bool {
    segment
        .heredoc_opener
        .as_ref()
        .is_some_and(|opener| !feeds_shell(&words(opener)))
}

/// The flag of `flags` (canonical `--name`s) that the long option `name`
/// (without its `--` and value) spells, abbreviated or whole.
pub(super) fn long_match<'f>(flags: &[&'f str], name: &str) -> Option<&'f str> {
    if name.is_empty() {
        return None;
    }
    flags.iter().copied().find(|flag| {
        flag.strip_prefix("--")
            .is_some_and(|canonical| canonical.starts_with(name))
    })
}

#[cfg(test)]
mod tests {
    use super::{Inner, env_split, inner, long_match, unwrap};

    #[test]
    fn wrappers_come_off_and_shells_open() {
        let words = [
            "sudo", "-u", "me", "env", "A=1", "nice", "-n", "5", "timeout", "10", "cargo", "test",
        ];
        assert_eq!(unwrap(&words), ["cargo", "test"]);
        assert!(matches!(
            inner(&["bash", "-lc", "git rebase"]),
            Some(Inner::Script("git rebase"))
        ));
        assert!(matches!(
            inner(&["nix", "develop", ".#x", "-c", "cargo", "test"]),
            Some(Inner::Words(["cargo", "test"]))
        ));
        assert!(inner(&["bash", "script.sh"]).is_none());
    }

    #[test]
    fn env_splits_its_string_by_its_own_rules() {
        assert_eq!(env_split(r"cargo\_test"), ["cargo", "test"]);
        assert_eq!(env_split("\t cargo \n test "), ["cargo", "test"]);
        assert_eq!(
            env_split(r#"sh -c "cargo\_test""#),
            ["sh", "-c", "cargo test"]
        );
        assert_eq!(env_split(r#"a'b c'd "" e\tf"#), ["ab cd", "", "e\tf"]);
        assert_eq!(env_split(r"'a\_b\'c\\d'"), [r"a\_b'c\d"]);
        assert_eq!(
            env_split("a;b $(c) ${D} e#f"),
            ["a;b", "$(c)", "${D}", "e#f"]
        );
        assert_eq!(env_split(r"a\_#b c"), ["a"]);
        assert_eq!(env_split(r"a\cb c"), ["a"]);
        assert_eq!(env_split(r"\#a\"), ["#a"]);
    }

    #[test]
    fn a_long_flag_matches_its_abbreviations() {
        assert_eq!(long_match(&["--output"], "outp"), Some("--output"));
        assert_eq!(long_match(&["--output"], "output-indicator-new"), None);
        assert_eq!(long_match(&["--output"], ""), None);
    }
}
