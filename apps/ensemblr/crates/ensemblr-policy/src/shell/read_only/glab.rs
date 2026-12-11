//! The read-only reader of `glab`, GitLab's CLI, checked against 1.133.
//!
//! It passes what only reads a merge request, an issue, a pipeline, a
//! project or a release, and `glab api` with GET. Everything else is
//! refused by default, among it what looks like a read and isn't:
//!
//! - `ci view`: an interactive view that can run, retry and cancel jobs;
//! - `mr checkout`: it switches the worktree's branch;
//! - `variable *` and `config get`: CI/CD variables and the stored token;
//! - `auth status -t|--show-token`, `ci get --with-variables`: they print
//!   a token or the pipeline's variables.
//!
//! `glab api`'s value-taking flags are `-F/--field`, `--form`,
//! `-H/--header`, `--hostname`, `--input`, `-X/--method`, `--output`,
//! `--placeholder` and `-f/--raw-field` (`glab_words`).

use super::super::Denial;
use super::super::glab_words::{ApiCall, is_graphql, parse_api, secret_endpoint, shows_token};
use super::super::lex::Word;
use super::super::words::long_match;
use super::opaque;
use super::tools::first_operand;

/// What `ci`, `pipe` and `pipeline` (the deprecated names still work) read.
const CI_READS: &[&str] = &["list", "status", "get", "trace"];

/// `glab`'s reading subcommands, by group; `show` and `ls` are aliases of
/// `view` and `list`.
const GLAB_READS: &[(&str, &[&str])] = &[
    ("mr", &["view", "show", "list", "ls", "diff", "approvers"]),
    ("issue", &["view", "show", "list", "ls"]),
    ("ci", CI_READS),
    ("pipe", CI_READS),
    ("pipeline", CI_READS),
    ("repo", &["view"]),
    ("release", &["view", "show", "list", "ls"]),
    ("auth", &["status"]),
];

/// What a refusal of an unknown subcommand lists.
const READS: &str = "`mr view|list|diff|approvers`, `issue view|list`, `ci list|status|get|trace`, \
                     `repo view`, `release view|list`, `auth status`, `version` and `api` with GET";

/// `glab mr view|list|diff|approvers`, `issue view|list`, `ci
/// list|status|get|trace`, `repo view`, `release view|list`, `auth status`
/// (without its token), `version` and `api` with GET.
///
/// # Arguments
///
/// * `args` - The words after `glab`.
///
/// # Errors
///
/// The [`Denial`] naming what makes the line more than a read.
pub(super) fn glab(args: &[Word]) -> Result<(), Denial> {
    opaque("glab", args)?;
    let Some((group, rest)) = first_operand("glab", args)? else {
        return Ok(());
    };
    let group = group.text.as_str();
    match group {
        "api" => return api(rest),
        "version" => return Ok(()),
        _ => {}
    }
    let sub = first_operand("glab", rest)?.map_or("", |(sub, _)| sub.text.as_str());
    let reads = GLAB_READS
        .iter()
        .any(|(name, subs)| *name == group && subs.contains(&sub));
    if !reads {
        return Err(Denial::new(format!(
            "`glab {group} {sub}` isn't one of `glab`'s reads: {READS}."
        )));
    }
    let words: Vec<&str> = rest.iter().map(|word| word.text.as_str()).collect();
    if group == "auth" && shows_token(&words) {
        return Err(Denial::new(
            "`glab auth status --show-token` prints the user's token.",
        ));
    }
    if sub == "get" && prints_variables(&words) {
        return Err(Denial::new(
            "`glab ci get --with-variables` prints the pipeline's variables, which can be secrets.",
        ));
    }
    Ok(())
}

/// Whether `args` hold `--with-variables`, abbreviated or whole.
fn prints_variables(args: &[&str]) -> bool {
    args.iter().any(|word| {
        word.strip_prefix("--").is_some_and(|long| {
            long_match(
                &["--with-variables"],
                long.split('=').next().unwrap_or(long),
            )
            .is_some()
        })
    })
}

/// `glab api` with GET: no body, no method but GET, no field unless the
/// method is GET (they become query parameters; not on GraphQL), and no
/// endpoint that returns a secret.
fn api(args: &[Word]) -> Result<(), Denial> {
    let words: Vec<&str> = args.iter().map(|word| word.text.as_str()).collect();
    let call = parse_api(&words);
    refuse_write(&call)?;
    if call.fields && call.operands.iter().any(|operand| is_graphql(operand)) {
        return Err(Denial::new(
            "`glab api graphql` with a field sends a query that can mutate; only a REST GET reads.",
        ));
    }
    match call
        .operands
        .iter()
        .find(|operand| secret_endpoint(operand))
    {
        Some(endpoint) => Err(Denial::new(format!(
            "`glab api {endpoint}` returns CI/CD variables or tokens, which are secrets."
        ))),
        None => Ok(()),
    }
}

/// Refuses a `glab api` call that sends a body, uses a method but GET, or
/// has fields and no `--method GET`.
fn refuse_write(call: &ApiCall<'_>) -> Result<(), Denial> {
    if call.body {
        return Err(Denial::new(
            "`glab api --input` and `--form` send a body, which makes the call a write.",
        ));
    }
    if let Some(method) = call.other_method() {
        return Err(Denial::new(format!(
            "`glab api --method {method}` writes; only GET reads."
        )));
    }
    if call.writes() {
        return Err(Denial::new(
            "`glab api` with a field sends it as a POST; add `--method GET` to send it as a query \
             parameter.",
        ));
    }
    Ok(())
}
