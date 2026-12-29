//! `ensemblr changes|diff|comment|pr` (phase 10, Builder B): thin, enough
//! for tests and the bench client. A merge without `--yes` prints the
//! preview and exits 2, sending nothing.

use std::fmt::Write as _;
use std::process::ExitCode;
use std::str::FromStr as _;

use clap::{Args, Subcommand, ValueEnum};
use ensemblr_client::{ChecksView, ChecksWant, Client, NewComment, ReviewView};
use ensemblr_core::RepoPath;
use ensemblr_core::review::anchor::{Placement, Side};
use ensemblr_core::review::closing::{ClosingFate, ClosingIssues, ClosingReason, MAX_CLOSING};
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_core::review::merge::{MergeMethod, MergeOutcome, MergePreview};
use ensemblr_core::review::patch::file_patch;
use ensemblr_core::review::{ChangedFile, CommentId, CommitId, DiffSource};

use crate::refs::WorkspaceRef;
use crate::render::visible;
use crate::{CliError, json, out, out_document};

/// Phase 10's commands, flattened into the top level.
#[derive(Debug, Subcommand)]
pub(crate) enum ReviewCommand {
    /// List a Workspace's changed files.
    Changes {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// Which changes.
        #[command(flatten)]
        source: Source,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show one file's diff.
    Diff {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// The file, relative to the worktree.
        path: String,
        /// Which changes.
        #[command(flatten)]
        source: Source,
        /// Print it as patch text.
        #[arg(long)]
        patch: bool,
    },
    /// Review comments.
    Comment {
        #[command(subcommand)]
        command: CommentCommand,
    },
    /// The Workspace's pull request.
    Pr {
        #[command(subcommand)]
        command: PrCommand,
    },
}

/// Which changes a listing or a diff shows; All changes by default.
#[derive(Debug, Args)]
pub(crate) struct Source {
    /// Only what isn't committed.
    #[arg(long, conflicts_with = "commit")]
    pub(crate) uncommitted: bool,
    /// One commit, against its first parent.
    #[arg(long, value_name = "COMMIT")]
    pub(crate) commit: Option<String>,
}

/// What to do with comments.
#[derive(Debug, Subcommand)]
pub(crate) enum CommentCommand {
    /// Comment on a file, or a line of it (`PATH:LINE`, 1-based).
    Add {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// The file, or `file:line`.
        at: String,
        /// What the comment says.
        text: String,
    },
    /// List the Workspace's comments.
    List {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Resolve comments.
    Resolve {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// The comments' ids.
        #[arg(required = true)]
        comments: Vec<String>,
    },
}

/// How a pull request merges.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Method {
    /// One squashed commit.
    Squash,
    /// A merge commit.
    Merge,
    /// Rebased onto the base.
    Rebase,
}

/// What to do with the pull request.
#[derive(Debug, Subcommand)]
pub(crate) enum PrCommand {
    /// Its state, checks and git status.
    Status {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// Print it as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Push the branch.
    Push {
        /// The Workspace.
        workspace: WorkspaceRef,
    },
    /// Merge it: without `--yes`, print what would happen and exit 2.
    Merge {
        /// The Workspace.
        workspace: WorkspaceRef,
        /// How.
        #[arg(long, value_enum)]
        method: Option<Method>,
        /// Merge despite failing or pending checks, where policy allows.
        #[arg(long)]
        admin: bool,
        /// Merge, rather than only show what would happen.
        #[arg(long)]
        yes: bool,
    },
}

/// Runs `command`.
pub(crate) async fn review(client: &Client, command: ReviewCommand) -> Result<ExitCode, CliError> {
    match command {
        ReviewCommand::Changes {
            workspace,
            source,
            json,
        } => changes(client, &workspace, &source, json).await?,
        ReviewCommand::Diff {
            workspace,
            path,
            source,
            patch,
        } => diff(client, &workspace, &path, &source, patch).await?,
        ReviewCommand::Comment { command } => comment(client, command).await?,
        ReviewCommand::Pr { command } => return pr(client, command).await,
    }
    Ok(ExitCode::SUCCESS)
}

impl Source {
    fn source(&self) -> Result<DiffSource, CliError> {
        if self.uncommitted {
            return Ok(DiffSource::Uncommitted);
        }
        match &self.commit {
            None => Ok(DiffSource::AllChanges),
            Some(commit) => CommitId::from_str(commit)
                .map(|commit| DiffSource::Commit { commit })
                .map_err(|_| CliError::Usage(format!("{commit} isn't a full commit id"))),
        }
    }
}

fn repo_path(path: &str) -> Result<RepoPath, CliError> {
    RepoPath::parse(path).map_err(|problem| CliError::Usage(format!("{path}: {problem}")))
}

async fn changes(
    client: &Client,
    workspace: &WorkspaceRef,
    source: &Source,
    as_json: bool,
) -> Result<(), CliError> {
    let workspace = workspace.resolve(client).await?;
    let feed = client
        .subscribe_changes(workspace, source.source()?)
        .await?;
    let list = feed.start();
    if as_json {
        return out(&json::pretty(list)?);
    }
    let mut text = String::new();
    for file in &list.files {
        let _infallible = writeln!(text, "{}", file_line(file));
    }
    out(&text)
}

/// Returns the `changes` line for `file`: its status, path and line counts.
fn file_line(file: &ChangedFile) -> String {
    let lowered = format!("{:?}", file.status).to_lowercase();
    let status = lowered.split_whitespace().next().unwrap_or_default();
    let path = visible(file.path.as_str());
    match &file.lines {
        Some(lines) => format!("{status:<10} {path}  +{} -{}", lines.added, lines.removed),
        None if file.binary => format!("{status:<10} {path}  binary"),
        None => format!("{status:<10} {path}"),
    }
}

async fn diff(
    client: &Client,
    workspace: &WorkspaceRef,
    path: &str,
    source: &Source,
    as_patch: bool,
) -> Result<(), CliError> {
    let workspace = workspace.resolve(client).await?;
    let (path, source) = (repo_path(path)?, source.source()?);
    let diff = client
        .read_file_diff(workspace, source, path, Vec::new())
        .await?;
    if !as_patch {
        return out(&json::pretty(&diff)?);
    }
    if diff.old.binary || diff.new.binary {
        return Err(CliError::Usage(format!(
            "{}: a binary file has no text patch; `git diff --binary` writes one",
            visible(diff.path.as_str())
        )));
    }
    if diff.old.truncated || diff.new.truncated {
        return Err(CliError::Usage(format!(
            "{}: the file is too big for a full patch",
            visible(diff.path.as_str())
        )));
    }
    // The daemon sends text decoded lossily: a side that wasn't UTF-8 holds
    // U+FFFD where its bytes were, and a patch of it wouldn't apply.
    if diff.texts.iter().any(|text| text.text.contains('\u{FFFD}')) {
        return Err(CliError::Usage(format!(
            "{}: the file isn't UTF-8 text; `git diff` writes its patch",
            visible(diff.path.as_str())
        )));
    }
    let text_of = |hash: Option<&ensemblr_core::review::ContentHash>| {
        hash.and_then(|hash| diff.texts.iter().find(|text| &text.hash == hash))
            .map_or("", |text| text.text.as_str())
    };
    let rendered = file_patch(
        &diff.path,
        &diff.status,
        &diff.hunks,
        (
            text_of(diff.key.old.as_ref()),
            text_of(diff.key.new.as_ref()),
        ),
        usize::MAX,
    );
    out_document(&rendered.text)
}

async fn comment(client: &Client, command: CommentCommand) -> Result<(), CliError> {
    match command {
        CommentCommand::Add {
            workspace,
            at,
            text,
        } => {
            let (path, line) = at_line(&at)?;
            let workspace = workspace.resolve(client).await?;
            let new = NewComment {
                path,
                line,
                side: Side::New,
                body: text,
            };
            let ids = client.add_comments(workspace, vec![new]).await?;
            let ids: Vec<String> = ids.iter().map(|id| format!("{id}\n")).collect();
            out(&ids.concat())
        }
        CommentCommand::List { workspace, json } => {
            let workspace = workspace.resolve(client).await?;
            let feed = client.subscribe_review(workspace).await?;
            let view: &ReviewView = feed.start();
            if json {
                return out(&json::pretty(view)?);
            }
            out(&comment_lines(view))
        }
        CommentCommand::Resolve {
            workspace,
            comments,
        } => {
            let ids = comments
                .iter()
                .map(|id| {
                    CommentId::from_str(id)
                        .map_err(|_| CliError::Usage(format!("{id} isn't a comment's id")))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let workspace = workspace.resolve(client).await?;
            let resolved = client.set_resolved(workspace, ids, true).await?;
            let mut text = String::new();
            for id in &resolved.changed {
                let _infallible = writeln!(text, "resolved {id}");
            }
            for id in &resolved.not_found {
                let _infallible = writeln!(text, "not found {id}");
            }
            out(&text)
        }
    }
}

/// `PATH` or `PATH:LINE`, the line 1-based.
fn at_line(at: &str) -> Result<(RepoPath, Option<u32>), CliError> {
    if let Some((path, line)) = at.rsplit_once(':')
        && !line.is_empty()
        && line.bytes().all(|byte| byte.is_ascii_digit())
    {
        let line: u32 = line
            .parse()
            .ok()
            .filter(|line| *line > 0)
            .ok_or_else(|| CliError::Usage(format!("{at}: lines count from 1")))?;
        return Ok((repo_path(path)?, Some(line - 1)));
    }
    Ok((repo_path(at)?, None))
}

fn comment_lines(view: &ReviewView) -> String {
    let mut text = String::new();
    for comment in &view.comments {
        let path = visible(comment.comment.path.as_str());
        let place = match comment.placement {
            Placement::At { line } => format!("{path}:{}", line + 1),
            Placement::File => path,
            Placement::Outdated => format!("{path} (outdated)"),
        };
        let author = match &comment.comment.author {
            CommentAuthor::User => "you".to_owned(),
            CommentAuthor::Agent { session } => format!("agent {session}"),
            CommentAuthor::Github { login, .. } => format!("@{}", visible(login)),
        };
        let status = if comment.comment.resolved.is_some() {
            " resolved"
        } else {
            ""
        };
        let body = visible(comment.comment.body.lines().next().unwrap_or_default());
        let _infallible = writeln!(
            text,
            "{}  {place}  {author}{status}: {body}",
            comment.comment.id
        );
    }
    for todo in &view.todos {
        let mark = if todo.done { 'x' } else { ' ' };
        let _infallible = writeln!(text, "[{mark}] {}", visible(&todo.text));
    }
    text
}

async fn pr(client: &Client, command: PrCommand) -> Result<ExitCode, CliError> {
    match command {
        PrCommand::Status { workspace, json } => {
            let workspace = workspace.resolve(client).await?;
            // The view says why a refresh failed; it is the answer either way.
            let _refreshed = client.refresh_pull_request(workspace).await;
            let feed = client
                .subscribe_checks(workspace, ChecksWant::default())
                .await?;
            let checks: &ChecksView = feed.start();
            if json {
                out(&json::pretty(checks)?)?;
            } else {
                out(&status_lines(checks))?;
            }
        }
        PrCommand::Push { workspace } => {
            let workspace = workspace.resolve(client).await?;
            let set_upstream = client.push(workspace).await?;
            out(if set_upstream {
                "Pushed, and set the upstream.\n"
            } else {
                "Pushed.\n"
            })?;
        }
        PrCommand::Merge {
            workspace,
            method,
            admin,
            yes,
        } => return merge(client, &workspace, method, admin, yes).await,
    }
    Ok(ExitCode::SUCCESS)
}

/// Formats `checks` as a readable forge status and returns the terminal text.
fn status_lines(checks: &ChecksView) -> String {
    let mut text = String::new();
    if !checks.github {
        text.push_str("The remote has no supported forge.\n");
    }
    match &checks.pr {
        Some(pr) => {
            let _infallible = writeln!(
                text,
                "#{} {:?}: {}\n{}",
                pr.pr.number,
                pr.state,
                visible(&pr.title),
                visible(pr.pr.url.as_str())
            );
            if let Some(pill) = checks.pill {
                let _infallible = writeln!(text, "pill: {pill:?}");
            }
            for check in &pr.checks {
                let _infallible = writeln!(
                    text,
                    "{:<10} {}",
                    format!("{:?}", check.state),
                    visible(&check.name)
                );
            }
        }
        None => text.push_str("No pull request or merge request.\n"),
    }
    let git = &checks.git;
    let _infallible = writeln!(
        text,
        "uncommitted {}, unpushed {}, ahead {}, behind {}, upstream {}",
        git.uncommitted,
        git.unpushed,
        git.ahead,
        git.behind,
        git.upstream.as_deref().unwrap_or("none")
    );
    if let Some(failure) = &checks.failure {
        let _infallible = writeln!(
            text,
            "couldn't refresh from the forge: {:?}",
            failure.problem
        );
    }
    text
}

/// Previews or merges `workspace` through `client`, using an explicit `method`
/// or the history-safe default. `admin` overrides checks and `yes` authorizes
/// the write; returns the CLI exit status or a client/output failure.
async fn merge(
    client: &Client,
    workspace: &WorkspaceRef,
    method: Option<Method>,
    admin: bool,
    yes: bool,
) -> Result<ExitCode, CliError> {
    let workspace = workspace.resolve(client).await?;
    let preview = client.preview_merge(workspace).await?;
    let explicit = method.is_some();
    let method = match method {
        Some(Method::Merge) => MergeMethod::Merge,
        Some(Method::Rebase) => MergeMethod::Rebase,
        None if preview.preserve_commits => MergeMethod::Merge,
        Some(Method::Squash) | None => MergeMethod::Squash,
    };
    if !yes {
        out(&format!("{}Method: {method:?}\n", preview_lines(&preview)))?;
        eprintln!("ensemblr: nothing merged; pass --yes to merge");
        return Ok(ExitCode::from(2));
    }
    if !explicit && preview.preserve_commits && !preview.methods.contains(&method) {
        eprintln!(
            "ensemblr: these commits must keep their IDs, but this repository forbids merge. Leave the decision to the user in the app."
        );
        return Ok(ExitCode::from(2));
    }
    let outcome = client
        .merge_pull_request(workspace, method, admin, preview.head)
        .await?;
    out(&merge_said(&outcome))?;
    Ok(ExitCode::SUCCESS)
}

/// What `ensemblr pr merge` prints of `outcome`: a line saying of an issue left
/// open for want of an account which tracker's, and one for each fate of the
/// further issues. Returns them.
fn merge_said(outcome: &MergeOutcome) -> String {
    match outcome {
        MergeOutcome::Merged {
            number,
            issue,
            unconnected,
            further,
            base,
            archived,
        } => {
            let mut said = format!(
                "Merged #{number}. Issue: {issue:?}{}. Base: {base:?}. {}\n",
                unconnected.map_or(String::new(), |tracker| format!(
                    " (no {tracker:?} account connected for it)"
                )),
                if *archived { "Archived." } else { "Kept." }
            );
            said.push_str(&further_lines(further, "Also closed"));
            said
        }
        MergeOutcome::Queued { number } => format!("#{number} is in the merge queue.\n"),
    }
}

/// Returns a line for each fate among `further`, the ones that close under
/// `closes`; why an issue stays open is named with it.
fn further_lines(further: &ClosingIssues, closes: &str) -> String {
    let stays = |reason: &str| format!("stays open ({reason})");
    let fates = [
        (ClosingFate::Completes, closes.to_owned()),
        (ClosingFate::AlreadyDone, "already done".to_owned()),
        (
            ClosingFate::OutOfScope,
            stays("not in the repository's Issue links"),
        ),
        (
            ClosingFate::OverLimit,
            stays(&format!("over the limit of {MAX_CLOSING}")),
        ),
        (ClosingFate::Ambiguous, stays("in more than one account")),
        (ClosingFate::NotFound, stays("not found")),
    ];
    let failed = further.failures().into_iter().map(|(reason, names)| {
        let said = stays(&format!("couldn't be read or closed{}", why(reason)));
        (said, names)
    });
    let lines = fates
        .into_iter()
        .map(|(fate, said)| (said, further.names(fate)))
        .chain(failed);
    let mut text = String::new();
    for (said, names) in lines {
        if !names.is_empty() {
            let names: Vec<String> = names.into_iter().map(visible).collect();
            let _infallible = writeln!(text, "{said}: {}", names.join(", "));
        }
    }
    if further.unnamed > 0 {
        let _infallible = writeln!(text, "stays open: {} more not named", further.unnamed);
    }
    text
}

/// Returns what follows "couldn't be read or closed" for `reason`.
fn why(reason: Option<ClosingReason>) -> &'static str {
    match reason {
        Some(ClosingReason::NotConnected) => ": no single connected account matches it",
        Some(ClosingReason::SignInAgain) => ": the account has to sign in again",
        Some(ClosingReason::Refused) => ": the tracker refused access",
        Some(ClosingReason::RateLimited) => ": the tracker is limiting requests",
        Some(ClosingReason::Unreachable) => ": the tracker couldn't be reached",
        Some(ClosingReason::Rejected) => ": the tracker didn't take the change",
        Some(ClosingReason::NoDoneState) => ": its tracker has no done state to move it to",
        Some(ClosingReason::TimedOut) => ": the merge ran out of time for it",
        Some(ClosingReason::Unknown) | None => "; see the daemon's log",
    }
}

/// Returns what `ensemblr pr merge` prints of `preview` before it asks for
/// `--yes`.
fn preview_lines(preview: &MergePreview) -> String {
    let mut text = format!(
        "#{} {}\n{} into {}\n",
        preview.pr.number,
        visible(&preview.title),
        visible(preview.pr.head.as_str()),
        visible(preview.pr.base.as_str())
    );
    for check in &preview.checks {
        let required = if check.required == Some(true) {
            " (required)"
        } else {
            ""
        };
        let _infallible = writeln!(
            text,
            "{:<10} {}{required}",
            format!("{:?}", check.state),
            visible(&check.name)
        );
    }
    let _infallible = writeln!(
        text,
        "unresolved comments {}, open todos {}, conflicts {}",
        preview.unresolved_comments,
        preview.open_todos,
        preview.conflicts.len()
    );
    for blocker in &preview.blockers {
        let _infallible = writeln!(text, "blocked: {blocker:?}");
    }
    let after = &preview.after;
    let _infallible = writeln!(
        text,
        "after: card to Done, issue {}, base {:?}, {}",
        after
            .issue
            .as_ref()
            .map_or_else(|| "none".to_owned(), |issue| visible(issue.url.as_str())),
        after.base_sync,
        if after.archive { "archived" } else { "kept" }
    );
    text.push_str(&further_lines(&after.further, "also closes"));
    text
}

#[cfg(test)]
mod tests {
    use super::{at_line, comment_lines, further_lines, merge_said};
    use ensemblr_client::ReviewView;
    use ensemblr_core::review::TodoId;
    use ensemblr_core::review::closing::{ClosingFate, ClosingIssue, ClosingIssues, ClosingReason};
    use ensemblr_core::review::merge::{
        IssueCloseOut, LocalBaseSync, MergeOutcome, UnconnectedTracker,
    };
    use ensemblr_core::review::todo::Todo;

    #[test]
    fn a_comment_goes_on_a_file_or_a_line_counted_from_one() {
        assert_eq!(
            at_line("src/lib.rs").unwrap(),
            (ensemblr_core::RepoPath::parse("src/lib.rs").unwrap(), None)
        );
        assert_eq!(at_line("src/lib.rs:12").unwrap().1, Some(11));
        assert_eq!(at_line("a:b.rs").unwrap().0.as_str(), "a:b.rs");
        assert!(at_line("src/lib.rs:0").is_err());
        assert!(at_line("../up.rs:3").is_err());
    }

    #[test]
    fn a_todo_from_the_daemon_prints_with_its_escape_made_visible() {
        let view = ReviewView {
            todos: vec![Todo {
                id: "00000000-0000-7000-8000-000000000001"
                    .parse::<TodoId>()
                    .unwrap(),
                text: "fix \u{1b}[31mred".to_owned(),
                done: false,
            }],
            ..ReviewView::default()
        };
        assert!(!comment_lines(&view).contains('\u{1b}'));
    }

    #[test]
    fn a_merge_names_each_of_25_further_issues_and_why_one_stays_open() {
        let issues = (1..=25)
            .map(|n| ClosingIssue {
                name: format!("PS-{n}"),
                url: None,
                fate: match n {
                    1 => ClosingFate::OutOfScope,
                    2 => ClosingFate::Failed,
                    _ => ClosingFate::Completes,
                },
                reason: None,
            })
            .collect();
        let further = ClosingIssues { issues, unnamed: 1 };

        let said = merge_said(&MergeOutcome::Merged {
            number: 7,
            issue: IssueCloseOut::Closed,
            unconnected: None,
            further: further.clone(),
            base: LocalBaseSync::UpToDate,
            archived: false,
        });
        let planned = further_lines(&further, "also closes");

        let closed: Vec<String> = (3..=25).map(|n| format!("PS-{n}")).collect();
        assert!(said.contains(&format!("Also closed: {}\n", closed.join(", "))));
        assert!(said.contains("stays open (not in the repository's Issue links): PS-1\n"));
        assert!(
            said.contains("stays open (couldn't be read or closed; see the daemon's log): PS-2\n")
        );
        assert!(said.contains("stays open: 1 more not named\n"));
        assert!(planned.starts_with("also closes: PS-3, "));
    }

    #[test]
    fn a_failed_further_issue_is_named_with_its_reason() {
        let issues = [
            ("PS-1", ClosingReason::Refused),
            ("PS-2", ClosingReason::TimedOut),
            ("PS-3", ClosingReason::Refused),
        ]
        .map(|(name, reason)| ClosingIssue {
            name: name.to_owned(),
            url: None,
            fate: ClosingFate::Failed,
            reason: Some(reason),
        });
        let further = ClosingIssues {
            issues: issues.into(),
            unnamed: 0,
        };

        assert_eq!(
            further_lines(&further, "also closes"),
            "stays open (couldn't be read or closed: the tracker refused access): PS-1, PS-3\n\
             stays open (couldn't be read or closed: the merge ran out of time for it): PS-2\n"
        );
    }

    #[test]
    fn a_merge_tells_an_unconnected_tracker_from_a_close_that_failed() {
        let said = |unconnected| {
            merge_said(&MergeOutcome::Merged {
                number: 7,
                issue: IssueCloseOut::Failed,
                unconnected,
                further: ClosingIssues::default(),
                base: LocalBaseSync::UpToDate,
                archived: false,
            })
        };

        assert_eq!(
            said(Some(UnconnectedTracker::Kaneo)),
            "Merged #7. Issue: Failed (no Kaneo account connected for it). Base: UpToDate. Kept.\n"
        );
        assert_eq!(
            said(None),
            "Merged #7. Issue: Failed. Base: UpToDate. Kept.\n"
        );
    }
}
