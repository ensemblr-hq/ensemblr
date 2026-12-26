//! What the tolerant readers (AFK's deny list, the Harness launch, the
//! `ensemblr` CLI's and the heavy classifier) share: a segment's words past
//! its assignments and keywords, the wrappers that run another command, and
//! the shells that run a script.

use std::collections::{BTreeSet, VecDeque};

use super::lex::Segment;

/// How deep `bash -c` scripts, and the scripts a wrapper is given, are
/// followed.
const MAX_DEPTH: u8 = 4;

/// How many scripts one segment's wrappers are followed into. Each is read
/// with the words after it, which may hold the next, so the work grows by this
/// factor at every level. Past it, the segment can't be read.
const MAX_SCRIPTS: usize = 4;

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

/// Whether the program `name` runs the command after its own options: a
/// wrapper.
fn is_wrapper(name: &str) -> bool {
    matches!(
        name,
        "env"
            | "nice"
            | "sudo"
            | "doas"
            | "timeout"
            | "flock"
            | "time"
            | "nohup"
            | "exec"
            | "command"
            | "builtin"
    )
}

/// Whether the program `name` is a shell.
fn is_shell(name: &str) -> bool {
    matches!(name, "bash" | "sh" | "zsh" | "dash" | "ksh" | "fish")
}

/// A place in a segment where a program may start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Start<'a> {
    /// Which word it is; its arguments are the words after.
    at: usize,
    /// The program: that word, or the value written onto it when it is a
    /// wrapper's option (`env -Sgit push`).
    head: &'a str,
}

/// Everything a segment may run behind its wrappers.
///
/// No table says which of a wrapper's options take a value. The first word
/// after an option is read both as that option's value and as the program,
/// so an unknown option can add a reading but never hide one. A word with a
/// blank is read both as a script and as a program's path (ADR 0275).
#[derive(Debug, Default)]
struct Walk<'a> {
    /// Where a program may start, each place once, in reading order.
    starts: Vec<Start<'a>>,
    /// The scripts the wrappers are given, each with the words after it: at
    /// most [`MAX_SCRIPTS`].
    scripts: Vec<String>,
    /// The first word that can't be read, if any, and with it every word after:
    /// one [`is_unreadable`] names, or the segment's first when there are too
    /// many scripts to read.
    unreadable: Option<usize>,
}

impl<'a> Walk<'a> {
    /// Walks one segment's `words` through every wrapper and dev shell
    /// (`nix develop -c`) they start. Returns what they may run.
    fn of(words: &[&'a str]) -> Self {
        let mut walk = Self::default();
        let mut seen = BTreeSet::new();
        let mut pending: VecDeque<Start<'a>> = start_at(words, 0).into_iter().collect();
        while let Some(start) = pending.pop_front() {
            let name = basename(start.head);
            let next = if is_wrapper(name) {
                walk.behind(words, name, start.at + 1)
            } else if let Some(command) = dev_shell_command(words, start) {
                start_at(words, command).into_iter().collect()
            } else {
                walk.starts.push(start);
                continue;
            };
            pending.extend(next.into_iter().filter(|start| seen.insert(*start)));
        }
        if walk.scripts.len() > MAX_SCRIPTS {
            walk.scripts.truncate(MAX_SCRIPTS);
            walk.unreadable = Some(0);
        }
        walk
    }

    /// The words of `words`, the segment walked, that can't be read, without
    /// their quotes, which `env` removes too: `co"dex"` names `codex`. An
    /// option comes twice, first as the value written onto it.
    fn unread(&self, words: &[&str]) -> impl Iterator<Item = String> {
        let from = self.unreadable.unwrap_or(words.len());
        let unread = words.get(from..).unwrap_or_default().iter();
        unread
            .flat_map(|&word| [given(word), word])
            .map(|text| text.replace(['\'', '"'], ""))
    }

    /// Reads the `words` from `first` on, which the wrapper `name` is given,
    /// up to the first that can only be the program. Keeps the scripts and the
    /// first unreadable word it meets, and returns where a program may start.
    ///
    /// A word with a blank may be a script or the path of a program, as in
    /// `env '/path with space/git' push`, so it is kept as both. So is a word
    /// with a `=` that may be a path rather than a variable, as in
    /// `nohup /a=b/git push`: the walk goes on past it.
    ///
    /// Behind an option `env` splits a word that starts with a dash too, as in
    /// `env -S '-u X git push'`, so that word is read whole as well. A word
    /// that can't be read is also read as a script, as far as the shell's rules
    /// agree with `env`'s: that finds `env -S '"git"' push`.
    fn behind(&mut self, words: &[&'a str], name: &str, first: usize) -> Vec<Start<'a>> {
        let mut starts = Vec::new();
        let mut operands = usize::from(matches!(name, "timeout" | "flock"));
        let mut before: Option<&str> = None;
        for (at, &word) in words.iter().enumerate().skip(first) {
            if word == "--" {
                before = None;
                continue;
            }
            let after_option = before.is_some();
            let option = word.starts_with('-');
            let variable = (!option && !after_option)
                .then(|| variable_name(word))
                .flatten();
            if variable.is_some_and(|variable| name == "env" || is_identifier(variable)) {
                continue;
            }
            let rest = words.get(at + 1..).unwrap_or_default();
            self.read_word(name, word, before, at, rest);
            let text = given(word);
            if !text.is_empty() {
                starts.push(Start { at, head: text });
            }
            if !option && !after_option && variable.is_none() {
                if operands == 0 {
                    break;
                }
                operands -= 1;
            }
            before = option.then_some(word);
        }
        starts
    }

    /// Keeps what `word`, the one numbered `at` the wrapper `name` is given
    /// behind the option `before` it, if any, may split into or run as a script
    /// with `rest`, the words after it, and notes when it can't be read.
    fn read_word(
        &mut self,
        name: &str,
        word: &str,
        before: Option<&str>,
        at: usize,
        rest: &[&str],
    ) {
        let option = word.starts_with('-');
        let text = given(word);
        let unread = name == "env" && is_unreadable(word, before);
        if unread {
            self.unreadable = Some(self.unreadable.map_or(at, |first| first.min(at)));
        }
        if is_script(name, text, option || before.is_some()) || (unread && !text.is_empty()) {
            self.script(name, text, rest);
        }
        if name == "env" && option && before.is_some() && (unread || has_blank(word)) {
            self.script(name, word, rest);
        }
    }

    /// Keeps the script `text` the wrapper `name` is given, with `rest`, the
    /// words after it, each quoted so that it stays one word. What `env`
    /// splits is read as more of its own arguments: options and assignments
    /// may lead it. One script past [`MAX_SCRIPTS`] is kept, to show there
    /// were more.
    fn script(&mut self, name: &str, text: &str, rest: &[&str]) {
        if self.scripts.len() > MAX_SCRIPTS {
            return;
        }
        let lead = if name == "env" { "env " } else { "" };
        let rest: String = rest.iter().map(|word| quoted(word)).collect();
        self.scripts.push(format!("{lead}{text}{rest}"));
    }
}

/// `word` in single quotes, with a blank before it.
fn quoted(word: &str) -> String {
    format!(" '{}'", word.replace('\'', r"'\''"))
}

/// Whether `text` holds a blank.
fn has_blank(text: &str) -> bool {
    text.contains(char::is_whitespace)
}

/// Whether `text`, a word the wrapper `name` is given, is read as a script: it
/// holds a blank, or `flock` is given it as an option's value (`is_value`) and
/// it holds more than a plain word does, as in `flock l -c 'true;git push'`.
fn is_script(name: &str, text: &str, is_value: bool) -> bool {
    has_blank(text) || (name == "flock" && is_value && !text.chars().all(is_plain))
}

/// Whether `character` stands for itself everywhere, to a shell and in a
/// string `env -S` splits.
fn is_plain(character: char) -> bool {
    character.is_alphanumeric() || "-_./=:,+@%".contains(character)
}

/// Whether `word`, which `env` is given behind the option `before` it, if any,
/// may be a string `env` splits by rules of its own. It is an option or stands
/// behind one, and holds a backslash; or that option may be `env`'s split
/// option, and the word holds anything but plain characters, spaces and tabs.
/// Quotes, `#`, `$` and what a shell reads as an operator all count, because
/// the shell's lexer and `env` differ on where they end.
fn is_unreadable(word: &str, before: Option<&str>) -> bool {
    let own = Some(word).filter(|word| word.starts_with('-'));
    let mut options = own.into_iter().chain(before).peekable();
    let plain = |character: char| is_plain(character) || matches!(character, ' ' | '\t');
    options.peek().is_some()
        && (word.contains('\\') || (options.any(may_split) && !word.chars().all(plain)))
}

/// Whether `option`, a word starting with `-`, may be the one that makes `env`
/// split a string: `--split-string`, abbreviated or whole, or an `S` anywhere
/// in a short one.
fn may_split(option: &str) -> bool {
    option.starts_with("--s") || (!option.starts_with("--") && option.contains('S'))
}

/// The start of a program at the word `at` of `words`, if there is one.
fn start_at<'a>(words: &[&'a str], at: usize) -> Option<Start<'a>> {
    words.get(at).map(|&head| Start { at, head })
}

/// Where the command starts that a dev shell started at `start` of `words`
/// runs (`nix develop … -c <command…>`, `nix shell … --command <command…>`),
/// or `None` when it is no dev shell or is given no command.
fn dev_shell_command(words: &[&str], start: Start<'_>) -> Option<usize> {
    let args = words.get(start.at + 1..)?;
    if basename(start.head) != "nix" || !matches!(args.first(), Some(&("develop" | "shell"))) {
        return None;
    }
    let option = args
        .iter()
        .position(|word| matches!(*word, "-c" | "--command"))?;
    Some(start.at + option + 2)
}

/// The name `word` gives a variable when it is a `NAME=value` a wrapper may set
/// rather than run, or `None`. `env` takes any name, a path included.
fn variable_name(word: &str) -> Option<&str> {
    word.split_once('=')
        .map(|(name, _)| name)
        .filter(|name| !name.is_empty())
}

/// Whether `name` is one a shell allows for a variable, so no path.
fn is_identifier(name: &str) -> bool {
    name.chars()
        .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

/// What `word` gives a wrapper to run: the value written onto it when it is an
/// option, empty when it holds none, or else the word.
fn given(word: &str) -> &str {
    if word.starts_with('-') {
        attached(word)
    } else {
        word
    }
}

/// The value written onto `option`, a word starting with `-`: what follows
/// `=` in a long one, or the first `S` (`env -S`) or `c` (`flock -c`) in a
/// cluster of short ones. Empty when it holds none.
fn attached(option: &str) -> &str {
    let value = if option.starts_with("--") {
        option.split_once('=')
    } else {
        option.split_once(['S', 'c'])
    };
    value.map_or("", |(_, value)| value)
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

/// The `-c` script the shell `name` is given in `args`, or `None` when it is
/// no shell or is given none.
///
/// The word after an option may be its value (`-O extglob`), so only a word
/// after none is the shell's script file and ends its options. Options may stand
/// between `-c` and the script.
fn shell_script<'a>(name: &str, args: &[&'a str]) -> Option<&'a str> {
    if !is_shell(name) {
        return None;
    }
    let is_option = |word: &str| word.starts_with(['-', '+']);
    let mut args = args.iter().copied();
    let mut after_option = false;
    while let Some(word) = args.next() {
        if word.starts_with('-') && !word.starts_with("--") && word.contains('c') {
            return args.find(|word| !is_option(word));
        }
        if !is_option(word) && !after_option {
            return None;
        }
        after_option = is_option(word);
    }
    None
}

/// The first thing found in what one segment's `words` may run: at each
/// place a program may start, then in each script a wrapper is given, then
/// in what `env` splits by rules of its own.
///
/// # Arguments
///
/// * `words` - One segment's words, past its assignments and keywords.
/// * `depth` - How deep the shell nesting already is.
/// * `nested` - Reads a script one level deeper.
/// * `program` - Reads a program's basename and its arguments.
/// * `unreadable` - Reads, without its quotes, a string `env -S` splits by
///   rules of its own, each word after it, or any word of a segment with too
///   many scripts.
///
/// # Returns
///
/// What `nested`, `program` or `unreadable` found first, or `None`.
pub(super) fn dispatch<T>(
    words: &[&str],
    depth: u8,
    nested: impl Fn(&str, u8) -> Option<T>,
    program: impl Fn(&str, &[&str]) -> Option<T>,
    unreadable: impl Fn(&str) -> Option<T>,
) -> Option<T> {
    let walk = Walk::of(words);
    let followed = depth < MAX_DEPTH;
    let started = walk.starts.iter().find_map(|start| {
        let name = basename(start.head);
        let args = words.get(start.at + 1..).unwrap_or_default();
        match shell_script(name, args).filter(|_| followed) {
            Some(script) => nested(script, depth + 1),
            None => program(name, args),
        }
    });
    let mut scripts = walk.scripts.iter().filter(|_| followed);
    started
        .or_else(|| scripts.find_map(|script| nested(script, depth + 1)))
        .or_else(|| walk.unread(words).find_map(|word| unreadable(&word)))
}

/// Whether a heredoc opened by `words` is read as commands: they run a
/// shell with no `-c` script, directly or behind a wrapper or dev shell.
///
/// Behind a script or a string that can't be read, any piece that names a
/// shell counts, so `env -S 'sh -c cat'` does too, needlessly (ADR 0275).
fn feeds_shell(words: &[&str]) -> bool {
    let walk = Walk::of(words);
    let started = walk.starts.iter().any(|start| {
        let args = words.get(start.at + 1..).unwrap_or_default();
        let name = basename(start.head);
        is_shell(name) && shell_script(name, args).is_none()
    });
    let names_shell = |text: &str| {
        text.split(ends_piece)
            .any(|piece| is_shell(basename(piece)))
    };
    let hidden = !walk.scripts.is_empty() || walk.unreadable.is_some();
    started
        || (hidden
            && (walk.scripts.iter().any(|script| names_shell(script))
                || words.iter().any(|word| names_shell(word))
                || walk.unread(words).any(|text| names_shell(&text))))
}

/// Whether `character` ends a piece of a string `env -S` splits: a blank, a
/// quote, or a part of its escape `\_`.
fn ends_piece(character: char) -> bool {
    character.is_whitespace() || matches!(character, '\\' | '_' | '\'' | '"')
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
    use super::{MAX_SCRIPTS, Walk, basename, dispatch, long_match};

    /// The programs that may start in `words`, in reading order.
    fn programs(words: &[&str]) -> Vec<String> {
        let walk = Walk::of(words);
        let names = walk.starts.iter().map(|start| basename(start.head));
        names.map(str::to_owned).collect()
    }

    #[test]
    fn the_word_after_an_option_is_read_as_its_value_and_as_the_program() {
        let cases: &[(&[&str], &[&str])] = &[
            (
                &[
                    "sudo", "-u", "me", "env", "A=1", "nice", "-n", "5", "cargo", "test",
                ],
                &["me", "5", "cargo"],
            ),
            (&["sudo", "git", "push"], &["git"]),
            (
                &["timeout", "-s", "KILL", "10", "/bin/git", "push"],
                &["KILL", "10", "git"],
            ),
            (&["env", "-Sgit", "push"], &["git", "push"]),
            (&["env", "-", "git", "push"], &["git", "push"]),
            (
                &["nix", "develop", ".#x", "-c", "sudo", "git", "push"],
                &["git"],
            ),
            (&["env", "/path with space/git", "push"], &["git"]),
            (
                &[
                    "sudo",
                    "-u",
                    "me",
                    "/path with space/env",
                    "-i",
                    "/my git/git",
                ],
                &["me", "git"],
            ),
            (
                &["flock", "/my lock", "/path with space/git", "push"],
                &["my lock", "git"],
            ),
            (&["nohup", "/a=b/git", "push"], &["git", "push"]),
            (&["time", "A=1", "git", "push"], &["git"]),
            (&["env", "/a=b/git", "push"], &["push"]),
            (&["env"], &[]),
        ];
        for (words, expected) in cases {
            assert_eq!(programs(words), *expected, "{words:?}");
        }
    }

    #[test]
    fn each_place_is_judged_once_however_many_wrappers_lead_to_it() {
        let words: Vec<&str> = ["sudo", "-a"].repeat(200);

        assert_eq!(programs(&words), Vec::<String>::new());
        assert_eq!(programs(&[words, vec!["git"]].concat()), ["git"]);
    }

    #[test]
    fn a_script_keeps_the_words_after_it_whole() {
        let cases: &[(&[&str], &[&str])] = &[
            (
                &["env", "-S", "git -C", "/tmp/my repo", "it's"],
                &[
                    r"env git -C '/tmp/my repo' 'it'\''s'",
                    r"env /tmp/my repo 'it'\''s'",
                ],
            ),
            (&["env", "-S", "-u X git"], &["env -u X git"]),
            (&["env", "-vS-u X git"], &["env -u X git"]),
            (&["env", "--split-string=-u X git"], &["env -u X git"]),
            (&["env", "-S", r#""git""#, "push"], &[r#"env "git" 'push'"#]),
            (&["env", r#"-S"git""#, "push"], &[r#"env "git" 'push'"#]),
            (&["flock", "l", "-c", "true;git"], &["true;git"]),
            (&["flock", "l", "-c", "git"], &[]),
        ];
        for (words, expected) in cases {
            assert_eq!(Walk::of(words).scripts, *expected, "{words:?}");
        }
    }

    #[test]
    fn past_the_most_scripts_no_word_can_be_read() {
        let words = ["env"].into_iter().chain(["-S", "A=1 -u"].repeat(5000));
        let words: Vec<&str> = words.collect();

        let walk = Walk::of(&words);

        assert_eq!(walk.scripts.len(), MAX_SCRIPTS);
        assert_eq!(walk.unreadable, Some(0));
    }

    #[test]
    fn only_what_env_may_split_by_its_own_rules_cannot_be_read() {
        let unreadable: &[&[&str]] = &[
            &["env", "-S", "git #"],
            &["env", "-S", r#""git""#],
            &["env", "-S", "'git'"],
            &["env", "-S", r"git\_push"],
            &["env", "-S", "git;true"],
            &["env", "-S", "git a=`b"],
            &["env", "-S", "${X}git"],
            &["env", "-S", "git\npush"],
            &["env", "-iS", "git #"],
            &["env", "-vSgit #"],
            &["env", "--split-string=git #"],
            &["env", "--split", "git #"],
            &["env", "-u", "X", "-S", "git #"],
            &["sudo", "env", "-S", "git #"],
        ];
        for words in unreadable {
            let last = Some(words.len() - 1);
            assert_eq!(Walk::of(words).unreadable, last, "{words:?}");
        }
        let readable: &[&[&str]] = &[
            &["env", "-S", "-u X git push"],
            &["env", "-S", "git", "a #"],
            &["env", "-i", "PATH=$PATH", "git"],
            &["env", "A=#", "git", "a #"],
            &["sudo", "-S", "git #"],
        ];
        for words in readable {
            assert_eq!(Walk::of(words).unreadable, None, "{words:?}");
        }
    }

    #[test]
    fn a_shells_script_is_read_one_level_deeper() {
        let script = |words: &[&str]| {
            dispatch(
                words,
                0,
                |script, depth| Some((script.to_owned(), depth)),
                |_, _| None,
                |_| None,
            )
        };

        assert_eq!(
            script(&["bash", "-lc", "git rebase"]),
            Some(("git rebase".to_owned(), 1))
        );
        assert_eq!(script(&["bash", "script.sh"]), None);
    }

    #[test]
    fn a_long_flag_matches_its_abbreviations() {
        assert_eq!(long_match(&["--output"], "outp"), Some("--output"));
        assert_eq!(long_match(&["--output"], "output-indicator-new"), None);
        assert_eq!(long_match(&["--output"], ""), None);
    }
}
