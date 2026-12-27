//! AFK's history deny list (the plan's §1.2, ADR 0197): `gh pr merge` and
//! the merge, auto-merge and review-thread GraphQL mutations, `gh pr
//! review|comment|close|reopen`, a `git push` that forces without
//! `--force-with-lease` or deletes, `git commit --amend`, and `git
//! filter-branch`/`filter-repo`; for `glab`, `mr merge|accept`, `approve`,
//! `unapprove`, `revoke`, `note`, `comment`, `close`, `reopen` and `delete`,
//! the REST and GraphQL calls that do the same, and what prints a secret
//! (`variable`, a token, a pipeline's variables). Rebasing, pulling and
//! merging into the
//! Workspace's branch pass: resolving a conflict with the base is AFK's to
//! do. It lexes tolerantly and recurses into `bash -c`, `sh -c` and `nix
//! develop -c`. A guard against the model's habits, not a boundary:
//! `python -c` can still run `gh`.

use super::Denial;
use super::glab_words::{is_graphql, merge_request_part, parse_api, secret_endpoint, shows_token};
use super::lex::{LexMode, lex};
use super::words::{dispatch, long_match, words};

const GH_MERGE: &str = "`gh pr merge` merges a pull request.";
const GH_ANSWER: &str = "`gh pr review`, `comment`, `close` and `reopen` answer or close a pull \
                         request.";
const GH_API_MERGE: &str = "This `gh api` call merges a pull request.";
const GH_API_PULL: &str = "This `gh api` call changes a pull request, so it can close it.";
const GH_GRAPHQL: &str = "This `gh api` call merges or auto-merges a pull request, or answers, \
                          resolves or dismisses a review.";
const PUSH: &str = "This `git push` forces without `--force-with-lease`, or deletes, so it can \
                    throw away what's on the remote.";
const AMEND: &str = "`git commit --amend` rewrites a commit.";
const FILTER: &str = "`git filter-branch` and `git filter-repo` rewrite history.";
const GLAB_MERGE: &str = "`glab mr merge` (alias `accept`) merges a merge request, or turns on \
                          auto-merge.";
const GLAB_ANSWER: &str = "`glab mr approve`, `unapprove`, `revoke`, `note`, `comment`, `close`, \
                           `reopen` and `delete` answer, close or remove a merge request.";
const GLAB_API: &str = "This `glab api` call merges, approves, answers or closes a merge \
                        request.";
const GLAB_GRAPHQL: &str = "This `glab api` call merges, updates or closes a merge request, or \
                            answers or resolves a discussion.";
const GLAB_FILE_BODY: &str = "This `glab api` call reads its body or its GraphQL query from a \
                              file, so it can't be checked for a merge, a close or an answer.";
const ALIAS: &str = "`alias set` and `alias import` define a command that can hide a denied one.";
const GLAB_SECRET: &str = "`glab variable`, a token key of `glab config get`, `glab auth status \
                           --show-token`, `glab ci get --with-variables` and `glab api` on \
                           variables or tokens print secrets.";

const UNREADABLE: &str = "`env -S` splits its string by rules of its own, so what it runs can't be \
                          checked. Write the command out.";

/// The GraphQL mutations that merge a merge request or answer a discussion.
const GLAB_MUTATIONS: &[&str] = &[
    "mergeRequestAccept",
    "mergeRequestApprove",
    "mergeRequestUpdate",
    "discussionToggleResolve",
    "createNote",
    "createDiffNote",
    "createImageDiffNote",
    "updateNote",
    "destroyNote",
];

/// What follows `merge_requests/<iid>/` in a REST path that only merges or
/// approves: refused with any method.
const GLAB_MR_ACTIONS: &[&str] = &[
    "merge",
    "approve",
    "unapprove",
    "reset_approvals",
    "cancel_merge_when_pipeline_succeeds",
];

/// What follows `merge_requests/<iid>/` in a REST path that also reads:
/// refused with a write.
const GLAB_MR_THREADS: &[&str] = &["notes", "discussions"];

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
        ["api", operands @ ..] if changes_pull(operands, args) => Some(GH_API_PULL),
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
                return glab_api(args.get(at..).unwrap_or_default());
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

/// The rule broken by `glab api` with `args` after `api`: a REST path that
/// merges or approves, or that answers a discussion with a write, a
/// GraphQL mutation that does, or a path that returns a secret. Any
/// operand may be the endpoint: a flag's value reads as one too.
fn glab_api(args: &[&str]) -> Option<&'static str> {
    let call = parse_api(args);
    let writes = call.writes();
    for operand in args {
        if secret_endpoint(operand) {
            return Some(GLAB_SECRET);
        }
        match merge_request_part(operand) {
            Some(part) if GLAB_MR_ACTIONS.contains(&part) => return Some(GLAB_API),
            Some(part) if writes && GLAB_MR_THREADS.contains(&part) => return Some(GLAB_API),
            Some("") if writes && args.iter().any(|word| word.contains("state_event")) => {
                return Some(GLAB_API);
            }
            Some("") if writes && call.from_file => return Some(GLAB_FILE_BODY),
            _ => {}
        }
    }
    if call.from_file && args.iter().any(|word| is_graphql(word)) {
        return Some(GLAB_FILE_BODY);
    }
    args.iter()
        .any(|word| {
            GLAB_MUTATIONS
                .iter()
                .any(|mutation| word.contains(mutation))
        })
        .then_some(GLAB_GRAPHQL)
}

/// Whether `gh api` with `args` writes to a pull request itself
/// (`…/pulls/<n>`, not a sub-path) in a way that can close it: a `state`
/// field, or a body or field read from a file. A read such as `--jq
/// .state` has no `state=`, so it passes. `operands` are the words
/// after `api`. Every supplied method must be GET to exempt query fields;
/// mixed method options remain writes regardless of their order.
fn changes_pull(operands: &[&str], args: &[&str]) -> bool {
    operands.iter().any(|operand| pull_itself(operand))
        && !gh_explicit_get(args)
        && args
            .iter()
            .any(|word| word.contains("state=") || word.contains("=@") || long(word, &["--input"]))
}

/// Whether `args` explicitly select GET with every method option. Values of
/// other gh API flags are consumed so they cannot impersonate a method.
/// Returns false when no method is supplied or any method is not GET.
fn gh_explicit_get(args: &[&str]) -> bool {
    let mut words = args.iter().copied();
    let mut seen = false;
    while let Some(word) = words.next() {
        if word == "--" {
            break;
        }
        let method = if let Some(long) = word.strip_prefix("--") {
            let (name, value) = long
                .split_once('=')
                .map_or((long, None), |(name, value)| (name, Some(value)));
            let flag = long_match(
                &[
                    "--cache",
                    "--field",
                    "--header",
                    "--hostname",
                    "--input",
                    "--jq",
                    "--method",
                    "--preview",
                    "--raw-field",
                    "--template",
                ],
                name,
            );
            flag.and_then(|flag| {
                let value = value.or_else(|| words.next()).unwrap_or_default();
                (flag == "--method").then_some(value)
            })
        } else if let Some(letters) = word.strip_prefix('-') {
            letters
                .char_indices()
                .find(|(_, letter)| "FHXfpqt".contains(*letter))
                .and_then(|(at, letter)| {
                    let attached = letters.get(at + letter.len_utf8()..).unwrap_or_default();
                    let value = if attached.is_empty() {
                        words.next().unwrap_or_default()
                    } else {
                        attached
                    };
                    (letter == 'X').then_some(value)
                })
        } else {
            None
        };
        if let Some(method) = method {
            if !method.eq_ignore_ascii_case("GET") {
                return false;
            }
            seen = true;
        }
    }
    seen
}

/// A REST endpoint of one pull request: `…/pulls/<n>`.
fn pull_itself(endpoint: &str) -> bool {
    let path = endpoint.split(['?', '#']).next().unwrap_or(endpoint);
    let mut tail = path.trim_end_matches('/').rsplit('/');
    let number = tail.next().unwrap_or_default();
    !number.is_empty()
        && number.bytes().all(|byte| byte.is_ascii_digit())
        && tail.next() == Some("pulls")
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
