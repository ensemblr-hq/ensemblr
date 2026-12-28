//! AFK's history deny list (the plan's §1.2, ADR 0197): `gh pr merge`, `gh pr
//! review|comment|close|reopen`, `gh issue close|reopen` on a pull request's
//! address, a `git push` that forces without
//! `--force-with-lease` or deletes, `git commit --amend`, and `git
//! filter-branch`/`filter-repo`; for `glab`, `mr merge|accept`, `approve`,
//! `unapprove`, `revoke`, `note`, `comment`, `close`, `reopen` and `delete`,
//! the REST and GraphQL calls of both that do the same or delete a branch
//! ([`super::afk_api`]), and what prints a secret
//! (`variable`, a token, a pipeline's variables). Rebasing, pulling and
//! merging into the
//! Workspace's branch pass: resolving a conflict with the base is AFK's to
//! do. It lexes tolerantly and recurses into `bash -c`, `sh -c` and `nix
//! develop -c`. A guard against the model's habits, not a boundary:
//! `python -c` can still run `gh`.

use super::Denial;
use super::afk_api::{GLAB_SECRET, gh_api, glab_api};
use super::glab_words::{segments, shows_token};
use super::lex::{LexMode, lex};
use super::words::{dispatch, long_match, words};

const GH_MERGE: &str = "`gh pr merge` merges a pull request.";
const GH_ANSWER: &str = "`gh pr review`, `comment`, `close` and `reopen` answer or close a pull \
                         request.";
const GH_ISSUE_PULL: &str = "`gh issue close` and `reopen` on a pull request's address close \
                             and reopen the pull request.";
const PUSH: &str = "This `git push` forces without `--force-with-lease`, or deletes, so it can \
                    throw away what's on the remote.";
const AMEND: &str = "`git commit --amend` rewrites a commit.";
const FILTER: &str = "`git filter-branch` and `git filter-repo` rewrite history.";
const GLAB_MERGE: &str = "`glab mr merge` (alias `accept`) merges a merge request, or turns on \
                          auto-merge.";
const GLAB_ANSWER: &str = "`glab mr approve`, `unapprove`, `revoke`, `note`, `comment`, `close`, \
                           `reopen` and `delete` answer, close or remove a merge request.";
const ALIAS: &str = "`alias set` and `alias import` define a command that can hide a denied one.";
const UNREADABLE: &str = "`env -S` splits its string by rules of its own, so what it runs can't be \
                          checked. Write the command out.";

/// `git push`'s flags that force without a lease, or delete.
/// `--force-with-lease` passes: it pushes a rebased branch only over what
/// the remote held when it was last fetched.
const PUSH_DENIED: &[&str] = &["--force", "--mirror", "--delete", "--prune"];

/// The rule `command` breaks while AFK is on, if any: what it does, in one
/// sentence.
#[must_use]
pub fn afk_denial(command: &str) -> Option<Denial> {
    within(command, 0).map(Denial::new)
}

/// The rule broken by `command`, whose shell nesting is `depth` deep.
fn within(command: &str, depth: u8) -> Option<&'static str> {
    let segments = match lex(command, LexMode::Tolerant) {
        Ok(segments) => segments,
        Err(violation) => return Some(violation.message),
    };
    segments.iter().find_map(|segment| {
        dispatch(&words(segment), depth, within, program, |_| {
            Some(UNREADABLE)
        })
    })
}

/// The rule broken by the program `name` run with `args`.
fn program(name: &str, args: &[&str]) -> Option<&'static str> {
    match name {
        "gh" => gh(args),
        "glab" => glab(args),
        "git" => git(args),
        _ => None,
    }
}

/// Before the subcommand gh may read a flag's next word as its value
/// (`--body view merge`), so the line is judged both ways.
fn gh(args: &[&str]) -> Option<&'static str> {
    gh_reading(args, false).or_else(|| gh_reading(args, true))
}

/// The rule `args` break when a flag before the subcommand does
/// (`flag_takes_value`) or doesn't take the next word as its value.
fn gh_reading(args: &[&str], flag_takes_value: bool) -> Option<&'static str> {
    let mut positionals = Vec::new();
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if matches!(word, "-R" | "--repo") {
            words.next();
        } else if word.starts_with('-') {
            let before_sub = positionals.len() < 2 && positionals.first() != Some(&"api");
            if flag_takes_value && before_sub && !word.contains('=') {
                words.next();
            }
        } else {
            positionals.push(word);
        }
    }
    match positionals.as_slice() {
        ["pr", "merge", ..] => Some(GH_MERGE),
        ["pr", "review" | "comment" | "close" | "reopen", ..] => Some(GH_ANSWER),
        ["alias", "set" | "import", ..] => Some(ALIAS),
        ["issue", "close" | "reopen", ..] if names_pull(args) => Some(GH_ISSUE_PULL),
        ["api", ..] => gh_api(args),
        _ => None,
    }
}

/// Before the subcommand glab may read a flag's next word as its value, so
/// the line is judged both ways, as gh's is.
fn glab(args: &[&str]) -> Option<&'static str> {
    glab_reading(args, false).or_else(|| glab_reading(args, true))
}

/// The rule `args` break when a flag before the subcommand does
/// (`flag_takes_value`) or doesn't take the next word as its value.
fn glab_reading(args: &[&str], flag_takes_value: bool) -> Option<&'static str> {
    let mut positionals = Vec::new();
    let mut at = 0;
    while let Some(&word) = args.get(at) {
        at += 1;
        if matches!(word, "-R" | "--repo") {
            at += 1;
        } else if word.starts_with('-') {
            let before_sub = positionals.len() < 2;
            if flag_takes_value && before_sub && !word.contains('=') {
                at += 1;
            }
        } else {
            positionals.push(word);
            if positionals == ["api"] {
                return glab_api(args);
            }
        }
    }
    glab_command(&positionals, args)
}

/// The rule broken by `glab`'s `positionals` (its group, subcommand and
/// their operands) with the flags in `args`.
fn glab_command(positionals: &[&str], args: &[&str]) -> Option<&'static str> {
    match positionals {
        ["mr", "merge" | "accept", ..] => Some(GLAB_MERGE),
        ["mr", "note" | "comment", "list", ..] => None,
        [
            "mr",
            "approve" | "unapprove" | "revoke" | "close" | "reopen" | "delete" | "del" | "note"
            | "comment",
            ..,
        ] => Some(GLAB_ANSWER),
        ["mr", "update", ..] if args.iter().any(|word| long(word, &["--auto-merge"])) => {
            Some(GLAB_MERGE)
        }
        ["alias", "set" | "import", ..] => Some(ALIAS),
        ["variable", ..] => Some(GLAB_SECRET),
        ["config", "get", key, ..] if key.eq_ignore_ascii_case("token") => Some(GLAB_SECRET),
        ["auth", "status", ..] if shows_token(args) => Some(GLAB_SECRET),
        ["ci" | "pipe" | "pipeline", "get", ..]
            if args.iter().any(|word| long(word, &["--with-variables"])) =>
        {
            Some(GLAB_SECRET)
        }
        _ => None,
    }
}

/// Whether `args`, the words of a `gh issue close` or `reopen` line, name a
/// pull request's address anywhere but in the value of a flag that takes text.
fn names_pull(args: &[&str]) -> bool {
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if matches!(
            word,
            "-c" | "--comment" | "-r" | "--reason" | "--duplicate-of"
        ) {
            words.next();
        } else if !word.starts_with('-') && pull_address(word) {
            return true;
        }
    }
    false
}

/// Whether `target` is a pull request's address (`…/pull/<n>`, and whatever
/// follows the number), which `gh issue close` and `reopen` act on. The number
/// may be a variable. A repository or an owner named `pull` is none: in a full
/// URL those are the two segments after the host, unless a variable anywhere
/// before `pull` may stand for more than one of them.
fn pull_address(target: &str) -> bool {
    let path: Vec<&str> = segments(target).collect();
    let owner = if target.contains("://") { 2 } else { 0 };
    path.windows(2).enumerate().any(|(at, pair)| {
        let names_repository = (owner..owner + 2).contains(&at)
            && path
                .get(..at)
                .is_some_and(|before| before.iter().all(|part| !part.contains('$')));
        !names_repository
            && matches!(pair, ["pull", number]
                if number.starts_with(|first: char| first.is_ascii_digit() || first == '$'))
    })
}

fn git(args: &[&str]) -> Option<&'static str> {
    let mut words = args.iter();
    let sub = loop {
        let &word = words.next()?;
        match word {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--config-env" => {
                words.next();
            }
            _ if word.starts_with('-') => {}
            _ => break word,
        }
    };
    let rest = words.as_slice();
    match sub {
        "push" => push(rest),
        "commit" if rest.iter().any(|word| long(word, &["--amend"])) => Some(AMEND),
        "filter-branch" | "filter-repo" => Some(FILTER),
        _ => None,
    }
}

fn push(args: &[&str]) -> Option<&'static str> {
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        let denied = match word {
            "--" => return words.any(|word| forced_or_deleting(word)).then_some(PUSH),
            _ if word.starts_with("--") => long(word, PUSH_DENIED),
            _ if word.len() > 1 && word.starts_with('-') => short_denied(word, &mut words),
            _ => forced_or_deleting(word),
        };
        if denied {
            return Some(PUSH);
        }
    }
    None
}

/// A refspec that forces (`+`) or deletes (`:`) what it pushes.
fn forced_or_deleting(word: &str) -> bool {
    word.starts_with(['+', ':'])
}

/// Whether the short options `word` force or delete; an `o` that ends it
/// takes the next of `words` as its value.
fn short_denied(word: &str, words: &mut std::slice::Iter<'_, &str>) -> bool {
    for (at, letter) in word.char_indices().skip(1) {
        match letter {
            'f' | 'd' => return true,
            'o' => {
                if at + 1 == word.len() {
                    words.next();
                }
                return false;
            }
            _ => {}
        }
    }
    false
}

/// Whether `word` is one of `flags` (canonical `--name`s), abbreviated or
/// whole, with or without a value.
fn long(word: &str, flags: &[&str]) -> bool {
    word.strip_prefix("--").is_some_and(|name| {
        let name = name.split('=').next().unwrap_or(name);
        long_match(flags, name).is_some()
    })
}
