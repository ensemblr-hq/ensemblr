//! AFK's history deny list (the plan's §1.2, ADR 0197): `gh pr merge` and
//! the merge, auto-merge and review-thread GraphQL mutations, `gh pr
//! review|comment|close|reopen`, a `git push` that forces without
//! `--force-with-lease` or deletes, `git commit --amend`, and `git
//! filter-branch`/`filter-repo`. Rebasing, pulling and merging into the
//! Workspace's branch pass: resolving a conflict with the base is AFK's to
//! do. It lexes tolerantly and recurses into `bash -c`, `sh -c` and `nix
//! develop -c`. A guard against the model's habits, not a boundary:
//! `python -c` can still run `gh`.

use super::Denial;
use super::lex::{LexMode, lex};
use super::words::{Inner, MAX_DEPTH, basename, inner, long_match, unwrap, words};

const GH_MERGE: &str = "`gh pr merge` merges a pull request.";
const GH_ANSWER: &str = "`gh pr review`, `comment`, `close` and `reopen` answer or close a pull \
                         request.";
const GH_API_MERGE: &str = "This `gh api` call merges a pull request.";
const GH_GRAPHQL: &str = "This `gh api` call merges or auto-merges a pull request, or answers, \
                          resolves or dismisses a review.";
const PUSH: &str = "This `git push` forces without `--force-with-lease`, or deletes, so it can \
                    throw away what's on the remote.";
const AMEND: &str = "`git commit --amend` rewrites a commit.";
const FILTER: &str = "`git filter-branch` and `git filter-repo` rewrite history.";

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

fn within(command: &str, depth: u8) -> Option<&'static str> {
    // Tolerant fails only on nesting too deep to read: refuse what it hides.
    let segments = match lex(command, LexMode::Tolerant) {
        Ok(segments) => segments,
        Err(violation) => return Some(violation.message),
    };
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

/// Before the subcommand gh may read a flag's next word as its value
/// (`--body view merge`), so the line is judged both ways.
fn gh(args: &[&str]) -> Option<&'static str> {
    gh_reading(args, false).or_else(|| gh_reading(args, true))
}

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
