//! Programs that run another program or a script: prefixes such as `sudo`
//! or `xargs`, runners of a script such as `su -c`, and shells.

use std::path::PathBuf;

use super::super::lex::Word;
use super::{is_assignment, joined, program};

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
    }
}

const PREFIXES: [Prefix; 15] = [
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
        ..prefix(
            &["env"],
            &["-u", "-C", "-S", "--unset", "--chdir", "--split-string"],
            0,
            &[],
        )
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
    prefix(
        &["flock"],
        &["-w", "-E", "--timeout", "--conflict-exit-code"],
        1,
        &[],
    ),
];

/// Where a command starts after its prefixes.
pub(super) struct Prefixed {
    pub(super) at: usize,
    /// Whether it takes more arguments from its input, as after `xargs`.
    pub(super) from_input: bool,
}

/// Skips the prefixes `words` start with, expanding a brace list where a
/// command starts on the way. `None` when no command runs, or the reader
/// can't tell which: then nothing it reads deletes. A prefix that changes
/// directory makes `here` unknown.
pub(super) fn skip(words: &mut Vec<Word>, here: &mut Option<PathBuf>) -> Option<Prefixed> {
    let mut at = 0;
    let mut from_input = false;
    loop {
        expand_brace_list(words, at);
        let word = words.get(at)?;
        if word.dynamic {
            return None;
        }
        let name = program(&word.text);
        let Some(prefix) = PREFIXES.iter().find(|prefix| prefix.names.contains(&name)) else {
            return Some(Prefixed { at, from_input });
        };
        let rest = words.get(at + 1..).unwrap_or_default();
        if name == "flock"
            && rest
                .iter()
                .any(|word| matches!(word.text.as_str(), "-c" | "--command"))
        {
            // `flock FILE -c SCRIPT` runs a script, read where it is run.
            return Some(Prefixed { at, from_input });
        }
        let next = skip_options(words, at + 1, prefix.with_value, prefix.dash);
        let options = words.get(at + 1..next).unwrap_or_default();
        if options
            .iter()
            .any(|option| prefix.no_command.contains(&option.text.as_str()))
        {
            return None;
        }
        if options.iter().any(changes_directory) {
            *here = None;
        }
        from_input |= name == "xargs";
        at = next + prefix.operands;
    }
}

/// Where the command after a prefix's options and assignments starts.
pub(super) fn skip_options(words: &[Word], from: usize, with_value: &[&str], dash: bool) -> usize {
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
        if !text.starts_with('-') || (text == "-" && !dash) {
            break;
        }
        at += if with_value.contains(&text) { 2 } else { 1 };
    }
    at
}

fn changes_directory(option: &Word) -> bool {
    let text = option.text.as_str();
    text.starts_with("-C") || text.starts_with("-D") || text.starts_with("--chdir")
}

/// The script a program that runs one is given: `su -c`, `runuser -c`,
/// `script -c`, `flock -c`, `nix-shell --run`, the command after
/// `nix ... -c`, or what `watch` runs.
pub(super) fn script_of(name: &str, args: &[Word]) -> Option<String> {
    match name {
        "su" | "runuser" | "script" | "flock" => option_value(args, &["-c", "--command"]),
        "nix-shell" => option_value(args, &["--run", "--command"]),
        "nix" => {
            let at = args
                .iter()
                .position(|word| matches!(word.text.as_str(), "-c" | "--command"))?;
            let command = args.get(at + 1..).filter(|command| !command.is_empty())?;
            Some(joined(command, |word| &word.raw))
        }
        "watch" => {
            let at = skip_options(args, 0, &["-n", "--interval"], false);
            let command = args.get(at..).filter(|command| !command.is_empty())?;
            Some(joined(command, |word| &word.text))
        }
        _ => None,
    }
}

/// The value of the first of `names` among `args`: the word after it, or
/// what follows `=` in a long option.
fn option_value(args: &[Word], names: &[&str]) -> Option<String> {
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if names.contains(&text) {
            return words.next().map(|value| value.text.clone());
        }
        let long = names.iter().filter(|name| name.starts_with("--"));
        for name in long {
            if let Some(value) = text
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('='))
            {
                return Some(value.to_owned());
            }
        }
    }
    None
}

/// What a shell runs.
pub(super) enum ShellScript<'a> {
    /// The script given with `-c`.
    Command(&'a Word),
    /// The script on its input: no `-c` and no script file, or `-s`.
    Input,
    /// A script file, which this reader can't read.
    File,
}

/// What a shell run with `args` runs.
pub(super) fn shell_script(args: &[Word]) -> ShellScript<'_> {
    let mut command = false;
    let mut input = false;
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
            input |= flags.contains('s');
            continue;
        }
        if text.starts_with('-') || text.starts_with('+') {
            continue;
        }
        return match (command, input) {
            (true, _) => ShellScript::Command(word),
            (false, true) => ShellScript::Input,
            (false, false) => ShellScript::File,
        };
    }
    // `-c` with nothing after it runs nothing; without `-c` the shell reads
    // its input.
    if command {
        ShellScript::File
    } else {
        ShellScript::Input
    }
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
