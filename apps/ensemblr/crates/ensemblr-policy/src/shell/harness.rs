//! A Harness CLI started from an agent's shell (ADR 0235): `codex exec`,
//! `codex e`, `codex review`, `claude -p` or `--print`, `pi -p`, `--print` or
//! `--mode`. An agent starts another agent only as an Ensemblr Session, where
//! the user sees it, steers it and stops it, and where the gate, AFK and the
//! compute queue reach it. Programs are matched by basename, behind the
//! wrappers `env`, `timeout`, `sudo` and the rest, and inside `bash -c`,
//! `sh -c` and `nix develop -c`. It lexes tolerantly, so a pipeline
//! (`cat brief.md | codex exec -`) is judged segment by segment.
//!
//! `codex login status`, `codex --version`, `codex mcp list`, `claude
//! --version`, `claude mcp list`, `claude doctor` and `pi --list-models` pass.
//!
//! A guard against the model's habits, not a boundary: the gate reads the
//! command line only, so a script that calls a CLI inside (`python3
//! codex_image.py`) passes, and so does a line the lexer can't read.

use super::lex::{LexMode, lex};
use super::words::{Inner, MAX_DEPTH, basename, inner, unwrap, words};

/// A Harness CLI the command line starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarnessLaunch {
    /// What matched, as the refusal names it: `codex exec`, `codex review`,
    /// `claude -p`, `pi -p`.
    pub label: String,
}

/// Codex's global options that take the next word as their value; a
/// `--flag=value` word takes none.
const CODEX_VALUED: &[&str] = &[
    "-c",
    "--config",
    "-m",
    "--model",
    "-p",
    "--profile",
    "-C",
    "--cd",
    "-s",
    "--sandbox",
    "-a",
    "--ask-for-approval",
    "-i",
    "--image",
    "--enable",
    "--disable",
    "--add-dir",
    "--local-provider",
];

/// The Harness CLI `command` starts, if any.
///
/// # Arguments
///
/// * `command` - A shell command line, as an agent's shell tool received it.
///
/// # Returns
///
/// The first launch found, in reading order, or `None` when none starts one
/// or the line nests too deep to read.
#[must_use]
pub fn harness_launch(command: &str) -> Option<HarnessLaunch> {
    within(command, 0).map(|label| HarnessLaunch {
        label: label.to_owned(),
    })
}

/// The label of the first launch in `command`, whose shell nesting is
/// `depth` deep.
fn within(command: &str, depth: u8) -> Option<&'static str> {
    let segments = lex(command, LexMode::Tolerant).ok()?;
    segments
        .iter()
        .find_map(|segment| run(&words(segment), depth))
}

/// The label of the launch `words` make, one segment's words, or what
/// they run inside a shell or dev shell.
fn run(words: &[&str], depth: u8) -> Option<&'static str> {
    let words = unwrap(words);
    if depth < MAX_DEPTH {
        match inner(words) {
            Some(Inner::Script(script)) => return within(script, depth + 1),
            Some(Inner::Words(words)) => return run(words, depth + 1),
            None => {}
        }
    }
    let (&head, rest) = words.split_first()?;
    match basename(head) {
        "codex" => codex(rest),
        "claude" => claude(rest),
        "pi" => pi(rest),
        _ => None,
    }
}

/// `codex exec`, `codex e` or `codex review`: the subcommand is the first
/// word past Codex's global options and their values.
fn codex(args: &[&str]) -> Option<&'static str> {
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if CODEX_VALUED.contains(&word) {
            words.next();
        } else if !word.starts_with('-') {
            return match word {
                "exec" | "e" => Some("codex exec"),
                "review" => Some("codex review"),
                _ => None,
            };
        }
    }
    None
}

/// `claude -p` or `claude --print`, anywhere before a `--`.
fn claude(args: &[&str]) -> Option<&'static str> {
    args.iter()
        .take_while(|&&word| word != "--")
        .any(|word| print_flag(word))
        .then_some("claude -p")
}

/// `pi -p`, `--print` or `--mode`, anywhere before a `--`.
fn pi(args: &[&str]) -> Option<&'static str> {
    args.iter()
        .take_while(|&&word| word != "--")
        .any(|word| print_flag(word) || mode_flag(word))
        .then_some("pi -p")
}

/// Whether `word` is `-p` (alone or in a cluster of short flags such as
/// `-cp`), `--print` or `--print=…`.
fn print_flag(word: &str) -> bool {
    match word.strip_prefix("--") {
        Some(name) => name.split('=').next() == Some("print"),
        None => word.strip_prefix('-').is_some_and(|letters| {
            !letters.is_empty()
                && letters.chars().all(|letter| letter.is_ascii_alphabetic())
                && letters.contains('p')
        }),
    }
}

/// Whether `word` is `--mode` or `--mode=…`.
fn mode_flag(word: &str) -> bool {
    word.strip_prefix("--")
        .is_some_and(|name| name.split('=').next() == Some("mode"))
}

#[cfg(test)]
mod tests {
    use super::harness_launch;

    /// The label `command` is refused under, if it is.
    fn label(command: &str) -> Option<String> {
        harness_launch(command).map(|launch| launch.label)
    }

    #[test]
    fn codex_exec_e_and_review_are_refused_past_global_options() {
        for (command, expected) in [
            ("codex exec 'fix it'", "codex exec"),
            ("codex e 'fix it'", "codex exec"),
            ("codex review --uncommitted", "codex review"),
            ("codex -m gpt-5 exec x", "codex exec"),
            (
                "codex --model gpt-5 -c a=b -s read-only exec x",
                "codex exec",
            ),
            ("codex --search --model=o3 exec x", "codex exec"),
            ("codex -C /tmp --add-dir /x review", "codex review"),
        ] {
            assert_eq!(label(command).as_deref(), Some(expected), "{command}");
        }
    }

    #[test]
    fn codex_options_that_aren_t_a_launch_pass() {
        for command in [
            "codex login status",
            "codex login",
            "codex --version",
            "codex mcp list",
            "codex -m exec login status",
            "codex",
        ] {
            assert_eq!(label(command), None, "{command}");
        }
    }

    #[test]
    fn claude_print_is_refused_and_other_claude_commands_pass() {
        for command in [
            "claude -p 'hi'",
            "claude --print 'hi'",
            "claude --print=x hi",
            "claude --model opus -p hi",
            "claude -cp hi",
        ] {
            assert_eq!(label(command).as_deref(), Some("claude -p"), "{command}");
        }
        for command in [
            "claude --version",
            "claude mcp list",
            "claude doctor",
            "claude --permission-mode plan",
            "claude mcp add x -- npx y -p",
        ] {
            assert_eq!(label(command), None, "{command}");
        }
    }

    #[test]
    fn pi_print_and_mode_are_refused_and_other_pi_commands_pass() {
        for command in [
            "pi -p hi",
            "pi --print hi",
            "pi --mode rpc",
            "pi --mode=json",
        ] {
            assert_eq!(label(command).as_deref(), Some("pi -p"), "{command}");
        }
        for command in ["pi --list-models", "pi --version"] {
            assert_eq!(label(command), None, "{command}");
        }
    }

    #[test]
    fn wrappers_shells_paths_and_pipelines_are_read_through() {
        for (command, expected) in [
            ("env -u OPENAI_API_KEY codex exec x", "codex exec"),
            ("timeout 600 claude -p hi", "claude -p"),
            ("bash -c 'codex exec x'", "codex exec"),
            ("nix develop -c pi -p x", "pi -p"),
            ("/usr/bin/codex exec x", "codex exec"),
            ("cat brief.md | codex exec -", "codex exec"),
            ("cd /tmp && claude -p hi", "claude -p"),
            ("FOO=1 codex exec x", "codex exec"),
        ] {
            assert_eq!(label(command).as_deref(), Some(expected), "{command}");
        }
    }

    #[test]
    fn a_script_that_calls_a_cli_inside_passes() {
        assert_eq!(label("python3 codex_image.py --prompt cat"), None);
    }
}
