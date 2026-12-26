//! Programs that run another program or a script: prefixes such as `sudo`
//! or `xargs`, runners of a script such as `su -c`, and shells.

use std::path::PathBuf;

use super::super::lex::Word;
use super::scripts::{Script, option_values};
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
    /// Options that take the word after them as their value. One missing here
    /// is read both ways.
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
    /// Options whose value is a script it runs, as with `flock -c`. The
    /// command it wraps is read too: such an option may be the command's own.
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
        ..prefix(&["npx"], &["-p", "--package", "-c", "--call"], 0, &[])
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
            &[
                "-p",
                "--package",
                "-w",
                "--workspace",
                "-C",
                "--prefix",
                "-c",
                "--call",
            ],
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

/// A command read past its prefixes.
#[derive(Default)]
pub(super) struct Prefixed {
    /// Where its program starts, or `None` when no command runs, as with
    /// `command -v`.
    pub(super) at: Option<usize>,
    /// Whether it takes more arguments from its input, as after `xargs`.
    pub(super) from_input: bool,
    /// Whether what runs isn't known: `env -S` is among them, which splits its
    /// string by rules of its own, or there are more scripts or other ways
    /// to read the command than there was room for.
    pub(super) unread: bool,
    /// The scripts its prefixes run.
    pub(super) scripts: Vec<Script>,
    /// The same command without an option the reader doesn't know and the
    /// word after it, for each such option: that word may be its value.
    pub(super) others: Vec<Vec<Word>>,
}

impl Prefixed {
    /// Keeps `words` without the option at `doubtful` and the word after it as
    /// another way to read the command, if there is such an option. Returns
    /// `false`, having given up, when `room` others are kept already.
    fn keep_other(&mut self, words: &[Word], doubtful: Option<usize>, room: usize) -> bool {
        let Some(at) = doubtful else {
            return true;
        };
        if self.others.len() >= room {
            self.give_up();
            return false;
        }
        let before = words.get(..at).unwrap_or_default();
        let after = words.get(at + 2..).unwrap_or_default();
        self.others.push([before, after].concat());
        true
    }

    /// Marks the command unread and drops the other ways to read it, which
    /// can no longer change that.
    fn give_up(&mut self) {
        self.unread = true;
        self.others.clear();
    }
}

/// Skips the prefixes `words` start with, expanding a brace list where a
/// command starts on the way.
///
/// `words` are the command's words; the expansion happens in them. `here` is
/// where the command runs, made unknown by a prefix that changes directory.
/// `room` is how many other ways to read it are kept, and how many scripts:
/// each way is a copy of the words, so the walk stops before it makes one more.
/// Returns the command as
/// read, with the other ways to read it.
///
/// A program the reader can't name is read for its bare deleting words, where
/// it is dispatched.
pub(super) fn skip(words: &mut Vec<Word>, here: &mut Option<PathBuf>, room: usize) -> Prefixed {
    let mut read = Prefixed::default();
    let mut at = 0;
    let mut package = false;
    loop {
        expand_brace_list(words, at);
        let Some(word) = words.get(at) else {
            return read;
        };
        let name = program(&word.text);
        let (env, xargs) = (name == "env", name == "xargs");
        let prefix = PREFIXES.iter().find(|prefix| prefix.names.contains(&name));
        let Some(prefix) = prefix.filter(|_| !word.dynamic) else {
            if package {
                drop_version(words, at);
            }
            read.at = Some(at);
            return read;
        };
        let doubtful = other_subcommand(words, at, prefix);
        if !read.keep_other(words, doubtful, room) {
            return read;
        }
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
            After::Nothing => {
                read.at = Some(at);
                return read;
            }
        };
        package |= prefix.packages;
        let next = skip_options(words, first, prefix.with_value, prefix.dash);
        let options = words.get(first..next).unwrap_or_default();
        if options
            .iter()
            .any(|option| prefix.no_command.contains(&option.text.as_str()))
        {
            return read;
        }
        if changes_directory(options, prefix.with_value) {
            *here = None;
        }
        read.unread |= env && splits_string(options, prefix.with_value);
        if !prefix.scripts.is_empty() {
            let args = words.get(at + 1..).unwrap_or_default();
            read.scripts.extend(option_values(args, prefix.scripts));
            if read.scripts.len() > room {
                read.give_up();
                return read;
            }
        }
        let doubtful = unknown_option(words, first, next, prefix.with_value);
        if !read.keep_other(words, doubtful, room) {
            return read;
        }
        read.from_input |= xargs;
        at = next + prefix.operands;
    }
}

/// Where in `words` an unknown option of `prefix`, named at `at`, is, when the
/// word after it is where its subcommand would be: `pnpm --loglevel warn
/// exec`. A word that is such a subcommand is read as one only.
fn other_subcommand(words: &[Word], at: usize, prefix: &Prefix) -> Option<usize> {
    if prefix.subcommands.is_empty() {
        return None;
    }
    let named = skip_options(words, at + 1, prefix.with_value, false);
    let subcommand = words.get(named)?.text.as_str();
    if prefix.subcommands.contains(&subcommand) {
        return None;
    }
    unknown_option(words, at + 1, named, prefix.with_value)
}

/// Where in `words` the option before `stop` is, when the word at `stop` may
/// be its value. `from` is where the prefix's options start, and `with_value`
/// are those known to take one. `None` when no option comes right before
/// `stop`, or it is known to take a value or holds one.
fn unknown_option(words: &[Word], from: usize, stop: usize, with_value: &[&str]) -> Option<usize> {
    words.get(stop)?;
    let (at, option) = own_options(words.get(from..stop)?, with_value).last()?;
    let known = if option.starts_with("--") {
        option == "--" || option.contains('=') || with_value.contains(&option)
    } else {
        option == "-" || option.chars().any(|letter| is_valued(letter, with_value))
    };
    (!known && from + at + 1 == stop).then_some(from + at)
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

/// The options among `options`, a prefix's, each with where it is. A word that
/// is the value of one in `with_value` is left out, even when it looks like
/// an option.
fn own_options<'a>(
    options: &'a [Word],
    with_value: &'a [&str],
) -> impl Iterator<Item = (usize, &'a str)> {
    let mut value_at = None;
    options.iter().enumerate().filter_map(move |(at, word)| {
        let text = word.text.as_str();
        if value_at == Some(at) || !text.starts_with('-') {
            return None;
        }
        value_at = takes_next(text, with_value).then_some(at + 1);
        Some((at, text))
    })
}

/// Whether `options`, `env`'s own, hold the one that splits a string into a
/// command: `--split-string`, abbreviated or whole, or an `S` in a cluster
/// before any letter in `with_value`.
fn splits_string(options: &[Word], with_value: &[&str]) -> bool {
    own_options(options, with_value).any(|(_, option)| {
        option.starts_with("--s")
            || (!option.starts_with("--")
                && option
                    .chars()
                    .find(|&letter| letter == 'S' || is_valued(letter, with_value))
                    == Some('S'))
    })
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
    own_options(options, with_value).any(|(_, option)| {
        if let Some(long) = option.strip_prefix("--") {
            return matches!(
                long.split('=').next(),
                Some("chdir" | "dir" | "cwd" | "prefix")
            );
        }
        let letter = option
            .chars()
            .find(|&letter| matches!(letter, 'C' | 'D') || is_valued(letter, with_value));
        matches!(letter, Some('C' | 'D'))
    })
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

#[cfg(test)]
mod tests {
    use super::super::super::lex::{Token, Word, lex};
    use super::skip;

    /// The words of the simple command `command`.
    fn words(command: &str) -> Vec<Word> {
        let tokens = lex(command).unwrap_or_default().into_iter();
        tokens
            .filter_map(|token| match token {
                Token::Word(word) => Some(word),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn no_more_readings_are_collected_than_there_is_room_for() {
        for (prefixes, room, kept) in [(3, 3, 3), (4, 3, 0), (5000, 63, 0), (1, 0, 0)] {
            let mut words = words(&format!("{}ls", "sudo -E ".repeat(prefixes)));

            let read = skip(&mut words, &mut None, room);

            assert_eq!(read.others.len(), kept, "{prefixes} in {room}");
            assert_eq!(read.unread, prefixes > room, "{prefixes} in {room}");
        }
    }
}
