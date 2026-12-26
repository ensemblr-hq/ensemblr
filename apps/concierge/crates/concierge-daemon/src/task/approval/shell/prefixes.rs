//! Programs that run another program or a script: prefixes such as `sudo`
//! or `xargs`, runners of a script such as `su -c`, and shells.

use std::path::PathBuf;

use super::super::lex::{self, Token, Word};
use super::{is_assignment, program};

/// Programs known not to run their arguments: printers, searchers, and
/// programs whose arguments run elsewhere. A deleting word among their
/// arguments is data. `git` is read on its own.
pub(super) const EXEMPT: [&str; 33] = [
    "echo", "printf", "man", "info", "tldr", "which", "whereis", "whatis", "apropos", "type",
    "help", "grep", "egrep", "fgrep", "rg", "ag", "ack", "ls", "cat", "less", "more", "head",
    "tail", "wc", "file", "stat", "readlink", "realpath", "dirname", "basename", "git", "ssh",
    "scp",
];

/// A prefix: a program that runs the command after its options.
struct Prefix {
    names: &'static [&'static str],
    /// Options that take the word after them as their value.
    with_value: &'static [&'static str],
    /// Words between the options and the command, such as `timeout`'s
    /// duration.
    operands: usize,
    /// Options that make it run no command at all, such as `command -v`.
    no_command: &'static [&'static str],
    /// Whether a lone `-` is one of its options, as with `env -`.
    dash: bool,
    /// Subcommands that make it a prefix, as `dlx` does for `pnpm`; none
    /// when it is one by itself.
    subcommands: &'static [&'static str],
    /// For a package manager that runs a package's program by its bare
    /// name, as `yarn rimraf` does: its own subcommands. Any other word
    /// in their place is the program it runs.
    builtins: &'static [&'static str],
    /// Whether it runs a package's program, which may name a version, as
    /// in `npx rimraf@5`.
    packages: bool,
    /// Options that make it run a script instead, as `flock -c` does: the
    /// reader then reads it as a program that runs one.
    scripts: &'static [&'static str],
}

const fn prefix(
    names: &'static [&'static str],
    with_value: &'static [&'static str],
    operands: usize,
    no_command: &'static [&'static str],
) -> Prefix {
    Prefix {
        names,
        with_value,
        operands,
        no_command,
        dash: false,
        subcommands: &[],
        builtins: &[],
        packages: false,
        scripts: &[],
    }
}

const PREFIXES: [Prefix; 20] = [
    prefix(
        &["sudo", "doas"],
        &[
            "-u",
            "-g",
            "-C",
            "-D",
            "-h",
            "-p",
            "-r",
            "-t",
            "-T",
            "-U",
            "--user",
            "--group",
            "--chdir",
            "--host",
            "--prompt",
            "--role",
            "--type",
            "--other-user",
            "--close-from",
            "--command-timeout",
        ],
        0,
        &[
            "-l",
            "-v",
            "-K",
            "-e",
            "--list",
            "--validate",
            "--remove-timestamp",
            "--edit",
        ],
    ),
    prefix(&["pkexec"], &["--user"], 0, &[]),
    Prefix {
        dash: true,
        ..prefix(&["env"], &["-u", "-C", "--unset", "--chdir"], 0, &[])
    },
    prefix(
        &["xargs"],
        &[
            "-a",
            "-d",
            "-E",
            "-I",
            "-L",
            "-n",
            "-P",
            "-s",
            "--arg-file",
            "--delimiter",
            "--max-args",
            "--max-procs",
            "--max-chars",
            "--process-slot-var",
        ],
        0,
        &[],
    ),
    prefix(&["exec"], &["-a"], 0, &[]),
    prefix(&["command"], &[], 0, &["-v", "-V"]),
    prefix(&["builtin", "nohup", "setsid", "busybox"], &[], 0, &[]),
    prefix(&["nice"], &["-n", "--adjustment"], 0, &[]),
    prefix(&["time"], &["-f", "-o", "--format", "--output"], 0, &[]),
    prefix(
        &["timeout"],
        &["-s", "-k", "--signal", "--kill-after"],
        1,
        &[],
    ),
    prefix(
        &["ionice"],
        &["-c", "-n", "--class", "--classdata"],
        0,
        &["-p", "-P", "-u", "--pid", "--pgid", "--uid"],
    ),
    prefix(
        &["stdbuf"],
        &["-i", "-o", "-e", "--input", "--output", "--error"],
        0,
        &[],
    ),
    prefix(
        &["chrt"],
        &[
            "-T",
            "-P",
            "-D",
            "--sched-runtime",
            "--sched-period",
            "--sched-deadline",
        ],
        1,
        &["-p", "--pid"],
    ),
    prefix(&["taskset"], &[], 1, &["-p", "--pid"]),
    Prefix {
        scripts: &["-c", "--command"],
        ..prefix(
            &["flock"],
            &["-w", "-E", "--timeout", "--conflict-exit-code"],
            1,
            &[],
        )
    },
    Prefix {
        scripts: &["-c", "--call"],
        packages: true,
        ..prefix(&["npx"], &["-p", "--package"], 0, &[])
    },
    Prefix {
        packages: true,
        ..prefix(&["bunx"], &["-p", "--package"], 0, &[])
    },
    Prefix {
        subcommands: &["dlx", "exec"],
        builtins: PACKAGE_MANAGER_COMMANDS,
        packages: true,
        ..prefix(
            &["pnpm"],
            &["-p", "--package", "-C", "--dir", "-F", "--filter"],
            0,
            &[],
        )
    },
    Prefix {
        subcommands: &["dlx", "exec"],
        builtins: PACKAGE_MANAGER_COMMANDS,
        packages: true,
        ..prefix(&["yarn"], &["-p", "--package", "--cwd"], 0, &[])
    },
    Prefix {
        subcommands: &["exec", "x"],
        scripts: &["-c", "--call"],
        packages: true,
        ..prefix(
            &["npm"],
            &["-p", "--package", "-w", "--workspace", "-C", "--prefix"],
            0,
            &[],
        )
    },
];

/// The subcommands `yarn` and `pnpm` have of their own. `run` runs a
/// package's script, not its program, so it is one of them.
const PACKAGE_MANAGER_COMMANDS: &[&str] = &[
    "add",
    "install",
    "i",
    "remove",
    "rm",
    "uninstall",
    "update",
    "up",
    "upgrade",
    "upgrade-interactive",
    "run",
    "test",
    "t",
    "build",
    "start",
    "init",
    "create",
    "link",
    "unlink",
    "list",
    "ls",
    "info",
    "why",
    "explain",
    "outdated",
    "audit",
    "publish",
    "pack",
    "config",
    "set",
    "cache",
    "store",
    "import",
    "install-test",
    "workspace",
    "workspaces",
    "global",
    "dlx",
    "exec",
    "bin",
    "prune",
    "dedupe",
    "rebuild",
    "root",
    "patch",
    "patch-commit",
    "setup",
    "env",
    "node",
    "plugin",
    "login",
    "logout",
    "version",
    "versions",
    "help",
    "licenses",
    "owner",
    "tag",
    "team",
    "whoami",
    "constraints",
    "npm",
    "unplug",
    "search",
    "recursive",
    "deploy",
    "doctor",
    "fetch",
    "server",
    "self-update",
];

/// What follows a prefix's name.
enum After {
    /// Its options, from here.
    Options(usize),
    /// The program it runs, here, as with `yarn rimraf`.
    Program(usize),
    /// Nothing the reader reads as a prefix: it is a program of its own.
    Nothing,
}

/// What follows `prefix`'s name at `at`: for a package manager, its
/// options, then a subcommand that runs a program, or a program's bare
/// name.
fn after_name(words: &[Word], at: usize, prefix: &Prefix) -> After {
    if prefix.subcommands.is_empty() {
        return After::Options(at + 1);
    }
    let named = skip_options(words, at + 1, prefix.with_value, false);
    match words.get(named) {
        Some(word) if prefix.subcommands.contains(&word.text.as_str()) => After::Options(named + 1),
        Some(word)
            if !prefix.builtins.is_empty()
                && !word.dynamic
                && !prefix.builtins.contains(&word.text.as_str()) =>
        {
            After::Program(named)
        }
        _ => After::Nothing,
    }
}

/// Where a command starts after its prefixes.
pub(super) struct Prefixed {
    pub(super) at: usize,
    /// Whether it takes more arguments from its input, as after `xargs`.
    pub(super) from_input: bool,
}

/// Skips the prefixes `words` start with, expanding a brace list where a
/// command starts and the line `env -S` splits on the way.
///
/// `words` are the command's words; both rewrites happen in them. `here` is
/// where the command runs, made unknown by a prefix that changes directory.
/// Returns where the program starts, or `None` when no command runs, as with
/// `command -v`.
///
/// A runner's script option, such as `flock -c`, counts only among the
/// runner's own options and in the place of the command: further on it is
/// the command's, as in `npx git -c`.
///
/// A program the reader can't name is read for its bare deleting words, where
/// it is dispatched.
pub(super) fn skip(words: &mut Vec<Word>, here: &mut Option<PathBuf>) -> Option<Prefixed> {
    let mut at = 0;
    let mut from_input = false;
    let mut package = false;
    loop {
        expand_brace_list(words, at);
        let word = words.get(at)?;
        let name = program(&word.text);
        let (env, xargs) = (name == "env", name == "xargs");
        let prefix = PREFIXES.iter().find(|prefix| prefix.names.contains(&name));
        let Some(prefix) = prefix.filter(|_| !word.dynamic) else {
            if package {
                drop_version(words, at);
            }
            return Some(Prefixed { at, from_input });
        };
        let after = after_name(words, at, prefix);
        if let After::Options(end) | After::Program(end) = after
            && words
                .get(at + 1..end)
                .is_some_and(|options| changes_directory(options, prefix.with_value))
        {
            *here = None;
        }
        let first = match after {
            After::Options(first) => first,
            After::Program(program) => {
                package = true;
                at = program;
                continue;
            }
            After::Nothing => return Some(Prefixed { at, from_input }),
        };
        if env && split_string(words, first, prefix.with_value) {
            continue;
        }
        package |= prefix.packages;
        let next = skip_options(words, first, prefix.with_value, prefix.dash);
        let options = words.get(first..next).unwrap_or_default();
        if options
            .iter()
            .any(|option| prefix.no_command.contains(&option.text.as_str()))
        {
            return None;
        }
        if changes_directory(options, prefix.with_value) {
            *here = None;
        }
        let command = next + prefix.operands;
        if options
            .iter()
            .chain(words.get(command))
            .any(|word| names_script(word, prefix.scripts))
        {
            return Some(Prefixed { at, from_input });
        }
        from_input |= xargs;
        at = command;
    }
}

/// Takes the version off a package's program at `at`: `rimraf@5` runs
/// `rimraf`, and `@scope/tool@2` runs `tool`.
fn drop_version(words: &mut [Word], at: usize) {
    if let Some(word) = words.get_mut(at)
        && let Some((name, _)) = word.text.rsplit_once('@')
        && !name.is_empty()
        && !name.ends_with('/')
    {
        word.text = name.to_owned();
    }
}

/// Whether `word` is one of `scripts`, the options that make a runner run a
/// script, with or without its value written onto a long one.
fn names_script(word: &Word, scripts: &[&str]) -> bool {
    let text = word.text.as_str();
    let name = match text.split_once('=') {
        Some((name, _)) if name.starts_with("--") => name,
        _ => text,
    };
    scripts.contains(&name)
}

/// Replaces the `-S` (`--split-string`) option among `env`'s, and its value,
/// with the words the value splits into. The words after it, which `env`
/// appends to them, stay whole.
///
/// `words` are the command's words, `from` is where `env`'s options start and
/// `with_value` are those that take the next word. Returns whether there was
/// such an option.
fn split_string(words: &mut Vec<Word>, from: usize, with_value: &[&str]) -> bool {
    let mut at = from;
    while let Some(word) = words.get(at) {
        let text = word.text.as_str();
        if text == "--" || !(text.starts_with('-') || is_assignment(text)) {
            return false;
        }
        if let Some((value, taken)) = split_value(words, at, with_value) {
            let pieces = split_words(&value);
            words.splice(at..at + taken, pieces);
            return true;
        }
        at += if takes_next(text, with_value) { 2 } else { 1 };
    }
    false
}

/// The value of the split-string option at `at` among `env`'s, whose options
/// in `with_value` take one, and how many words the two cover. `None` when
/// that word is no such option or its value is missing.
fn split_value(words: &[Word], at: usize, with_value: &[&str]) -> Option<(Word, usize)> {
    let word = words.get(at)?;
    let text = word.text.as_str();
    let next = || words.get(at + 1).map(|value| (value.clone(), 2));
    let attached = |value: &str| {
        let value = Word {
            text: value.to_owned(),
            ..word.clone()
        };
        Some((value, 1))
    };
    if text == "--split-string" {
        return next();
    }
    if let Some(value) = text.strip_prefix("--split-string=") {
        return attached(value);
    }
    let cluster = text.strip_prefix('-').filter(|_| !text.starts_with("--"))?;
    let split = cluster.find(|letter| letter == 'S' || is_valued(letter, with_value))?;
    match cluster.get(split..)?.strip_prefix('S')? {
        "" => next(),
        value => attached(value),
    }
}

/// The words `env` splits `value` into, read as the shell reads words. A
/// piece that still holds an expansion of a dynamic value is dynamic. A value
/// that can't be read gives none: `env` refuses an unfinished quote.
fn split_words(value: &Word) -> Vec<Word> {
    // shortcut: env escapes other than \_, such as \c and \t, are read as the shell reads them; split as env does if agents write them.
    lex::lex(&env_spaces(&value.text))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|token| match token {
            Token::Word(piece) => Some(Word {
                dynamic: piece.dynamic || (value.dynamic && piece.text.contains(['$', '`'])),
                ..piece
            }),
            _ => None,
        })
        .collect()
}

/// `value`, an `env -S` line, with each `\_` that `env` reads as a space
/// written as one: outside quotes it then separates arguments, and inside
/// double quotes it stays in one. Single quotes keep it as written.
fn env_spaces(value: &str) -> String {
    let mut spaced = String::with_capacity(value.len());
    let mut quote = None;
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character == '\\' {
            match characters.next() {
                Some('_') if quote != Some('\'') => spaced.push(' '),
                next => {
                    spaced.push(character);
                    spaced.extend(next);
                }
            }
            continue;
        }
        if quote == Some(character) {
            quote = None;
        } else if quote.is_none() && matches!(character, '\'' | '"') {
            quote = Some(character);
        }
        spaced.push(character);
    }
    spaced
}

/// Whether `letter` is a short option among `with_value`.
fn is_valued(letter: char, with_value: &[&str]) -> bool {
    with_value
        .iter()
        .any(|flag| flag.len() == 2 && flag.ends_with(letter))
}

/// Whether `option`, a word starting with `-`, takes the word after it as its
/// value: it is one of `with_value`, or a cluster of short options whose first
/// valued letter is its last. A value written onto the letter is part of the
/// word.
fn takes_next(option: &str, with_value: &[&str]) -> bool {
    if option.starts_with("--") {
        return with_value.contains(&option);
    }
    let mut letters = option.chars().skip(1);
    letters.any(|letter| is_valued(letter, with_value)) && letters.next().is_none()
}

/// Where the command after a prefix's options and assignments starts: in
/// `words` from `from`. `with_value` are the options that take the next word,
/// and `dash` says whether a lone `-` is an option too.
///
/// The prefix, not the shell, reads `NAME=value`, quoted or not.
pub(super) fn skip_options(words: &[Word], from: usize, with_value: &[&str], dash: bool) -> usize {
    let mut at = from;
    while let Some(word) = words.get(at) {
        let text = word.text.as_str();
        if text == "--" {
            return at + 1;
        }
        if is_assignment(text) {
            at += 1;
            continue;
        }
        if !text.starts_with('-') || (text == "-" && !dash) {
            break;
        }
        at += if takes_next(text, with_value) { 2 } else { 1 };
    }
    at
}

/// Whether one of `options`, a prefix's, moves where the command after it
/// runs: `-C` or `-D`, alone or in a cluster, or `--chdir`, `--dir`, `--cwd`
/// or `--prefix`. A cluster is read up to its first letter in `with_value`,
/// whose value is the rest of the word, and a value in the next word is
/// skipped. An option that only looks like one makes the delete ask.
fn changes_directory(options: &[Word], with_value: &[&str]) -> bool {
    let mut at = 0;
    while let Some(word) = options.get(at) {
        let text = word.text.as_str();
        let moves = if let Some(long) = text.strip_prefix("--") {
            matches!(
                long.split('=').next(),
                Some("chdir" | "dir" | "cwd" | "prefix")
            )
        } else {
            text.strip_prefix('-')
                .and_then(|cluster| {
                    cluster.chars().find(|&letter| {
                        matches!(letter, 'C' | 'D') || is_valued(letter, with_value)
                    })
                })
                .is_some_and(|letter| matches!(letter, 'C' | 'D'))
        };
        if moves {
            return true;
        }
        at += if text.starts_with('-') && takes_next(text, with_value) {
            2
        } else {
            1
        };
    }
    false
}

/// Expands the word at `at` when it is a brace list, such as
/// `{rm,-rf,x}`, which the shell expands into `rm -rf x`. The words it
/// expands into keep `braces`, so none of them is a known path.
fn expand_brace_list(words: &mut Vec<Word>, at: usize) {
    let Some(word) = words.get(at) else {
        return;
    };
    let inside = word
        .text
        .strip_prefix('{')
        .and_then(|text| text.strip_suffix('}'))
        .filter(|inside| word.braces && !word.dynamic && inside.contains(','));
    let Some(inside) = inside else {
        return;
    };
    let pieces: Vec<Word> = inside
        .split(',')
        .map(|piece| Word {
            text: piece.to_owned(),
            raw: piece.to_owned(),
            span: word.span.clone(),
            braces: true,
            ..Word::default()
        })
        .collect();
    words.splice(at..=at, pieces);
}
