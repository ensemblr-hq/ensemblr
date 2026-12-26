//! The shells that run a script, and the scripts they are given.

use super::attached;
use super::wrappers::Next;

/// Whether the program `name` is a shell.
pub(super) fn is_shell(name: &str) -> bool {
    matches!(name, "bash" | "sh" | "zsh" | "dash" | "ksh" | "fish")
}

/// What the word after `option`, one the shell `name` is given, is to it.
///
/// `o` and `O` take the next word (`-euo pipefail`). Written before other
/// letters, bash still reads the next word as their value and zsh the letters.
/// fish's options are its own, so all of them are doubtful.
fn after_shell_option(name: &str, option: &str) -> Next {
    if name == "fish" {
        return Next::Doubtful;
    }
    if let Some(long) = option.strip_prefix("--") {
        return match long {
            "" | "login" | "noediting" | "noprofile" | "norc" | "posix" | "restricted"
            | "verbose" => Next::Free,
            "rcfile" | "init-file" => Next::Value,
            _ => Next::Doubtful,
        };
    }
    match option.find(['o', 'O']) {
        None => Next::Free,
        Some(at) if at + 1 == option.len() => Next::Value,
        Some(_) => Next::Doubtful,
    }
}

/// The `-c` scripts the shell `name` may be given in `args`: none when it is no
/// shell or is given none.
///
/// Options may stand between `-c` and the script, and the script is the first
/// word that is neither one nor the value of one. Behind a doubtful option
/// ([`after_shell_option`]) that word may be the value, so it and the next are
/// both returned. Without a `-c`, such a word is the shell's script file, whose
/// arguments aren't the shell's.
pub(super) fn shell_scripts<'a>(name: &str, args: &[&'a str]) -> Vec<&'a str> {
    let mut scripts = Vec::new();
    if !is_shell(name) {
        return scripts;
    }
    let mut takes_command = false;
    let mut next = Next::Free;
    for &word in args {
        if next == Next::Value {
            next = Next::Free;
        } else if word.starts_with(['-', '+']) {
            let short = word.starts_with('-') && !word.starts_with("--") && word.contains('c');
            let is_command = short || word.starts_with("--command");
            takes_command |= is_command;
            if is_command && name == "fish" && !attached(word).is_empty() {
                scripts.push(attached(word));
            }
            next = after_shell_option(name, word);
        } else {
            if takes_command {
                scripts.push(word);
            }
            if next == Next::Free {
                break;
            }
            next = Next::Free;
        }
    }
    scripts
}
