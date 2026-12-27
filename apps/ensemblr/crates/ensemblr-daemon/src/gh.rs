//! `gh`, through `spawn::command`: `repo clone`, `pr view`, `pr list`,
//! `issue view`, `issue list` and `api user`, whose login is cached for the daemon's run
//! (and, to copy a sign-in to another Environment, `auth token` and
//! `auth login --with-token`, ADR 0191; neither's token is ever logged)
//! (phase 4, Builder C). `repo clone` hands its log over line by line as it
//! runs (`progress`).

mod cloning;
pub(crate) mod progress;
#[cfg(test)]
use cloning::helper_arguments;
pub(crate) use cloning::{
    ALLOWED_PROTOCOLS, CloneLog, CredentialHelper, clone_helper_environment, git_clone,
    git_clone_with, pump, repo_clone, resolve_program,
};

use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;

use ensemblr_core::forge::Forge;
use ensemblr_core::review::CommitId;
use ensemblr_protocol::{Failure, GhCommand, IssueInfo, PullRequestInfo, PullRequestState};
use serde::Deserialize;

use crate::config::Config;
use crate::forge::api::{ApiAnswer, parse_include};
use crate::review::run::{READ_PATIENCE, Ran, gh_ran, gh_ran_within};
use crate::spawn;

/// What `gh` printed on its error output when there is no such pull
/// request or issue: `gh` speaks only English.
const NOT_FOUND: [&str; 2] = ["no pull requests found", "Could not resolve to"];

/// What `gh` says when a checkout isn't on GitHub, lowercased.
const NOT_GITHUB: [&str; 3] = [
    "none of the git remotes configured for this repository point to a known github host",
    "no git remotes found",
    "not a git repository",
];

/// Whether `stderr`, what a failed `gh` printed, says the checkout names no
/// GitHub repository.
pub(crate) fn says_not_github(stderr: &str) -> bool {
    let said = stderr.to_lowercase();
    NOT_GITHUB.iter().any(|phrase| said.contains(phrase))
}

/// A pull request, as `gh pr view --json` gives it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PullRequest {
    /// Its number.
    pub(crate) number: u64,
    /// Its title.
    pub(crate) title: String,
    /// Its link.
    pub(crate) url: String,
    /// Its head branch.
    pub(crate) head_ref_name: String,
    /// The branch it merges into.
    pub(crate) base_ref_name: String,
    /// Whether its head is in a fork.
    pub(crate) is_cross_repository: bool,
    /// Its head commit.
    pub(crate) head_ref_oid: CommitId,
    /// Who opened it; `None` for a deleted account.
    #[serde(default)]
    pub(crate) author: Option<Author>,
    /// The head's repository; `None` once it is deleted.
    #[serde(default)]
    pub(crate) head_repository: Option<Repository>,
    /// That repository's owner.
    #[serde(default)]
    pub(crate) head_repository_owner: Option<Author>,
}

/// A repository as `gh` names it inside another answer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Repository {
    /// Its name, without the owner.
    pub(crate) name: String,
}

/// `owner/name` of the head in `repository`, `None` when either is missing.
pub(crate) fn repository_name(
    owner: Option<&Author>,
    repository: Option<&Repository>,
) -> Option<String> {
    let owner = &owner?.login;
    let name = &repository?.name;
    (!owner.is_empty() && !name.is_empty()).then(|| format!("{owner}/{name}"))
}

/// What `gh pr list` asks for.
const PR_LIST_FIELDS: &str = "number,title,author,headRefName,baseRefName,url,isDraft,state,\
     isCrossRepository,headRepository,headRepositoryOwner,updatedAt";

/// How many pull requests `gh pr list` gives at most.
const PR_LIST_LIMIT: &str = "200";

/// What `gh issue list` asks for, as [`IssueInfo`] reads it.
const ISSUE_LIST_FIELDS: &str = "number,title,url,state,updatedAt";

/// How many issues `gh issue list` gives at most.
const ISSUE_LIST_LIMIT: &str = "100";

/// The most of the typed search words `gh issue list` and `gh pr list` get.
const SEARCH_CHARS: usize = 200;

/// A pull request, as `gh pr list --json` gives it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    number: u64,
    title: String,
    /// `None` for a deleted account.
    #[serde(default)]
    author: Option<Author>,
    head_ref_name: String,
    base_ref_name: String,
    url: String,
    is_draft: bool,
    /// `OPEN`, `MERGED` or `CLOSED`.
    #[serde(default)]
    state: String,
    is_cross_repository: bool,
    #[serde(default)]
    head_repository: Option<Repository>,
    #[serde(default)]
    head_repository_owner: Option<Author>,
    updated_at: String,
}

/// An account, as `gh` names a pull request's author or a repository's owner.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Author {
    /// Its login.
    pub(crate) login: String,
}

impl From<Listed> for PullRequestInfo {
    fn from(listed: Listed) -> Self {
        let head_repository = repository_name(
            listed.head_repository_owner.as_ref(),
            listed.head_repository.as_ref(),
        );
        Self {
            number: listed.number,
            title: listed.title,
            author: listed.author.map(|author| author.login).unwrap_or_default(),
            head: listed.head_ref_name,
            base: listed.base_ref_name,
            url: listed.url,
            draft: listed.is_draft,
            state: match listed.state.as_str() {
                "MERGED" => PullRequestState::Merged,
                "CLOSED" => PullRequestState::Closed,
                _ => PullRequestState::Open,
            },
            cross_repository: listed.is_cross_repository,
            head_repository,
            updated_at: listed.updated_at,
            forge: Some(Forge::Github),
        }
    }
}

/// An issue, as `gh issue list --json` gives it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedIssue {
    number: u64,
    title: String,
    url: String,
    /// `OPEN` or `CLOSED`.
    #[serde(default)]
    state: String,
    updated_at: String,
}

impl From<ListedIssue> for IssueInfo {
    fn from(listed: ListedIssue) -> Self {
        Self {
            number: listed.number,
            title: listed.title,
            url: listed.url,
            closed: listed.state == "CLOSED",
            updated_at: listed.updated_at,
            forge: Some(Forge::Github),
        }
    }
}

/// An issue, as `gh issue view --json` gives it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Issue {
    /// Its number.
    pub(crate) number: u64,
    /// Its node id.
    pub(crate) id: Option<String>,
    /// Its title.
    pub(crate) title: String,
    /// Its link.
    pub(crate) url: String,
    /// `OPEN` or `CLOSED`.
    pub(crate) state: Option<String>,
    /// Who it is assigned to; only whether anyone is matters.
    pub(crate) assignees: Option<Vec<serde_json::Value>>,
    /// Its labels.
    pub(crate) labels: Option<Vec<Label>>,
}

/// A label of an issue.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Label {
    /// Its name.
    pub(crate) name: String,
}

/// Runs `gh` with `args`, in `dir` when given, as `config` says, with a
/// deadline.
///
/// # Errors
///
/// `GhUnavailable` when `gh` couldn't be started.
async fn run<I, S>(config: &Config, dir: Option<&Path>, args: I) -> Result<Ran, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    started(config, gh_ran(config, dir, args).await)
}

/// What `ran`, a `gh` run under `config`, printed; `GhUnavailable` when `gh`
/// couldn't be started.
fn started(config: &Config, ran: std::io::Result<Ran>) -> Result<Ran, Failure> {
    ran.map_err(|error| {
        tracing::warn!(%error, gh = %config.gh.display(), "couldn't start gh");
        Failure::GhUnavailable
    })
}

/// Calls GitHub's REST API through `gh api --include` (giving up after
/// [`READ_PATIENCE`]), with `If-None-Match`
/// when `etag` is given (ADR 0241). The status is read from the answer
/// whatever the exit code: `gh` may exit non-zero on a 304 or a 4xx, so the
/// caller classifies by [`ApiAnswer::status`].
///
/// # Arguments
///
/// * `config` - The daemon's configuration.
/// * `dir` - Where to run `gh`, for the repository it resolves.
/// * `method` - The HTTP method, `GET`.
/// * `path` - The API path, such as `repos/{owner}/{repo}/pulls/7`.
/// * `etag` - The `ETag` of the last answer, sent as `If-None-Match`.
///
/// # Returns
///
/// The answer, whatever its status.
///
/// # Errors
///
/// `GhUnavailable` when `gh` can't be started; `GhFailed` with
/// `GhCommand::ApiUser`, the closest of its commands, when the output has
/// no status line (a timeout, a signed-out `gh`, a network failure).
pub(crate) async fn api(
    config: &Config,
    dir: Option<&Path>,
    method: &str,
    path: &str,
    etag: Option<&str>,
) -> Result<ApiAnswer, Failure> {
    let mut args = vec!["api", "--include", "--method", method];
    let condition = etag.map(|etag| format!("If-None-Match: {etag}"));
    if let Some(condition) = &condition {
        args.extend(["-H", condition]);
    }
    args.push(path);
    let ran = started(
        config,
        gh_ran_within(config, dir, args, READ_PATIENCE).await,
    )?;
    parse_include(&ran.stdout).ok_or(Failure::GhFailed {
        command: GhCommand::ApiUser,
        status: ran.status,
    })
}

/// Whether `ran` exited 0, else its failure as `command`'s.
fn succeeded(ran: Ran, command: GhCommand) -> Result<Vec<u8>, Failure> {
    if ran.status == Some(0) {
        Ok(ran.stdout)
    } else {
        tracing::warn!(?command, status = ?ran.status, stderr = %ran.stderr.trim(), "gh failed");
        Err(Failure::GhFailed {
            command,
            status: ran.status,
        })
    }
}

/// One `gh <noun> view` command: the noun, the fields it asks for, and how
/// its failure is reported.
struct View {
    noun: &'static str,
    fields: &'static str,
    command: GhCommand,
}

/// `gh pr view`.
const PR_VIEW: View = View {
    noun: "pr",
    fields: "number,title,url,headRefName,baseRefName,isCrossRepository,headRefOid,author,\
             headRepository,headRepositoryOwner",
    command: GhCommand::PrView,
};

/// `gh issue view`.
const ISSUE_VIEW: View = View {
    noun: "issue",
    fields: "number,id,title,url,state,assignees,labels",
    command: GhCommand::IssueView,
};

/// `view` of `number` in `repository`, asked from `dir`, read as `T`;
/// `missing` when there is none.
async fn view<T: for<'de> Deserialize<'de>>(
    config: &Config,
    (dir, repository): (&Path, &str),
    view: &View,
    number: u64,
    missing: Failure,
) -> Result<T, Failure> {
    let number = number.to_string();
    let args = [
        view.noun,
        "view",
        &number,
        "--json",
        view.fields,
        "--repo",
        repository,
    ];
    let ran = run(config, Some(dir), args).await?;
    if ran.status != Some(0) && NOT_FOUND.iter().any(|said| ran.stderr.contains(said)) {
        return Err(missing);
    }
    if ran.status != Some(0)
        && view.command == GhCommand::IssueView
        && let Some(failure) = crate::integrations::trackers::gh_repair(&ran.stderr)
    {
        return Err(failure);
    }
    parse(&succeeded(ran, view.command)?, view.command)
}

/// Pull request `number` of `repository`, asked from `dir`.
pub(crate) async fn pr_view(
    config: &Config,
    dir: &Path,
    repository: &str,
    number: u64,
) -> Result<PullRequest, Failure> {
    let missing = Failure::PullRequestNotFound { number };
    view(config, (dir, repository), &PR_VIEW, number, missing).await
}

/// The repository `repository`, asked from `dir`, was forked from, as
/// `owner/name`; `None` when it is no fork.
///
/// # Errors
///
/// `GhUnavailable` or `GhFailed`.
pub(crate) async fn repo_parent(
    config: &Config,
    dir: &Path,
    repository: &str,
) -> Result<Option<String>, Failure> {
    #[derive(Deserialize)]
    struct View {
        parent: Option<Parent>,
    }
    #[derive(Deserialize)]
    struct Parent {
        name: String,
        owner: Author,
    }
    let args = ["repo", "view", repository, "--json", "parent"];
    let ran = run(config, Some(dir), args).await?;
    let view: View = parse(&succeeded(ran, GhCommand::RepoView)?, GhCommand::RepoView)?;
    Ok(view
        .parent
        .map(|parent| format!("{}/{}", parent.owner.login, parent.name)))
}

/// The open pull requests of `repository`, asked from `dir`; `every_state`
/// adds the merged and closed ones. A blank `search` lists them all in `gh`'s
/// order, any other only what GitHub's search finds for it, the most recently
/// updated first.
pub(crate) async fn pr_list(
    config: &Config,
    dir: &Path,
    repository: &str,
    every_state: bool,
    search: &str,
) -> Result<Vec<PullRequestInfo>, Failure> {
    let words = search_words(search);
    let mut args = vec![
        "pr",
        "list",
        "--state",
        if every_state { "all" } else { "open" },
        "--limit",
        PR_LIST_LIMIT,
    ];
    if !search.trim().is_empty() {
        args.extend(["--search", &words]);
    }
    args.extend(["--json", PR_LIST_FIELDS, "--repo", repository]);
    let ran = run(config, Some(dir), args).await?;
    let listed: Vec<Listed> = parse(&succeeded(ran, GhCommand::PrList)?, GhCommand::PrList)?;
    Ok(listed.into_iter().map(PullRequestInfo::from).collect())
}

/// The names of up to `limit` labels of `repository`, asked from `dir`.
pub(crate) async fn label_list(
    config: &Config,
    dir: &Path,
    repository: &str,
    limit: usize,
) -> Result<Vec<String>, Failure> {
    #[derive(Deserialize)]
    struct Label {
        name: String,
    }
    let limit = limit.to_string();
    let args = [
        "label", "list", "--limit", &limit, "--json", "name", "--repo", repository,
    ];
    let ran = run(config, Some(dir), args).await?;
    let listed: Vec<Label> = parse(&succeeded(ran, GhCommand::IssueList)?, GhCommand::IssueList)?;
    Ok(listed.into_iter().map(|label| label.name).collect())
}

/// The open issues of `repository`, asked from `dir`, assigned or not, the most
/// recently updated first; `every_state` adds the closed ones. A blank `search`
/// lists them all, any other only what GitHub's search finds for it.
pub(crate) async fn issue_list(
    config: &Config,
    dir: &Path,
    repository: &str,
    every_state: bool,
    search: &str,
) -> Result<Vec<IssueInfo>, Failure> {
    let search = search_words(search);
    let args = [
        "issue",
        "list",
        "--state",
        if every_state { "all" } else { "open" },
        "--limit",
        ISSUE_LIST_LIMIT,
        "--search",
        &search,
        "--json",
        ISSUE_LIST_FIELDS,
        "--repo",
        repository,
    ];
    let ran = run(config, Some(dir), args).await?;
    let listed: Vec<ListedIssue> =
        parse(&succeeded(ran, GhCommand::IssueList)?, GhCommand::IssueList)?;
    Ok(listed.into_iter().map(IssueInfo::from).collect())
}

/// What `gh issue list --search` and `gh pr list --search` get for the
/// typed `words`: at most [`SEARCH_CHARS`] of them, newest updated first.
fn search_words(words: &str) -> String {
    let words: String = words.trim().chars().take(SEARCH_CHARS).collect();
    format!("{words} sort:updated-desc").trim_start().to_owned()
}

/// Issue `number` of `repository`, asked from `dir`.
pub(crate) async fn issue_view(
    config: &Config,
    dir: &Path,
    repository: &str,
    number: u64,
) -> Result<Issue, Failure> {
    let missing = Failure::IssueNotFound { number };
    view(config, (dir, repository), &ISSUE_VIEW, number, missing).await
}

fn parse<T: for<'de> Deserialize<'de>>(json: &[u8], command: GhCommand) -> Result<T, Failure> {
    serde_json::from_slice(json).map_err(|error| {
        tracing::warn!(%error, ?command, "gh printed something that isn't what was asked for");
        Failure::GhFailed {
            command,
            status: Some(0),
        }
    })
}

/// The GitHub login `gh` is signed in as, if it is.
pub(crate) async fn login(config: &Config) -> Option<String> {
    let ran = run(config, None, ["api", "user", "--jq", ".login"])
        .await
        .ok()?;
    let stdout = succeeded(ran, GhCommand::ApiUser).ok()?;
    let login = String::from_utf8(stdout).ok()?.trim().to_owned();
    (!login.is_empty()).then_some(login)
}

/// `gh auth token --hostname github.com`: the token `gh` uses for
/// github.com, which is the `GH_TOKEN` of the daemon's environment when one
/// is set. The token is never logged.
///
/// # Errors
///
/// `GhUnavailable`; `GhFailed` when `gh` has no token (it is signed out).
/// The wire has no command of its own for `auth` yet: `GhFailed` names
/// `api_user`, the identity check.
pub(crate) async fn auth_token(config: &Config) -> Result<String, Failure> {
    let ran = run(config, None, ["auth", "token", "--hostname", "github.com"]).await?;
    let stdout = succeeded(ran, GhCommand::ApiUser)?;
    let token = String::from_utf8(stdout).map_err(|_| Failure::Internal)?;
    let token = token.trim();
    if token.is_empty() {
        return Err(Failure::GhFailed {
            command: GhCommand::ApiUser,
            status: Some(1),
        });
    }
    Ok(token.to_owned())
}

/// `gh auth login --hostname github.com --with-token`, the token on its
/// standard input: it checks the token with GitHub and keeps it.
///
/// # Errors
///
/// `GhUnavailable`; `GhFailed` when `gh` refuses the token.
pub(crate) async fn auth_login(config: &Config, token: &str) -> Result<(), Failure> {
    use tokio::io::AsyncWriteExt as _;

    let mut command = spawn::command(config, &config.gh);
    command
        .args(["auth", "login", "--hostname", "github.com", "--with-token"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        tracing::warn!(%error, gh = %config.gh.display(), "couldn't start gh");
        Failure::GhUnavailable
    })?;
    if let Some(mut stdin) = child.stdin.take() {
        let written = stdin.write_all(format!("{token}\n").as_bytes()).await;
        drop(stdin);
        if let Err(error) = written {
            tracing::warn!(%error, "couldn't give gh the token");
        }
    }
    let output = child.wait_with_output().await.map_err(|error| {
        tracing::warn!(%error, "gh didn't finish");
        Failure::GhUnavailable
    })?;
    let ran = Ran {
        status: output.status.code(),
        stdout: Vec::new(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    };
    succeeded(ran, GhCommand::ApiUser).map(drop)
}

/// Reads gh's default repository at `root`, including the host it reports,
/// giving up after [`READ_PATIENCE`]; `None` when `gh` says the checkout is on
/// no GitHub host it knows.
///
/// # Errors
///
/// Any other CLI failure, or an answer that names no repository.
pub(crate) async fn repository_at(
    config: &Config,
    root: &Path,
) -> Result<Option<ensemblr_core::forge::ForgeRepo>, Failure> {
    #[derive(Deserialize)]
    struct Identity {
        url: String,
    }
    let args = ["repo", "view", "--json", "url"];
    let ran = started(
        config,
        gh_ran_within(config, Some(root), args, READ_PATIENCE).await,
    )?;
    if ran.status != Some(0) && says_not_github(&ran.stderr) {
        return Ok(None);
    }
    let identity: Identity = parse(&succeeded(ran, GhCommand::RepoView)?, GhCommand::RepoView)?;
    let (host, path) =
        ensemblr_core::project_key::authority_and_path(&identity.url).ok_or(Failure::GhFailed {
            command: GhCommand::RepoView,
            status: Some(0),
        })?;
    Ok(Some(ensemblr_core::forge::ForgeRepo::new(
        Forge::Github,
        &host,
        &path,
    )))
}

/// Reads the current login on `host` without the branch-naming cache.
/// A failed or empty answer confers no ownership.
pub(crate) async fn fresh_login(config: &Config, host: &str) -> Option<String> {
    let ran = run(
        config,
        None,
        ["api", "user", "--hostname", host, "--jq", ".login"],
    )
    .await
    .ok()?;
    let bytes = succeeded(ran, GhCommand::ApiUser).ok()?;
    let login = String::from_utf8(bytes).ok()?.trim().to_owned();
    (!login.is_empty()).then_some(login)
}

#[cfg(test)]
mod tests;
