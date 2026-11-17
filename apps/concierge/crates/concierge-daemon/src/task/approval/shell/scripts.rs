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
    fn of(words: &[Word], part: impl Fn(&Word) -> &str) -> Self {
        Self {
            text: joined(words, part),
            dynamic: words.iter().any(|word| word.dynamic),
        }
    }
}

/// The script a program that runs one is given: `su -c`, `runuser -c`,
/// `script -c`, `flock -c`, `npx -c`, `nix-shell --run`, `trap`'s action,
/// the command after `nix ... -c`, or what `watch` runs.
pub(super) fn script_of(name: &str, args: &[Word]) -> Option<Script> {
    match name {
        "su" | "runuser" | "script" | "flock" => option_value(args, &["-c", "--command"]),
        "npx" | "npm" => option_value(args, &["-c", "--call"]),
        "nix-shell" => option_value(args, &["--run", "--command"]),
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
            // Its quoted template runs through a shell, with `{}` filled in.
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

fn text(word: &Word) -> &str {
    &word.text
}

/// The value of the first of `names` among `args`: the word after it, or
/// what follows `=` in a long option.
fn option_value(args: &[Word], names: &[&str]) -> Option<Script> {
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let text = word.text.as_str();
        if names.contains(&text) {
            return words
                .next()
                .map(|value| Script::of(std::slice::from_ref(value), self::text));
        }
        let long = names.iter().filter(|name| name.starts_with("--"));
        for name in long {
            if let Some(value) = text
                .strip_prefix(name)
                .and_then(|rest| rest.strip_prefix('='))
            {
                return Some(Script {
                    text: value.to_owned(),
                    dynamic: word.dynamic,
                });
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
