//! AFK's rules for `gh api` and `glab api` (ADR 0242): a call is judged by
//! whether it writes, and by what its endpoint or its GraphQL query names.
//! A guard against the model's habits, not a boundary: an endpoint built
//! from a variable alone, or a mutation that a variable inside a query holds,
//! passes.

use super::glab_words::{
    ApiCall, GH_API_FLAGS, GLAB_API_FLAGS, is_graphql, merge_request_part, parse_api,
    secret_endpoint, segments, split_outside,
};

pub(super) const GH_API_MERGE: &str = "This `gh api` call merges a pull request or a branch.";
pub(super) const GH_API_PULL: &str = "This `gh api` call sets the state of a pull request (or of \
                                      an issue, which shares its numbers), or reads its body from \
                                      a file, so it can close one.";
pub(super) const GH_API_REVIEW: &str = "This `gh api` call adds, changes, dismisses or removes a \
                                        review or a review comment on a pull request.";
pub(super) const GH_API_BRANCH: &str = "This `gh api` call deletes, renames or force-moves a \
                                        branch, which can close its pull request.";
pub(super) const GH_GRAPHQL: &str = "This `gh api` GraphQL mutation merges, queues, closes, \
                                     reopens, reviews or comments on a pull request, or deletes \
                                     or moves a branch.";
pub(super) const GH_FILE_QUERY: &str = "This `gh api` call takes its GraphQL query from a file, \
                                        a variable or a substitution, so it can't be checked \
                                        for a merge, a close or an answer. Write the query on \
                                        the line.";
pub(super) const GLAB_API: &str = "This `glab api` call merges, approves, answers, closes or \
                                   deletes a merge request, or changes a merge train.";
pub(super) const GLAB_BRANCH: &str = "This `glab api` call deletes a branch, which can close its \
                                      merge request.";
pub(super) const GLAB_GRAPHQL: &str = "This `glab api` GraphQL mutation merges, updates, closes, \
                                       reviews or comments on a merge request, or deletes a \
                                       branch.";
pub(super) const GLAB_FILE_BODY: &str = "This `glab api` call takes its body from a file, or its \
                                         GraphQL query from a file, a variable or a \
                                         substitution, so it can't be checked for a merge, a \
                                         close or an answer.";
pub(super) const GLAB_SECRET: &str = "`glab variable`, a token key of `glab config get`, `glab \
                                      auth status --show-token`, `glab ci get --with-variables` \
                                      and `glab api` on variables or tokens print secrets.";

/// GitHub's GraphQL mutations that merge, queue, close, reopen, review or
/// comment on a pull request, or delete or move a branch. Checked against
/// <https://docs.github.com/public/fpt/schema.docs.graphql>.
const GH_MUTATIONS: &[&str] = &[
    "addComment",
    "addPullRequestReview",
    "addPullRequestReviewComment",
    "addPullRequestReviewThread",
    "addPullRequestReviewThreadReply",
    "archivePullRequest",
    "closePullRequest",
    "deletePullRequestReview",
    "deletePullRequestReviewComment",
    "deleteRef",
    "dequeuePullRequest",
    "disablePullRequestAutoMerge",
    "dismissPullRequestReview",
    "enablePullRequestAutoMerge",
    "enqueuePullRequest",
    "mergeBranch",
    "mergePullRequest",
    "minimizeComment",
    "reopenPullRequest",
    "resolveReviewThread",
    "setPullRequestStatus",
    "submitPullRequestReview",
    "unminimizeComment",
    "unresolveReviewThread",
    "updatePullRequest",
    "updatePullRequestReview",
    "updatePullRequestReviewComment",
    "updateRef",
    "updateRefs",
];

/// GitLab's GraphQL mutations that merge, update, close or review a merge
/// request, comment, or delete a branch. Checked against
/// <https://docs.gitlab.com/api/graphql/reference/mutations/>;
/// `mergeRequestApprove` is not listed there and stays refused.
const GLAB_MUTATIONS: &[&str] = &[
    "branchDelete",
    "createDiffNote",
    "createDiscussion",
    "createImageDiffNote",
    "createLatestDiffNote",
    "createNote",
    "destroyNote",
    "discussionToggleResolve",
    "mergeRequestAccept",
    "mergeRequestApprove",
    "mergeRequestDestroyRequestedChanges",
    "mergeRequestRequestChanges",
    "mergeRequestUpdate",
    "mergeTrainsDeleteCar",
    "noteConvertToThread",
    "repositionImageDiffNote",
    "updateImageDiffNote",
    "updateNote",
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
const GLAB_MR_THREADS: &[&str] = &["notes", "discussions", "draft_notes"];

/// The rule `gh api` breaks with `args`, every word of the `gh` line (the
/// flags before `api` too), or `None`.
pub(super) fn gh_api(args: &[&str]) -> Option<&'static str> {
    let call = parse_api(args, GH_API_FLAGS);
    if let Some(rule) = call
        .operands
        .iter()
        .find_map(|endpoint| gh_endpoint(endpoint, &call))
    {
        return Some(rule);
    }
    if names_mutation(&call, GH_MUTATIONS) {
        return Some(GH_GRAPHQL);
    }
    hidden_query(&call).then_some(GH_FILE_QUERY)
}

/// The rule broken by the REST `endpoint` of `call`, or `None`.
fn gh_endpoint(endpoint: &str, call: &ApiCall<'_>) -> Option<&'static str> {
    let path: Vec<&str> = segments(endpoint).collect();
    let writes = call.writes();
    if writes && path.last() == Some(&"merges") {
        return Some(GH_API_MERGE);
    }
    if writes && renames_or_moves_branch(&path, call) {
        return Some(GH_API_BRANCH);
    }
    if let Some(at) = path.iter().rposition(|segment| *segment == "pulls") {
        return gh_pull(path.get(at + 1..).unwrap_or_default(), endpoint, call);
    }
    let at = path.iter().rposition(|segment| *segment == "issues")?;
    let one = path.len() == at + 2;
    (one && writes && sets_state_or_hides(endpoint, call)).then_some(GH_API_PULL)
}

/// The rule broken by `call` on the path `rest` after `pulls`: a pull
/// request's number (or a variable holding it), `comments`, and what follows.
fn gh_pull(rest: &[&str], endpoint: &str, call: &ApiCall<'_>) -> Option<&'static str> {
    let writes = call.writes();
    match rest {
        [_, "merge", ..] => Some(GH_API_MERGE),
        ["comments", _, ..] | [_, "reviews" | "comments", ..] => writes.then_some(GH_API_REVIEW),
        [number] if *number != "comments" => {
            (writes && sets_state_or_hides(endpoint, call)).then_some(GH_API_PULL)
        }
        _ => None,
    }
}

/// Whether `call` on `endpoint` sets a `state`, as a field or in the query
/// string, or reads what it sends from a file.
fn sets_state_or_hides(endpoint: &str, call: &ApiCall<'_>) -> bool {
    let is_state = |field: &str| field.starts_with("state=");
    call.from_file
        || call.fields.iter().any(|field| is_state(field))
        || split_outside(endpoint, &['?'])
            .iter()
            .skip(1)
            .any(|query| query.split('&').any(is_state))
}

/// Whether a write to `path` deletes, renames or force-moves a branch: a
/// `DELETE` of a ref, an update of one that forces or comes from a file, or a
/// branch rename. A tag is no branch, and a call whose path names no ref
/// creates one.
fn renames_or_moves_branch(path: &[&str], call: &ApiCall<'_>) -> bool {
    if path.contains(&"branches") && path.last() == Some(&"rename") {
        return true;
    }
    let Some(at) = path.windows(2).position(|pair| pair == ["git", "refs"]) else {
        return false;
    };
    let reference = path.get(at + 2..).unwrap_or_default();
    if reference.first() == Some(&"tags") {
        return false;
    }
    let forced = call
        .fields
        .iter()
        .any(|field| field.starts_with("force=") && *field != "force=false");
    call.deletes() || forced || (call.from_file && !reference.is_empty())
}

/// Whether a `query` field of `call` names one of `mutations` as a whole word
/// of its code.
fn names_mutation(call: &ApiCall<'_>, mutations: &[&str]) -> bool {
    call.fields
        .iter()
        .filter_map(|field| field.strip_prefix("query="))
        .map(graphql_code)
        .any(|code| {
            code.split(|letter: char| !(letter.is_alphanumeric() || letter == '_'))
                .any(|word| mutations.contains(&word))
        })
}

/// The GraphQL `query` with each of its strings and comments blanked: a
/// mutation's name in one is no field. A comment is read as one before a quote
/// in it could open a string. A length that splits a character leaves the rest
/// unblanked, so that a mutation in it is still refused. A shell's `${…}` is kept as it is: its `#` opens
/// no comment.
fn graphql_code(query: &str) -> String {
    let mut code = String::with_capacity(query.len());
    let mut rest = query;
    while let Some(first) = rest.chars().next() {
        let (read, blank) = match first {
            '#' => (rest.find(['\n', '\r']).unwrap_or(rest.len()), true),
            '"' => (string_length(rest), true),
            '$' if rest.starts_with("${") => {
                (rest.find('}').map_or(rest.len(), |at| at + 1), false)
            }
            _ => (first.len_utf8(), false),
        };
        let Some((head, tail)) = rest.split_at_checked(read) else {
            code.push_str(rest);
            break;
        };
        code.push_str(if blank { " " } else { head });
        rest = tail;
    }
    code
}

/// The length in bytes of the GraphQL string that opens `text`, its quotes
/// included: a block string (`"""`) or a plain one, `\` escaping the next
/// character. All of `text` when it never closes, which no server runs.
fn string_length(text: &str) -> usize {
    let quote = if text.starts_with(r#"""""#) {
        r#"""""#
    } else {
        "\""
    };
    let mut letters = text.get(quote.len()..).unwrap_or_default().chars();
    loop {
        if let Some(after) = letters.as_str().strip_prefix(quote) {
            return text.len() - after.len();
        }
        match letters.next() {
            Some('\\') => {
                letters.next();
            }
            Some(_) => {}
            None => return text.len(),
        }
    }
}

/// Whether a GraphQL call hides its query from the line: a request body or the
/// query itself read from a file, or a query that starts with a variable or a
/// substitution, whose text the line doesn't hold. A variable of the query
/// read from a file hides no query.
fn hidden_query(call: &ApiCall<'_>) -> bool {
    let expands = |field: &&str| {
        field
            .strip_prefix("query=")
            .is_some_and(|query| query.trim_start().starts_with(['$', '`']))
    };
    call.operands.iter().any(|operand| is_graphql(operand))
        && (call.body || call.query_from_file || call.fields.iter().any(expands))
}

/// The rule `glab api` breaks with `args`, every word of the `glab` line but
/// its group, or `None`. Any word may be the endpoint of a secret: a flag's
/// value reads as one too.
pub(super) fn glab_api(args: &[&str]) -> Option<&'static str> {
    if args.iter().any(|word| secret_endpoint(word)) {
        return Some(GLAB_SECRET);
    }
    let call = parse_api(args, GLAB_API_FLAGS);
    let state_event = args.iter().any(|word| word.contains("state_event"));
    if let Some(rule) = call
        .operands
        .iter()
        .find_map(|endpoint| glab_endpoint(endpoint, &call, state_event))
    {
        return Some(rule);
    }
    if names_mutation(&call, GLAB_MUTATIONS) {
        return Some(GLAB_GRAPHQL);
    }
    hidden_query(&call).then_some(GLAB_FILE_BODY)
}

/// The rule broken by the REST `endpoint` of `call`; `state_event` says
/// whether any word of the line sets one.
fn glab_endpoint(endpoint: &str, call: &ApiCall<'_>, state_event: bool) -> Option<&'static str> {
    let writes = call.writes();
    let path: Vec<&str> = segments(endpoint).collect();
    if writes && path.contains(&"merge_trains") {
        return Some(GLAB_API);
    }
    let branches = path
        .windows(2)
        .any(|pair| matches!(pair, ["repository", "branches" | "merged_branches"]));
    if call.deletes() && branches {
        return Some(GLAB_BRANCH);
    }
    match merge_request_part(endpoint)? {
        part if GLAB_MR_ACTIONS.contains(&part) => Some(GLAB_API),
        part if writes && GLAB_MR_THREADS.contains(&part) => Some(GLAB_API),
        "" if call.deletes() || (writes && state_event) => Some(GLAB_API),
        "" if writes && call.from_file => Some(GLAB_FILE_BODY),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GH_API_BRANCH, GH_API_MERGE, GH_API_PULL, GH_API_REVIEW, GH_FILE_QUERY, GH_GRAPHQL,
        GLAB_API, GLAB_BRANCH, GLAB_GRAPHQL,
    };
    use crate::shell::afk_denial;

    #[test]
    fn a_refusal_says_what_the_call_does() {
        let cases = [
            ("gh api repos/o/r/merges -f base=a", GH_API_MERGE),
            ("gh api repos/o/r/issues/7 -f state=closed", GH_API_PULL),
            (
                "gh api repos/o/r/pulls/7/reviews -f event=APPROVE",
                GH_API_REVIEW,
            ),
            ("gh api -X DELETE repos/o/r/git/refs/heads/x", GH_API_BRANCH),
            (
                "gh api graphql -f query='mutation { closePullRequest }'",
                GH_GRAPHQL,
            ),
            ("gh api graphql -F query=@m.graphql", GH_FILE_QUERY),
            ("glab api -X DELETE projects/1/merge_requests/7", GLAB_API),
            (
                "glab api -X DELETE projects/1/repository/branches/x",
                GLAB_BRANCH,
            ),
            (
                "glab api graphql -f query='mutation { branchDelete }'",
                GLAB_GRAPHQL,
            ),
        ];
        for (command, message) in cases {
            let denial = afk_denial(command).map(|denial| denial.message);
            assert_eq!(denial.as_deref(), Some(message), "{command}");
        }
    }
}
