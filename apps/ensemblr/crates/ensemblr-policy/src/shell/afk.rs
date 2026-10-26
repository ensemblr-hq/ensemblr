//! AFK's history deny list (the plan's §1.2): `gh pr merge` and the merge,
//! auto-merge and review-thread GraphQL mutations, `gh pr
//! review|comment|close|reopen`, a forced or deleting `git push`, `git
//! commit --amend`, `git rebase`, `git filter-branch`/`filter-repo`, `git
//! pull`, and `git merge` but `--abort`. It lexes tolerantly and recurses
//! into `bash -c`, `sh -c` and `nix develop -c`. A guard against the
//! model's habits, not a boundary: `python -c` can still run `gh`.

use super::Denial;
use super::lex::{LexMode, lex};
use super::words::{Inner, MAX_DEPTH, basename, inner, long_match, unwrap, words};

const GH_MERGE: &str = "`gh pr merge` merges a pull request.";
const GH_ANSWER: &str = "`gh pr review`, `comment`, `close` and `reopen` answer or close a pull \
                         request.";
const GH_API_MERGE: &str = "This `gh api` call merges a pull request.";
const GH_GRAPHQL: &str = "This `gh api` call merges or auto-merges a pull request, or answers, \
                          resolves or dismisses a review.";
const PUSH: &str = "A forced or deleting `git push` rewrites published history.";
const AMEND: &str = "`git commit --amend` rewrites a commit.";
const REBASE: &str = "`git rebase` rewrites history.";
const FILTER: &str = "`git filter-branch` and `git filter-repo` rewrite history.";
const PULL: &str = "`git pull` merges another branch into this one, which is the user's call.";
const MERGE: &str = "`git merge` merges another branch into this one, which is the user's call.";

/// The GraphQL mutations that merge or answer a review.
const MUTATIONS: &[&str] = &[
    "mergePullRequest",
    "enablePullRequestAutoMerge",
    "resolveReviewThread",
    "unresolveReviewThread",
    "minimizeComment",
    "dismissPullRequestReview",
    "addPullRequestReviewThreadReply",
];

/// `git push`'s flags that force or delete.
const PUSH_DENIED: &[&str] = &[
    "--force",
    "--force-with-lease",
    "--force-if-includes",
    "--mirror",
    "--delete",
    "--prune",
];

/// The rule `command` breaks while AFK is on, if any: what it does, in one
/// sentence.
#[must_use]
pub fn afk_denial(command: &str) -> Option<Denial> {
    within(command, 0).map(Denial::new)
}

fn within(command: &str, depth: u8) -> Option<&'static str> {
    let segments = lex(command, LexMode::Tolerant).unwrap_or_default();
    segments
        .iter()
        .find_map(|segment| run(&words(segment), depth))
}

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
        "gh" => gh(rest),
        "git" => git(rest),
        _ => None,
    }
}

fn gh(args: &[&str]) -> Option<&'static str> {
    let mut positionals = Vec::new();
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if matches!(word, "-R" | "--repo") {
            words.next();
        } else if !word.starts_with('-') {
            positionals.push(word);
        }
    }
    match positionals.as_slice() {
        ["pr", "merge", ..] => Some(GH_MERGE),
        ["pr", "review" | "comment" | "close" | "reopen", ..] => Some(GH_ANSWER),
        // Any operand: a flag's value (`-X PUT`) reads as one too.
        ["api", operands @ ..] if operands.iter().any(|operand| merges(operand)) => {
            Some(GH_API_MERGE)
        }
        ["api", ..]
            if args
                .iter()
                .any(|word| MUTATIONS.iter().any(|mutation| word.contains(mutation))) =>
        {
            Some(GH_GRAPHQL)
        }
        _ => None,
    }
}

/// A REST endpoint that merges a pull request: `…/pulls/<n>/merge`.
fn merges(endpoint: &str) -> bool {
    let path = endpoint.split('?').next().unwrap_or(endpoint);
    let path = path.trim_end_matches('/');
    path.ends_with("/merge") && path.contains("pulls/")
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
        "rebase" => Some(REBASE),
        "filter-branch" | "filter-repo" => Some(FILTER),
        "pull" => Some(PULL),
        "merge" if !rest.contains(&"--abort") => Some(MERGE),
        _ => None,
    }
}

fn push(args: &[&str]) -> Option<&'static str> {
    let mut ended = false;
    let mut words = args.iter();
    while let Some(&word) = words.next() {
        if !ended && word == "--" {
            ended = true;
        } else if !ended && word.starts_with("--") {
            if long(word, PUSH_DENIED) {
                return Some(PUSH);
            }
        } else if !ended && word.len() > 1 && word.starts_with('-') {
            for (at, letter) in word[1..].char_indices() {
                if matches!(letter, 'f' | 'd') {
                    return Some(PUSH);
                }
                if letter == 'o' {
                    if at + 2 == word.len() {
                        words.next();
                    }
                    break;
                }
            }
        } else if word.starts_with('+') || word.starts_with(':') {
            return Some(PUSH);
        }
    }
    None
}

/// Whether `word` is one of `flags` (canonical `--name`s), abbreviated or
/// whole, with or without a value.
fn long(word: &str, flags: &[&str]) -> bool {
    word.strip_prefix("--").is_some_and(|name| {
        let name = name.split('=').next().unwrap_or(name);
        long_match(flags, name).is_some()
    })
}
