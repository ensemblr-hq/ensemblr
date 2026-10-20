//! Reading a shell command for the deletes it runs.
//!
//! A deleting program counts only where the shell runs it: the first word
//! of a simple command, after `VAR=value` assignments, keywords such as
//! `then` or `do`, and prefixes such as `sudo`, `env` or `xargs`. The
//! scripts a command runs count too: command substitutions, and the
//! string given to `sh -c` or `eval`. A word such as `rm` anywhere else, in
//! a string, a path or an argument, doesn't count, and neither does a
//! script sent elsewhere, as with `ssh host 'rm ...'`.

use std::path::{Path, PathBuf};

use super::lex::{self, Op, Token, Word};
use super::paths::{self, Target};

mod programs;

/// Programs that delete what they're given for good.
const DELETERS: [&str; 6] = ["rm", "rmdir", "unlink", "shred", "srm", "wipe"];

/// The deleter named for a script the lexer couldn't read: it counts as a
/// delete of something unknown, so it asks.
const UNREADABLE: &str = "sh";

/// How deep scripts inside scripts are read.
const MAX_DEPTH: usize = 8;

/// How many characters of a command a prompt quotes.
const TRIGGER_CHARS: usize = 200;

/// Keywords that can come before a command.
const KEYWORDS: [&str; 13] = [
    "if", "then", "else", "elif", "do", "while", "until", "!", "{", "}", "fi", "done", "esac",
];

/// Keywords that start something other than a command.
const NOT_COMMANDS: [&str; 4] = ["for", "case", "select", "function"];

/// One delete a command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Delete {
    /// What deletes: `rm`, `find -delete`, `git clean` or `rsync --delete`.
    pub(super) deleter: String,
    /// The simple command that deletes, as written, cut to a length a
    /// prompt can quote.
    pub(super) trigger: String,
    /// What it touches; `None` for a path that isn't known until it runs.
    pub(super) targets: Vec<Option<Target>>,
}

/// The deletes `script` runs, with relative paths read from
/// `working_directory` and `~` from `home`.
pub(super) fn deletes(
    script: &str,
    working_directory: Option<&Path>,
    home: Option<&Path>,
) -> Vec<Delete> {
    let mut reader = Reader {
        cwd: working_directory.map(Path::to_path_buf),
        home: home.map(Path::to_path_buf),
        ..Reader::default()
    };
    reader.read(script);
    reader.found
}

#[derive(Default)]
struct Reader {
    /// Where the next command runs, if known.
    cwd: Option<PathBuf>,
    home: Option<PathBuf>,
    /// Where each subshell this script is in started.
    saved: Vec<Option<PathBuf>>,
    /// Set after `cd dir &&` into a directory that doesn't exist yet: what
    /// follows the `&&` chain runs either there or where it was.
    unsure: bool,
    depth: usize,
    found: Vec<Delete>,
}

impl Reader {
    fn read(&mut self, script: &str) {
        let mut words = Vec::new();
        let mut end = 0;
        let mut redirected = false;
        let Some(tokens) = lex::lex(script) else {
            self.found.push(Delete {
                deleter: UNREADABLE.to_owned(),
                trigger: cut(script.trim()),
                targets: vec![None],
            });
            return;
        };
        for token in tokens {
            match token {
                Token::Word(word) => {
                    for inner in &word.scripts {
                        self.nested(inner);
                    }
                    end = word.span.end;
                    if !std::mem::take(&mut redirected) {
                        words.push(word);
                    }
                }
                Token::Redirect => redirected = true,
                Token::Op(op) => {
                    self.command(script, &words, end, op);
                    words.clear();
                    match op {
                        Op::Open => self.saved.push(self.cwd.clone()),
                        Op::Close => {
                            if let Some(cwd) = self.saved.pop() {
                                self.cwd = cwd;
                            }
                        }
                        Op::And | Op::Next => {}
                    }
                }
            }
        }
        self.command(script, &words, end, Op::Next);
    }

    /// Reads `script` as a subshell: where it changes directory stays in it.
    fn nested(&mut self, script: &str) {
        if self.depth >= MAX_DEPTH {
            return;
        }
        let mut inner = Self {
            cwd: self.cwd.clone(),
            home: self.home.clone(),
            depth: self.depth + 1,
            ..Self::default()
        };
        inner.read(script);
        self.found.append(&mut inner.found);
    }

    /// One simple command, `words`, ended at `end` in `src` by `op`.
    fn command(&mut self, src: &str, words: &[Word], end: usize, op: Op) {
        self.run(src, words, end, op);
        if op != Op::And && std::mem::take(&mut self.unsure) {
            self.cwd = None;
        }
    }

    fn run(&mut self, src: &str, words: &[Word], end: usize, op: Op) {
        let mut start = 0;
        while let Some(word) = words.get(start) {
            if NOT_COMMANDS.contains(&word.raw.as_str()) {
                return;
            }
            if !KEYWORDS.contains(&word.raw.as_str()) && !is_assignment(&word.raw) {
                break;
            }
            start += 1;
        }
        let Some(first) = words.get(start) else {
            return;
        };
        let written = src.get(first.span.start..end.max(first.span.end));
        let trigger = cut(written.unwrap_or(src).trim());
        let words = brace_list(words.get(start..).unwrap_or_default());
        let mut here = self.cwd.clone();
        let Some((at, stdin)) = skip_prefixes(&words, &mut here) else {
            return;
        };
        let Some((name, args)) = words.get(at..).and_then(<[Word]>::split_first) else {
            return;
        };
        let here = here.as_deref();
        let found = match program(&name.text) {
            "cd" | "pushd" => {
                self.cd(args, op);
                return;
            }
            "popd" => {
                self.cwd = None;
                return;
            }
            "sh" | "bash" | "zsh" | "dash" | "ksh" => {
                if let Some(script) = shell_script(args) {
                    self.nested(&script.text);
                }
                return;
            }
            "eval" => {
                let script: Vec<&str> = args.iter().map(|word| word.text.as_str()).collect();
                self.eval(&script.join(" "));
                return;
            }
            "find" => self.find(args, here),
            "git" => self.git(args, here),
            "rsync" => self.rsync(args, here),
            name if DELETERS.contains(&name) => vec![(name.to_owned(), self.removes(args, here))],
            _ => return,
        };
        for (deleter, mut targets) in found {
            if stdin {
                targets.push(None);
            }
            self.found.push(Delete {
                deleter,
                trigger: trigger.clone(),
                targets,
            });
        }
    }

    /// `eval` runs its script in this shell, so a `cd` in it lasts.
    fn eval(&mut self, script: &str) {
        if self.depth >= MAX_DEPTH {
            return;
        }
        self.depth += 1;
        self.read(script);
        self.depth -= 1;
    }

    fn cd(&mut self, args: &[Word], op: Op) {
        let target = args
            .iter()
            .find(|word| !matches!(word.text.as_str(), "-L" | "-P" | "-e" | "-@" | "--"));
        let next = target
            .filter(|word| word.text != "-" && !word.text.starts_with('+'))
            .and_then(|word| self.path(word, self.cwd.as_deref()))
            .map(|path| paths::lexical(&path));
        let exists = next.as_deref().is_some_and(Path::is_dir);
        if !exists && op == Op::And {
            self.unsure = true;
        }
        self.cwd = if exists || op == Op::And { next } else { None };
    }
}

/// Skips the prefixes that run the command after them, such as `sudo` or
/// `xargs`. Gives where the command starts and whether it takes arguments
/// from its input; `None` when it can't be told. A prefix that changes
/// directory makes `here` unknown.
fn skip_prefixes(words: &[Word], here: &mut Option<PathBuf>) -> Option<(usize, bool)> {
    let mut at = 0;
    let mut stdin = false;
    loop {
        let word = words.get(at)?;
        if word.dynamic {
            return None;
        }
        let next = match program(&word.text) {
            "sudo" | "doas" => skip_options(
                words,
                at + 1,
                &[
                    "-u", "-g", "-C", "-D", "-h", "-p", "-r", "-t", "-T", "-U", "--user",
                    "--group", "--chdir",
                ],
            ),
            "env" => skip_options(
                words,
                at + 1,
                &["-u", "-C", "-S", "--unset", "--chdir", "--split-string"],
            ),
            "xargs" => {
                stdin = true;
                skip_options(
                    words,
                    at + 1,
                    &["-a", "-d", "-E", "-I", "-L", "-n", "-P", "-s"],
                )
            }
            "exec" => skip_options(words, at + 1, &["-a"]),
            "command" | "builtin" | "nohup" => skip_options(words, at + 1, &[]),
            "nice" => skip_options(words, at + 1, &["-n", "--adjustment"]),
            "time" => skip_options(words, at + 1, &["-f", "-o", "--format", "--output"]),
            "timeout" => skip_options(words, at + 1, &["-s", "-k", "--signal", "--kill-after"]) + 1,
            _ => return Some((at, stdin)),
        };
        let options = words.get(at + 1..next).unwrap_or_default();
        if options.iter().any(changes_directory) {
            *here = None;
        }
        at = next;
    }
}

/// Where the command after a prefix's options and assignments starts.
fn skip_options(words: &[Word], from: usize, with_argument: &[&str]) -> usize {
    let mut at = from;
    while let Some(word) = words.get(at) {
        let text = word.text.as_str();
        if text == "--" {
            return at + 1;
        }
        if is_assignment(&word.raw) {
            at += 1;
            continue;
        }
        if !text.starts_with('-') || text == "-" {
            break;
        }
        at += if with_argument.contains(&text) { 2 } else { 1 };
    }
    at
}

fn changes_directory(option: &Word) -> bool {
    let text = option.text.as_str();
    text.starts_with("-C") || text.starts_with("-D") || text.starts_with("--chdir")
}

/// The script `sh -c script` runs, if `args` give one.
fn shell_script(args: &[Word]) -> Option<&Word> {
    let mut command = false;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if matches!(text, "-o" | "+o" | "-O" | "+O" | "--rcfile" | "--init-file") {
            words.next();
            continue;
        }
        if let Some(flags) = text
            .strip_prefix('-')
            .filter(|flags| !flags.starts_with('-'))
        {
            command |= flags.contains('c');
            continue;
        }
        if text.starts_with('-') || text.starts_with('+') {
            continue;
        }
        return command.then_some(word);
    }
    None
}

/// The words of a command whose first word is a brace list, such as
/// `{rm,-rf,x}`, which the shell expands into `rm -rf x`. The words it
/// expands into keep `braces`, so none of them is a known path.
fn brace_list(words: &[Word]) -> Vec<Word> {
    let Some((first, rest)) = words.split_first() else {
        return Vec::new();
    };
    let inside = first
        .text
        .strip_prefix('{')
        .and_then(|text| text.strip_suffix('}'))
        .filter(|inside| first.braces && !first.dynamic && inside.contains(','));
    let Some(inside) = inside else {
        return words.to_vec();
    };
    inside
        .split(',')
        .map(|piece| Word {
            text: piece.to_owned(),
            raw: piece.to_owned(),
            span: first.span.clone(),
            braces: true,
            ..Word::default()
        })
        .chain(rest.iter().cloned())
        .collect()
}

/// Whether a word, as written, is a `NAME=value` assignment.
fn is_assignment(raw: &str) -> bool {
    raw.split_once('=').is_some_and(|(name, _)| {
        let name = name.strip_suffix('+').unwrap_or(name);
        name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
    })
}

/// The program a word names, without its directory.
fn program(text: &str) -> &str {
    text.rsplit('/').next().unwrap_or(text)
}

/// `text` cut to what a prompt quotes.
fn cut(text: &str) -> String {
    let mut characters = text.chars();
    let mut quoted: String = characters.by_ref().take(TRIGGER_CHARS).collect();
    if characters.next().is_some() {
        quoted.push('…');
    }
    quoted
}
