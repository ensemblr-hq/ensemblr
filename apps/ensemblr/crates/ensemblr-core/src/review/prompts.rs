//! The prompts the review actions send an agent: commit and push, create or
//! update the pull request, resolve conflicts, fix failing checks, and the
//! Review brief (Builder B). Each is worded fresh (ADR 0103), steered by
//! the repository's `[prompts]` text, and, when `coAuthorEnsemblr` is on,
//! asks for [`CO_AUTHOR_TRAILER`] on every commit. Phase 12's
//! `ensemblr_start_review` sends the same Review brief: the prompt is a
//! contract between processes (Ensemblr 0.2 ADR 0061).
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use super::comment::fenced;
use super::pr::{Check, PrRef};
use crate::forge::Forge;
use crate::settings::Prompts;
use crate::{BaseBranch, BranchName, RepoPath};

/// The trailer that credits Ensemblr as a commit's co-author.
pub const CO_AUTHOR_TRAILER: &str = "Co-authored-by: Ensemblr <howdy@ensemblr.dev>";

/// What to ask an agent to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PromptAction {
    /// Stage everything, commit as the repository does, push, and set the
    /// upstream if there is none.
    CommitAndPush,
    /// Commit what is outstanding, push, and `gh pr create` onto the base.
    CreatePr {
        /// A draft.
        draft: bool,
        /// The title the user wrote; empty: the agent writes one.
        title: String,
        /// The description the user wrote; empty: the agent writes one.
        body: String,
    },
    /// Push new work, then `gh pr edit` the title and description.
    UpdatePr {
        /// The title in the editor.
        title: String,
        /// The description in the editor.
        body: String,
        /// The user changed the title: it is authoritative.
        title_touched: bool,
        /// The user changed the description: it is authoritative.
        body_touched: bool,
        /// The branch was rebased: push with `--force-with-lease`.
        force_with_lease: bool,
    },
    /// Rebase onto the remote base, resolve each conflict keeping both
    /// intents, explain each, and push with `--force-with-lease`.
    ResolveConflicts {
        /// The files that conflict.
        files: Vec<RepoPath>,
    },
    /// Fix what made these checks fail.
    FixErrors {
        /// The failing checks, with their links.
        failing: Vec<Check>,
    },
    /// Review the Workspace's changes, deferring to the repository's own
    /// review skill.
    Review,
}

/// Another repository's pull or merge request whose commits a branch still
/// carries, which have to keep their ids (ADR 0272).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    /// The original request number and page, absent for locally inferred history.
    pub original: Option<(u64, String)>,
    /// `owner/name` of its head's repository; `None` when it can't be named.
    pub repository: Option<String>,
}

impl Carried {
    /// Where the commits come from, as a prompt names it.
    #[must_use]
    pub fn source(&self) -> String {
        self.repository.as_ref().map_or_else(
            || "another repository".to_owned(),
            |name| format!("`{name}`"),
        )
    }
}

/// What a prompt is written for.
#[derive(Debug, Clone, Copy)]
pub struct BriefContext<'a> {
    /// The `[prompts]` text, the user's own over the repository's (phase 15).
    pub prompts: &'a Prompts,
    /// `coAuthorEnsemblr` is on.
    pub co_author: bool,
    /// The Workspace's Owned branch.
    pub branch: &'a BranchName,
    /// Its Base branch.
    pub base: Option<&'a BaseBranch>,
    /// The remote it pushes to.
    pub remote: &'a str,
    /// The remote's repository, if known: GitHub `owner/name` or a GitLab web URL.
    pub repository: Option<&'a str>,
    /// Its pull request, if it has one.
    pub pr: Option<&'a PrRef>,
    /// The other repository's request whose commits the branch carries.
    pub carried: Option<&'a Carried>,
}

/// The prompt for `action`: what to do, then what the repository's
/// `[prompts]` asks for it, then the co-author trailer for an action that
/// commits.
#[must_use]
pub fn compose(action: &PromptAction, context: &BriefContext<'_>) -> String {
    compose_for_forge(action, context, Forge::Github)
}

/// Composes `action` for `context` on `forge`, retaining repository steering and attribution.
#[must_use]
pub fn compose_for_forge(
    action: &PromptAction,
    context: &BriefContext<'_>,
    forge: Forge,
) -> String {
    let (mut prompt, steer, commits) = match action {
        PromptAction::CommitAndPush => (commit_and_push(context), None, true),
        PromptAction::CreatePr { draft, title, body } => (
            if forge == Forge::Gitlab {
                gitlab_create(context, *draft, title, body)
            } else {
                create_pr(context, *draft, title, body)
            },
            context.prompts.create_pr.as_deref(),
            true,
        ),
        PromptAction::UpdatePr {
            title,
            body,
            title_touched,
            body_touched,
            force_with_lease,
        } => (
            if forge == Forge::Gitlab {
                gitlab_update(
                    context,
                    (title, *title_touched),
                    (body, *body_touched),
                    *force_with_lease,
                )
            } else {
                update_pr(
                    context,
                    (title, *title_touched),
                    (body, *body_touched),
                    *force_with_lease,
                )
            },
            context.prompts.create_pr.as_deref(),
            true,
        ),
        PromptAction::ResolveConflicts { files } => (
            resolve_conflicts(context, files),
            context.prompts.resolve_conflicts.as_deref(),
            true,
        ),
        PromptAction::FixErrors { failing } => (
            if forge == Forge::Gitlab {
                gitlab_errors(context, failing)
            } else {
                fix_errors(context, failing)
            },
            context.prompts.fix_errors.as_deref(),
            true,
        ),
        PromptAction::Review => (
            review(context),
            context.prompts.code_review.as_deref(),
            false,
        ),
    };
    if let (PromptAction::CreatePr { .. }, Some((number, url))) = (
        action,
        context
            .carried
            .and_then(|carried| carried.original.as_ref()),
    ) {
        let mark = if forge == Forge::Gitlab { '!' } else { '#' };
        let _infallible = write!(
            prompt,
            "\n\nIt takes the place of {mark}{} ({}). Say so in the description, and that it \
             should be merged with a merge commit.",
            number, url
        );
    }
    if let Some(steer) = steer.map(str::trim).filter(|steer| !steer.is_empty()) {
        prompt.push_str("\n\nThis repository's own instructions for this:\n\n");
        prompt.push_str(steer);
    }
    if commits && context.co_author {
        prompt.push_str(
            "\n\nEnd every commit message with this trailer, on its own line after a blank line:\n\n",
        );
        prompt.push_str(CO_AUTHOR_TRAILER);
    }
    prompt
}

/// The base as the remote names it, for `--base` and `git rebase`.
fn base(context: &BriefContext<'_>) -> Option<String> {
    context
        .pr
        .map(|pr| pr.base.as_str().to_owned())
        .or_else(|| {
            context
                .base
                .map(|base| base.bare(context.remote).to_owned())
        })
}

fn commit_and_push(context: &BriefContext<'_>) -> String {
    let BriefContext { branch, remote, .. } = context;
    format!(
        "Stage every change in this worktree, tracked and untracked, and commit it. Write the \
         message the way this repository's history does. Then push `{branch}` to `{remote}`. \
         If the branch has no upstream yet, push with \
         `git push --set-upstream {remote} HEAD:{branch}`."
    )
}

/// Returns the command-line repository flag for a shell-safe GitHub slug in `context`.
fn repository_flag(context: &BriefContext<'_>) -> String {
    context
        .repository
        .filter(|slug| {
            !slug.starts_with('-')
                && slug
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_./".contains(&byte))
        })
        .map_or_else(String::new, |slug| format!(" --repo {slug}"))
}

/// Returns the PR selector and lookup instruction for `context`. An explicit
/// `repository` needs a selector, and GitHub CLI treats a bare numeric branch
/// as a pull request number.
fn pull_request_target(context: &BriefContext<'_>, repository: &str) -> (String, String) {
    if let Some(pr) = context.pr {
        return (format!(" {}", pr.number), String::new());
    }
    if repository.is_empty() {
        return (String::new(), String::new());
    }
    let branch = context.branch.as_str().replace('\'', "'\\''");
    let lookup = format!(
        " Use `gh pr list --head '{branch}'{repository} --json number,isCrossRepository` to find \
         the pull request from this repository's own branch and substitute its number for \
         `PR_NUMBER`."
    );
    (" PR_NUMBER".to_owned(), lookup)
}

/// Writes the create prompt for `context`, with the requested `draft` state,
/// `title`, and `body`.
fn create_pr(context: &BriefContext<'_>, draft: bool, title: &str, body: &str) -> String {
    let BriefContext { branch, remote, .. } = context;
    let base = base(context);
    let onto = base.as_deref().map_or_else(
        || "the repository's default branch".to_owned(),
        |base| format!("`{base}`"),
    );
    let flags = match (&base, draft) {
        (Some(base), true) => format!(" --base {base} --draft"),
        (Some(base), false) => format!(" --base {base}"),
        (None, true) => " --draft".to_owned(),
        (None, false) => String::new(),
    };
    let kind = if draft {
        "a draft pull request"
    } else {
        "a pull request"
    };
    let repository = repository_flag(context);
    let mut prompt = format!(
        "Commit anything not committed yet, the message written the way this repository's \
         history does, and push `{branch}` to `{remote}`, setting its upstream if it has \
         none. Then open {kind} onto {onto} with `gh pr create{flags}{repository}`."
    );
    prompt.push_str(&authoritative(
        "title",
        title,
        "Write a title that says what the change does.",
    ));
    prompt.push_str(&authoritative(
        "description",
        body,
        "Write a description: what changed, why, and how you checked it.",
    ));
    prompt
}

/// The user's `text` for `field`, to use exactly; `otherwise` when they
/// wrote none.
fn authoritative(field: &str, text: &str, otherwise: &str) -> String {
    if text.trim().is_empty() {
        format!("\n\n{otherwise}")
    } else {
        format!(
            "\n\nUse this {field}, exactly as written:\n\n{}",
            fenced(text)
        )
    }
}

/// Writes the update prompt for `context` with the title and body and their
/// edit flags, using a force push with lease when `force_with_lease` is set.
fn update_pr(
    context: &BriefContext<'_>,
    (title, title_touched): (&str, bool),
    (body, body_touched): (&str, bool),
    force_with_lease: bool,
) -> String {
    let BriefContext { branch, remote, .. } = context;
    let push = if force_with_lease {
        format!(
            "push `{branch}` to `{remote}` with `git push --force-with-lease`, since the branch \
             was rebased"
        )
    } else {
        format!("push `{branch}` to `{remote}`")
    };
    let which = context.pr.map_or_else(
        || "the branch's pull request".to_owned(),
        |pr| format!("pull request #{}", pr.number),
    );
    let repository = repository_flag(context);
    let (selector, lookup) = pull_request_target(context, &repository);
    let mut prompt = format!(
        "Commit anything not committed yet, the message written the way this repository's \
         history does, and {push}. Then update the title and description of {which} with \
         `gh pr edit{selector}{repository}`.{lookup}"
    );
    for (field, text, touched) in [
        ("title", title, title_touched),
        ("description", body, body_touched),
    ] {
        let fits = format!("Write a {field} that fits the change.");
        let part = if touched || text.trim().is_empty() {
            authoritative(field, text, &fits)
        } else {
            format!(
                "\n\nThe {field} is this now. Keep it, or rewrite it to fit the change as it \
                 stands:\n\n{}",
                fenced(text)
            )
        };
        prompt.push_str(&part);
    }
    prompt
}

fn resolve_conflicts(context: &BriefContext<'_>, files: &[RepoPath]) -> String {
    let BriefContext { branch, remote, .. } = context;
    let onto = base(context).map_or_else(
        || format!("`{remote}`'s default branch"),
        |base| format!("`{remote}/{base}`"),
    );
    let (how, why, push) = match context.carried {
        Some(carried) => (
            format!("merge {onto} into `{branch}`"),
            format!(
                " Don't rebase or squash: its commits come from {} and have to keep their ids, \
                 or the next sync meets the same conflicts.",
                carried.source()
            ),
            "without force",
        ),
        None => (
            format!("rebase `{branch}` onto {onto}"),
            String::new(),
            "with `git push --force-with-lease`",
        ),
    };
    let mut prompt = format!(
        "`{branch}` conflicts with {onto}. Fetch `{remote}`, {how}, and resolve each conflict so \
         that what both sides meant to do still happens.{why} Say how you resolved each one. \
         Check that it still builds and its tests pass, then push {push}."
    );
    if !files.is_empty() {
        prompt.push_str("\n\nThe files that conflict:\n");
        for file in files {
            let _infallible = write!(prompt, "\n- `{file}`");
        }
    }
    prompt
}

/// Writes the prompt to fix `failing` checks in `context`'s repository.
fn fix_errors(context: &BriefContext<'_>, failing: &[Check]) -> String {
    let repository = repository_flag(context);
    let (selector, lookup) = if repository.is_empty() {
        (String::new(), String::new())
    } else {
        pull_request_target(context, &repository)
    };
    let mut prompt = format!(
        "These checks failed on this branch's pull request. Find out why each one failed \
         (`gh pr checks{selector}{repository}`, and `gh run view --log-failed{repository}` for a \
         GitHub Actions run), fix the cause, then commit and push.{lookup}"
    );
    if !failing.is_empty() {
        prompt.push('\n');
        for check in failing {
            let _infallible = match &check.link {
                Some(link) => write!(prompt, "\n- {}: {link}", check.name),
                None => write!(prompt, "\n- {}", check.name),
            };
        }
    }
    prompt
}

fn review(context: &BriefContext<'_>) -> String {
    let BriefContext { branch, .. } = context;
    let against = base(context).map_or_else(
        || "the branch it will merge into".to_owned(),
        |base| format!("`{base}`"),
    );
    format!(
        "Review the changes on `{branch}` against {against}, as the reviewer who has to \
         approve them. If this repository has its own review skill, command or instructions, \
         follow them first. Look for bugs, missing tests, and code that doesn't fit how the \
         repository already does things. Report what you find, the most important first, and \
         change nothing."
    )
}

/// Quotes `value` as one POSIX shell argument and returns the quoted text.
fn shell_argument(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Returns the explicit repository argument from `context`, or an empty string.
fn gitlab_repository(context: &BriefContext<'_>) -> String {
    context
        .repository
        .map_or_else(String::new, |repo| format!(" -R {}", shell_argument(repo)))
}

/// Returns the merge request selector and branch lookup instructions for `context`.
fn gitlab_target(context: &BriefContext<'_>) -> (String, String) {
    context.pr.map_or_else(
        || ("MR_IID".to_owned(), format!(
            " Find the iid with `glab mr list --source-branch {}{} --output json`; select the request from this project's own source branch, excluding forks.",
            shell_argument(context.branch.as_str()), gitlab_repository(context))),
        |pr| (pr.number.to_string(), String::new()),
    )
}

/// Writes the GitLab create prompt for `context`, `draft`, `title` and `body`.
fn gitlab_create(context: &BriefContext<'_>, draft: bool, title: &str, body: &str) -> String {
    let target = base(context).map_or_else(String::new, |base| {
        format!(" --target-branch {}", shell_argument(&base))
    });
    let draft = if draft { " --draft" } else { "" };
    let mut prompt = format!(
        "{} Then open a merge request with `glab mr create --source-branch {}{target} --title TITLE --description DESCRIPTION --yes{draft}{}`. Supply the title and description as shell-quoted arguments.",
        commit_and_push(context),
        shell_argument(context.branch.as_str()),
        gitlab_repository(context)
    );
    prompt.push_str(&authoritative(
        "title",
        title,
        "Write a title that says what the change does.",
    ));
    prompt.push_str(&authoritative(
        "description",
        body,
        "Write a description: what changed, why, and how you checked it.",
    ));
    prompt
}

/// Writes the GitLab update prompt from `context`, title/body edits and the force-push flag.
fn gitlab_update(
    context: &BriefContext<'_>,
    title: (&str, bool),
    body: (&str, bool),
    force: bool,
) -> String {
    let (selector, lookup) = gitlab_target(context);
    let push = if force {
        " Commit outstanding changes and push with `git push --force-with-lease`, since the branch was rebased.".to_owned()
    } else {
        commit_and_push(context)
    };
    let mut prompt = format!(
        "{push}{lookup} Update the merge request with `glab mr update {selector}{} --title TITLE --description DESCRIPTION --yes`. Supply shell-quoted title and description arguments.",
        gitlab_repository(context)
    );
    for (field, (text, touched)) in [("title", title), ("description", body)] {
        if touched || text.trim().is_empty() {
            prompt.push_str(&authoritative(
                field,
                text,
                &format!("Write a {field} that fits the change."),
            ));
        } else {
            let _infallible = write!(
                prompt,
                "\n\nThe {field} is this now. Keep it, or rewrite it to fit the change:\n\n{}",
                fenced(text)
            );
        }
    }
    prompt
}

/// Writes the GitLab diagnosis prompt for `failing` checks in `context`.
fn gitlab_errors(context: &BriefContext<'_>, failing: &[Check]) -> String {
    let (selector, lookup) = gitlab_target(context);
    let mut prompt = format!(
        "These checks failed on this branch's merge request.{lookup} Read `glab ci get --merge-request {selector}{} --with-job-details --output json`, then `glab ci trace JOB_ID` in the pipeline's project. Fix each cause, then commit and push.",
        gitlab_repository(context)
    );
    for check in failing {
        let _infallible = write!(
            prompt,
            "\n- {}{}",
            check.name,
            check
                .link
                .as_ref()
                .map_or_else(String::new, |link| format!(": {link}"))
        );
    }
    prompt
}

#[cfg(test)]
mod tests;
