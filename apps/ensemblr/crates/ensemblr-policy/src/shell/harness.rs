//! A Harness CLI started from an agent's shell (ADR 0235): `codex exec`,
//! `codex e`, `codex review`, `claude -p` or `--print`, `pi -p`, `--print` or
//! `--mode`, `muse exec`, `serve`, `acp` or `attach`. An agent starts another agent only as an Ensemblr Session, where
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
use super::words::{dispatch, is_data, words};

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

/// `muse`'s global options that take the next word as their value.
const MUSE_VALUED: &[&str] = &[
    "-c",
    "--config",
    "--agents",
    "--provider",
    "--preset",
    "--model",
    "--contributor-mode",
    "--reasoning-effort",
    "--effort",
    "--base-url",
    "--image",
    "--workspace",
    "--worktree-base",
    "--worktree-existing",
    "--approval-mode",
    "--permission-profile",
    "--approval-judge",
    "--echo-delay-ms",
    "--sandbox-network",
];

/// The values `-w` and `--worktree` may take; they also stand alone.
const MUSE_WORKTREE_MODES: [&str; 3] = ["off", "create", "existing"];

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
        .filter(|segment| !is_data(segment))
        .find_map(|segment| dispatch(&words(segment), depth, within, program, named))
}

/// The label of the launch `text` may make, a string `env -S` splits by rules
/// of its own: it names a Harness CLI, and how it runs it can't be read.
fn named(text: &str) -> Option<&'static str> {
    text.split(|character: char| !character.is_ascii_alphanumeric())
        .find_map(|name| match name {
            "codex" => Some("codex exec"),
            "muse" => Some("muse exec"),
            "claude" => Some("claude -p"),
            "pi" => Some("pi -p"),
            _ => None,
        })
}

/// The label of the launch the program `name` makes with `args`.
fn program(name: &str, args: &[&str]) -> Option<&'static str> {
    match name {
        "codex" => codex(args),
        "muse" => muse(args),
        "claude" => claude(args),
        "pi" => pi(args),
        _ => None,
    }
}

/// `codex exec`, `codex e` or `codex review`: the subcommand is the first
/// word past Codex's global options and their values. A `--help` or `-h`
/// after it, before any `--`, only prints usage, so it passes; past a `--` it
/// is the prompt.
fn codex(args: &[&str]) -> Option<&'static str> {
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if CODEX_VALUED.contains(&word) {
            words.next();
        } else if !word.starts_with('-') {
            let asks_help = words
                .take_while(|&&word| word != "--")
                .any(|&word| matches!(word, "--help" | "-h"));
            return match word {
                _ if asks_help => None,
                "exec" | "e" => Some("codex exec"),
                "review" => Some("codex review"),
                _ => None,
            };
        }
    }
    None
}

/// The label of `muse <args>` when it runs or drives an agent: `exec`,
/// `serve`, `acp` or `attach`, unless it only asks for help. A bare `muse`, `login` and the other
/// subcommands pass.
fn muse(args: &[&str]) -> Option<&'static str> {
    let mut words = args.iter().peekable();
    while let Some(&word) = words.next() {
        if MUSE_VALUED.contains(&word) {
            words.next();
        } else if matches!(word, "-w" | "--worktree") {
            words.next_if(|next| MUSE_WORKTREE_MODES.contains(next));
        } else if !word.starts_with('-') {
            let asks_help = words
                .take_while(|&&word| word != "--")
                .any(|&word| matches!(word, "--help" | "-h"));
            return match word {
                _ if asks_help => None,
                "exec" => Some("muse exec"),
                "serve" => Some("muse serve"),
                "acp" => Some("muse acp"),
                "attach" => Some("muse attach"),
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
