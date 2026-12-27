//! Programs that run a script given to them as a string or as words:
//! shells, `su -c`, `trap`, `nix ... -c`, `watch` and the like.

use super::super::lex::Word;
use super::joined;
use super::prefixes::skip_options;

/// A script a program runs.
pub(super) struct Script {
    pub(super) text: String,
    /// Whether it holds something not known until the outer shell runs it,
    /// such as `{}` or a `$1`, so the paths it touches can't be judged.
    pub(super) dynamic: bool,
}

impl Script {
    /// The script `words` make, joined with spaces, each as `part` gives it.
    fn of(words: &[Word], part: impl Fn(&Word) -> &str) -> Self {
        Self {
            text: joined(words, part),
            dynamic: words.iter().any(|word| word.dynamic),
        }
    }
}

/// The scripts a program that runs one is given: `su -c`, `runuser -c`,
/// `script -c`, `npm -c`, `nix-shell --run`, `trap`'s action, the command
/// after `nix ... -c`, or what `watch` runs. `name` is the program and `args`
/// its arguments; returns none for any other program. A prefix that can run
/// a script, such as `flock`, is read with the prefixes.
pub(super) fn scripts_of(name: &str, args: &[Word]) -> Vec<Script> {
    match name {
        "su" | "runuser" | "script" => option_values(args, &["-c", "--command"]),
        "npm" => option_values(args, &["-c", "--call"]),
        "nix-shell" => option_values(args, &["--run", "--command"]),
        name => command_script(name, args).into_iter().collect(),
    }
}

/// The script the program `name` makes of its own `args`: `trap`'s action,
/// the command after `nix ... -c`, `parallel`'s template or what `watch`
/// runs. `parallel` fills `{}` in and runs its template through a shell, so
/// that script is dynamic. `None` for any other program, or without one.
fn command_script(name: &str, args: &[Word]) -> Option<Script> {
    match name {
        "trap" => {
            let action = args.iter().find(|word| word.text != "--")?;
            (!action.text.starts_with('-')).then(|| Script::of(std::slice::from_ref(action), text))
        }
        "nix" => {
            let at = args
                .iter()
                .position(|word| matches!(word.text.as_str(), "-c" | "--command"))?;
            let command = args.get(at + 1..).filter(|command| !command.is_empty())?;
            Some(Script::of(command, |word| &word.raw))
        }
        "parallel" => {
            let start = args
                .iter()
                .take_while(|word| word.text.starts_with('-'))
                .count();
            let end = args
                .iter()
                .position(|word| matches!(word.text.as_str(), ":::" | "::::"))
                .unwrap_or(args.len());
            let command = args.get(start..end).filter(|command| !command.is_empty())?;
            Some(Script {
                dynamic: true,
                ..Script::of(command, text)
            })
        }
        "watch" => {
            let at = skip_options(args, 0, &["-n", "--interval"], false);
            let command = args.get(at..).filter(|command| !command.is_empty())?;
            Some(Script::of(command, text))
        }
        _ => None,
    }
}

/// `word` as the shell reads it.
fn text(word: &Word) -> &str {
    &word.text
}

/// Every value of the options `names` among `args`: the word after one, or
/// what follows `=` in a long one. `-c` also counts in a cluster of short
/// options, its value written onto it (`-c'rm x'`) or after it (`-lc 'rm x'`).
pub(super) fn option_values(args: &[Word], names: &[&str]) -> Vec<Script> {
    let value = |(at, word): (usize, &Word)| {
        let text = word.text.as_str();
        let attached = if text.starts_with("--") {
            let (name, value) = text.split_once('=').unwrap_or((text, ""));
            names.contains(&name).then_some(value)
        } else {
            let cluster = text.strip_prefix('-').filter(|_| names.contains(&"-c"))?;
            cluster.split_once('c').map(|(_, value)| value)
        }?;
        if attached.is_empty() {
            let next = args.get(at + 1)?;
            return Some(Script::of(std::slice::from_ref(next), self::text));
        }
        Some(Script {
            text: attached.to_owned(),
            dynamic: word.dynamic,
        })
    };
    args.iter().enumerate().filter_map(value).collect()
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
        if matches!(text, "--rcfile" | "--init-file") {
            words.next();
            continue;
        }
        if let Some(flags) = text
            .strip_prefix(['-', '+'])
            .filter(|flags| !flags.starts_with('-'))
        {
            command |= flags.contains('c');
            input |= flags.contains('s');
            // `-o NAME`, also at the end of a cluster as in `-euo pipefail`,
            // takes the next word.
            if flags.ends_with(['o', 'O']) {
                words.next();
            }
            continue;
        }
        if text.starts_with('-') {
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
