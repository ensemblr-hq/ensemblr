//! `gh`, through `spawn::command`: `repo clone`, `pr view`, `pr list`,
//! `issue view`, `issue list` and `api user`, whose login is cached for the daemon's run
//! (and, to copy a sign-in to another Environment, `auth token` and
//! `auth login --with-token`, ADR 0191; neither's token is ever logged)
//! (phase 4, Builder C). `repo clone` hands its log over line by line as it
//! runs (`progress`).

pub(crate) mod progress;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use ensemblr_core::forge::Forge;
use ensemblr_core::review::CommitId;
use ensemblr_protocol::settings::CloneLine;
use ensemblr_protocol::{
    Failure, GhCommand, GitCommand, IssueInfo, PullRequestInfo, PullRequestState,
};
use serde::Deserialize;
use tokio::io::{AsyncRead, AsyncReadExt as _};

use crate::config::Config;
use crate::forge::api::{ApiAnswer, parse_include};
use crate::review::run::{READ_PATIENCE, Ran, gh_ran, gh_ran_within};
use crate::spawn;

/// What `gh` printed on its error output when there is no such pull
/// request or issue: `gh` speaks only English.
const NOT_FOUND: [&str; 2] = ["no pull requests found", "Could not resolve to"];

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
}

/// Runs `gh` with `args` in `dir`, with a deadline.
async fn run<I, S>(config: &Config, dir: Option<&Path>, args: I) -> Result<Ran, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    gh_ran(config, dir, args).await.map_err(|error| {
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
    let ran = gh_ran_within(config, dir, args, READ_PATIENCE)
        .await
        .map_err(|error| {
            tracing::warn!(%error, gh = %config.gh.display(), "couldn't start gh");
            Failure::GhUnavailable
        })?;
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

/// What a running clone's log lines go to.
pub(crate) type CloneLog<'a> = &'a (dyn Fn(CloneLine) + Sync);

/// Clones `repository` into `destination` with `config`'s gh and streams to `log`.
/// URLs select `GH_HOST` and a path so gh uses the configured protocol; only
/// that host gets a GitHub token and no GitLab token is passed.
/// Returns when the clone finishes.
/// `gh repo clone <repository> <destination> -- --progress`, each line it
/// and git print handed to `log` as it comes: the command first, then
/// git's progress, which it prints without a terminal only when asked.
///
/// # Errors
///
/// `InvalidRequest` for a `repository` with a leading dash, which `gh`
/// would read as an option; `gh`'s own failures.
pub(crate) async fn repo_clone(
    config: &Config,
    repository: &str,
    destination: &Path,
    log: CloneLog<'_>,
) -> Result<(), Failure> {
    if repository.starts_with('-') {
        return Err(Failure::InvalidRequest {
            field: "repository".to_owned(),
        });
    }
    let normalized = ensemblr_core::project_key::authority_and_path(repository);
    let operand = normalized
        .as_ref()
        .map_or(repository, |(_, path)| path.as_str());
    log(progress::line(
        &format!(
            "gh repo clone {operand} {} -- --progress",
            destination.display()
        ),
        false,
    ));
    let mut command = spawn::command(config, &config.gh);
    command.env("GIT_ALLOW_PROTOCOL", ALLOWED_PROTOCOLS);
    crate::glab::scope_tokens(config, &mut command, None);
    if let Some((host, _)) = &normalized {
        command.env("GH_HOST", host);
    }

    command
        .args([
            OsStr::new("repo"),
            OsStr::new("clone"),
            OsStr::new(operand),
            destination.as_os_str(),
            OsStr::new("--"),
            OsStr::new("--progress"),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        tracing::warn!(%error, gh = %config.gh.display(), "couldn't start gh");
        Failure::GhUnavailable
    })?;
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let problem = std::sync::Mutex::new(None::<String>);
    let noted = |line: CloneLine| {
        if line.problem
            && let Ok(mut last) = problem.lock()
        {
            *last = Some(line.text.clone());
        }
        log(line);
    };
    let (status, (), ()) = tokio::join!(child.wait(), pump(stdout, &noted), pump(stderr, &noted));
    let status = status.map_err(|error| {
        tracing::warn!(%error, "couldn't wait for gh");
        Failure::Internal
    })?;
    if status.success() {
        let pin = async {
            let ran = run(config, Some(destination), ["repo", "set-default", "origin"]).await?;
            succeeded(ran, GhCommand::RepoClone).map(drop)
        }
        .await;
        if let Err(failure) = pin {
            tracing::warn!(%failure, "couldn't make the clone's own repository gh's default");
        }
        return Ok(());
    }
    let said = problem
        .lock()
        .ok()
        .and_then(|last| last.clone())
        .unwrap_or_default();
    tracing::warn!(
        command = ?GhCommand::RepoClone,
        status = ?status.code(),
        stderr = %said,
        "gh failed"
    );
    Err(Failure::GhFailed {
        command: GhCommand::RepoClone,
        status: status.code(),
    })
}

/// The transports every clone may use: the daemon never lets git reach
/// `file`, `ext` or `git` through a URL it was given.
pub(crate) const ALLOWED_PROTOCOLS: &str = "https:ssh";

/// The signed-in forge CLI that answers git's credential requests for one
/// clone over HTTPS.
pub(crate) struct CredentialHelper {
    /// Which forge's CLI answers.
    pub(crate) forge: Forge,
    /// The forge host the clone reaches.
    pub(crate) host: String,
}

/// Quotes `value` as one POSIX shell word.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// `program` as a path that exists: itself when it has a directory part,
/// else the first match along `config`'s `PATH`.
///
/// # Returns
///
/// `None` when a bare name is on no `PATH` entry.
pub(crate) fn resolve_program(config: &Config, program: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt as _;
    if program.components().count() > 1 {
        return Some(program.to_path_buf());
    }
    std::env::split_paths(&config.path)
        .map(|directory| directory.join(program))
        .find(|candidate| {
            candidate.metadata().is_ok_and(|metadata| {
                metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
            })
        })
}

/// The git arguments that make `helper`'s CLI the only credential helper:
/// an empty URL-scoped helper clears inherited ones for that authority, then the CLI's
/// own `auth git-credential` by absolute path.
///
/// # Returns
///
/// `None` when the CLI's configured path can't be made absolute.
fn helper_arguments(config: &Config, helper: &CredentialHelper) -> Option<Vec<String>> {
    let cli = match helper.forge {
        Forge::Github => &config.gh,
        Forge::Gitlab => &config.glab,
    };
    let absolute = std::fs::canonicalize(resolve_program(config, cli)?).ok()?;
    Some(vec![
        "-c".to_owned(),
        format!("credential.https://{}.helper=", helper.host),
        "-c".to_owned(),
        format!(
            "credential.https://{}.helper=!{} auth git-credential",
            helper.host,
            shell_quote(&absolute.to_string_lossy())
        ),
    ])
}

/// Adds `helper`'s URL-scoped one-off settings to `command` for its git child.
/// Preserves `config`'s git environment and existing numbered settings, appending
/// a helper reset and the forge CLI helper. Returns nothing.
pub(crate) fn clone_helper_environment(
    config: &Config,
    command: &mut tokio::process::Command,
    helper: &CredentialHelper,
) {
    let Some(arguments) = helper_arguments(config, helper) else {
        return;
    };
    command.envs(config.git_env.iter().map(|(name, value)| (name, value)));
    let count = command
        .as_std()
        .get_envs()
        .find(|(name, _)| *name == "GIT_CONFIG_COUNT")
        .map_or_else(
            || std::env::var_os("GIT_CONFIG_COUNT"),
            |(_, value)| value.map(OsStr::to_os_string),
        )
        .and_then(|value| value.to_str().and_then(|value| value.parse::<usize>().ok()))
        .unwrap_or(0);
    for (offset, pair) in arguments.as_chunks::<2>().0.iter().enumerate() {
        if let Some((key, value)) = pair[1].split_once('=') {
            command
                .env(format!("GIT_CONFIG_KEY_{}", count + offset), key)
                .env(format!("GIT_CONFIG_VALUE_{}", count + offset), value);
        }
    }
    command.env("GIT_CONFIG_COUNT", (count + 2).to_string());
}

/// `git clone --progress -- <url> <destination>`, for an address no forge
/// CLI is needed for (an unknown host, or a forge CLI that is missing or
/// signed out). Each line git prints goes to `log`, the command first.
/// `url` is passed as given, so an SSH port and user survive.
///
/// # Errors
///
/// `InvalidRequest` for a `url` with a leading dash; `GitFailed` when git
/// can't start or exits non-zero.
pub(crate) async fn git_clone(
    config: &Config,
    url: &str,
    destination: &Path,
    log: CloneLog<'_>,
) -> Result<(), Failure> {
    git_clone_with(config, url, destination, None, log).await
}

/// [`git_clone`], with `helper`'s signed-in CLI answering git's credential
/// requests when given. Only the selected forge's token reaches the child,
/// scoped to the helper's host; the other forge's is withheld. Without a
/// usable absolute CLI path the clone runs as plain git.
///
/// # Errors
///
/// As [`git_clone`].
pub(crate) async fn git_clone_with(
    config: &Config,
    url: &str,
    destination: &Path,
    helper: Option<&CredentialHelper>,
    log: CloneLog<'_>,
) -> Result<(), Failure> {
    if url.starts_with('-') {
        return Err(Failure::InvalidRequest {
            field: "repository".to_owned(),
        });
    }
    let helper_args =
        helper.and_then(|helper| helper_arguments(config, helper).map(|a| (helper, a)));
    log(progress::line(
        &format!("git clone --progress {url} {}", destination.display()),
        false,
    ));
    let mut command = spawn::command(config, &config.git);
    command
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .env("GIT_ALLOW_PROTOCOL", ALLOWED_PROTOCOLS)
        .env("GIT_TERMINAL_PROMPT", "0");
    if helper_args.is_none() {
        for name in ["GH_ENTERPRISE_TOKEN", "GITHUB_ENTERPRISE_TOKEN"] {
            command.env_remove(name);
        }
        command.env_remove("GH_TOKEN").env_remove("GITHUB_TOKEN");
        crate::glab::scope_tokens(config, &mut command, None);
    }
    if let Some((helper, arguments)) = &helper_args {
        let (selected, other) = match helper.forge {
            Forge::Github => (Some(helper.host.as_str()), None),
            Forge::Gitlab => (None, Some(helper.host.as_str())),
        };

        crate::glab::scope_api_tokens(config, &mut command, other).await;
        if selected.is_none() {
            for name in [
                "GH_TOKEN",
                "GITHUB_TOKEN",
                "GH_ENTERPRISE_TOKEN",
                "GITHUB_ENTERPRISE_TOKEN",
            ] {
                command.env_remove(name);
            }
        }
        command
            .env(
                match helper.forge {
                    Forge::Github => "GH_HOST",
                    Forge::Gitlab => "GITLAB_HOST",
                },
                &helper.host,
            )
            .args(arguments);
    }
    command
        .args(["clone", "--progress", "--"])
        .arg(url)
        .arg(destination)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        tracing::warn!(%error, git = %config.git.display(), "couldn't start git");
        Failure::GitFailed {
            command: GitCommand::Fetch, // shortcut: no Clone variant in GitCommand, add one with the next protocol change
            status: None,
        }
    })?;
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    let (status, (), ()) = tokio::join!(child.wait(), pump(stdout, log), pump(stderr, log));
    let status = status.map_err(|error| {
        tracing::warn!(%error, "couldn't wait for git");
        Failure::Internal
    })?;
    if status.success() {
        return Ok(());
    }
    Err(Failure::GitFailed {
        command: GitCommand::Fetch,
        status: status.code(),
    })
}

/// Reads the optional `stream` to its end, handing progress lines to `log`.
/// Returns after EOF or a read error.
pub(crate) async fn pump(stream: Option<impl AsyncRead + Unpin>, log: CloneLog<'_>) {
    let Some(mut stream) = stream else {
        return;
    };
    let mut lines = progress::Lines::default();
    let mut buffer = [0_u8; 4096];
    loop {
        match stream.read(&mut buffer).await {
            Ok(0) => break,
            Ok(read) => lines
                .feed(buffer.get(..read).unwrap_or_default())
                .into_iter()
                .for_each(log),
            Err(error) => {
                tracing::debug!(%error, "a clone's output stopped");
                break;
            }
        }
    }
    lines.finish().into_iter().for_each(log);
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
    fields: "number,id,title,url,state,assignees",
    command: GhCommand::IssueView,
};

/// `view` of `number` in the repository checked out at `dir`, or in
/// `repository`, read as `T`; `missing` when there is none.
async fn view<T: for<'de> Deserialize<'de>>(
    config: &Config,
    (dir, repository): (&Path, Option<&str>),
    view: &View,
    number: u64,
    missing: Failure,
) -> Result<T, Failure> {
    let number = number.to_string();
    let mut args = vec![view.noun, "view", &number, "--json", view.fields];
    if let Some(repository) = repository {
        args.extend(["--repo", repository]);
    }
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

/// Pull request `number` of the repository checked out at `dir`, or of
/// `repository`.
pub(crate) async fn pr_view(
    config: &Config,
    dir: &Path,
    repository: Option<&str>,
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

/// The open pull requests of the repository checked out at `dir`, or of
/// `repository`, in `gh`'s order; merged and closed ones too when
/// `every_state`. A `search` that isn't blank lists only what GitHub's
/// search finds for it, the most recently updated first.
pub(crate) async fn pr_list(
    config: &Config,
    dir: &Path,
    repository: Option<&str>,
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
    args.extend(["--json", PR_LIST_FIELDS]);
    if let Some(repository) = repository {
        args.extend(["--repo", repository]);
    }
    let ran = run(config, Some(dir), args).await?;
    let listed: Vec<Listed> = parse(&succeeded(ran, GhCommand::PrList)?, GhCommand::PrList)?;
    Ok(listed.into_iter().map(PullRequestInfo::from).collect())
}

/// The open issues, assigned or not, of the repository checked out at
/// `dir`, or of `repository`, and the closed ones too when `every_state`,
/// that GitHub's search finds for `search` (empty: every one), the most
/// recently updated first.
pub(crate) async fn issue_list(
    config: &Config,
    dir: &Path,
    repository: Option<&str>,
    every_state: bool,
    search: &str,
) -> Result<Vec<IssueInfo>, Failure> {
    let search = search_words(search);
    let mut args = vec![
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
    ];
    if let Some(repository) = repository {
        args.extend(["--repo", repository]);
    }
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

/// Issue `number` of the repository checked out at `dir`, or of
/// `repository`.
pub(crate) async fn issue_view(
    config: &Config,
    dir: &Path,
    repository: Option<&str>,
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

#[cfg(test)]
mod tests;

/// Reads gh's default repository at `root`, including the host it reports.
/// Returns the CLI failure or an unreadable repository answer.
pub(crate) async fn repository_at(
    config: &Config,
    root: &Path,
) -> Result<ensemblr_core::forge::ForgeRepo, Failure> {
    #[derive(Deserialize)]
    struct Identity {
        url: String,
    }
    let ran = run(
        config,
        Some(root),
        ["repo", "view", "--json", "nameWithOwner,url"],
    )
    .await?;
    let identity: Identity = parse(&succeeded(ran, GhCommand::RepoView)?, GhCommand::RepoView)?;
    let (host, path) = ensemblr_core::project_key::authority_and_path(&identity.url)
        .ok_or(Failure::Review(ensemblr_protocol::ReviewFailure::NotGithub))?;
    Ok(ensemblr_core::forge::ForgeRepo::new(
        Forge::Github,
        &host,
        &path,
    ))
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
