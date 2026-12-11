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
}

/// What `gh pr list` asks for.
const PR_LIST_FIELDS: &str =
    "number,title,author,headRefName,baseRefName,url,isDraft,state,isCrossRepository,updatedAt";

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
    updated_at: String,
}

/// A pull request's author, as `gh` gives it.
#[derive(Debug, Deserialize)]
struct Author {
    login: String,
}

impl From<Listed> for PullRequestInfo {
    fn from(listed: Listed) -> Self {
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
    /// Its title.
    pub(crate) title: String,
    /// Its link.
    pub(crate) url: String,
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
fn resolve_program(config: &Config, program: &Path) -> Option<PathBuf> {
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
    fields: "number,title,url,headRefName,baseRefName,isCrossRepository",
    command: GhCommand::PrView,
};

/// `gh issue view`.
const ISSUE_VIEW: View = View {
    noun: "issue",
    fields: "number,title,url",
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
mod tests {
    use std::os::unix::fs::PermissionsExt as _;
    use std::sync::Mutex;

    use ensemblr_core::forge::Forge;
    use ensemblr_core::paths::Places;
    use ensemblr_protocol::{Failure, GhCommand, IssueInfo, PullRequestInfo, PullRequestState};

    use super::{Listed, PullRequest, api, issue_list, parse, pr_list, repo_clone, search_words};
    use crate::config::Config;

    /// Verifies git never asks the clone's helper for another HTTPS authority.
    #[tokio::test]
    async fn clone_helper_answers_only_for_its_https_authority() {
        let dir = tempfile::tempdir().unwrap();
        let cli = dir.path().join("helper");
        let marker = dir.path().join("called");
        std::fs::write(
            &cli,
            format!(
                "#!/bin/sh\nprintf called > '{}'\nprintf 'username=test\\npassword=synthetic\\n'\n",
                marker.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = Config::new(Places::under(dir.path()));
        config.glab = cli;
        let arguments = super::helper_arguments(
            &config,
            &super::CredentialHelper {
                forge: Forge::Gitlab,
                host: "gitlab.corp".to_owned(),
            },
        )
        .unwrap();
        for (host, expected) in [("other.example", false), ("gitlab.corp", true)] {
            let mut command = crate::spawn::command(&config, &config.git);
            command
                .args(&arguments)
                .args(["credential", "fill"])
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_SYSTEM", "/dev/null")
                .env_remove("GIT_CONFIG_COUNT")
                .env_remove("GIT_CONFIG_PARAMETERS")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::null());
            let mut child = command.spawn().unwrap();
            tokio::io::AsyncWriteExt::write_all(
                &mut child.stdin.take().unwrap(),
                format!("protocol=https\nhost={host}\n\n").as_bytes(),
            )
            .await
            .unwrap();
            let output = child.wait_with_output().await.unwrap();
            assert_eq!(output.status.success(), expected, "{host}");
            assert_eq!(marker.exists(), expected, "{host}");
            assert_eq!(
                String::from_utf8_lossy(&output.stdout).contains("synthetic"),
                expected
            );
        }
    }

    /// A `gh` that prints its arguments, then git's progress and a failure
    /// on its error output, and fails.
    const FAILING_GH: &str = r#"#!/bin/sh
printf 'args: %s\n' "$*"
printf "Cloning into '%s'...\nReceiving objects:  50%%\rReceiving objects: 100%%, done.\n" "$4" >&2
printf 'fatal: early EOF\n' >&2
exit 3
"#;

    #[tokio::test]
    async fn a_repository_with_a_leading_dash_is_never_handed_to_gh() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        std::fs::write(&gh, FAILING_GH).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = Config::new(Places::under(dir.path()));
        config.gh = gh;
        let lines = Mutex::new(Vec::new());

        let cloned = repo_clone(
            &config,
            "--upstream-remote-name=x/repo",
            &dir.path().join("demo"),
            &|line| lines.lock().unwrap().push(line),
        )
        .await;

        assert_eq!(
            cloned,
            Err(Failure::InvalidRequest {
                field: "repository".to_owned()
            })
        );
        assert_eq!(lines.into_inner().unwrap().len(), 0, "gh never ran");
    }

    /// Verifies a URL clone passes its path and host to gh for protocol selection.
    #[tokio::test]
    async fn a_url_clone_uses_its_path_and_host() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        let script = FAILING_GH.replace(
            "printf 'args:",
            "printf 'host: %s\\n' \"$GH_HOST\"\nprintf 'args:",
        );
        std::fs::write(&gh, script).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let config = Config {
            gh,
            ..Config::new(Places::under(dir.path()))
        };
        let destination = dir.path().join("demo");
        let lines = Mutex::new(Vec::new());
        let _result = repo_clone(
            &config,
            "https://github.example.com/owner/repo",
            &destination,
            &|line| {
                lines.lock().unwrap().push(line);
            },
        )
        .await;
        let lines = lines.into_inner().unwrap();
        assert!(
            lines
                .iter()
                .any(|line| line.text == "host: github.example.com")
        );
        assert!(lines.iter().any(|line| line.text
            == format!(
                "args: repo clone owner/repo {} -- --progress",
                destination.display()
            )));
    }

    #[tokio::test]
    async fn a_clone_hands_over_its_log_line_by_line() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        std::fs::write(&gh, FAILING_GH).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = Config::new(Places::under(dir.path()));
        config.gh = gh;
        let destination = dir.path().join("demo");
        let lines = Mutex::new(Vec::new());

        let cloned = repo_clone(&config, "octocat/demo", &destination, &|line| {
            lines.lock().unwrap().push(line);
        })
        .await;

        assert_eq!(
            cloned,
            Err(Failure::GhFailed {
                command: GhCommand::RepoClone,
                status: Some(3)
            })
        );
        let lines = lines.into_inner().unwrap();
        let shown = destination.display();
        assert_eq!(
            lines[0].text,
            format!("gh repo clone octocat/demo {shown} -- --progress")
        );
        let said = |text: &str| lines.iter().any(|line| line.text == text);
        assert!(said(&format!(
            "args: repo clone octocat/demo {shown} -- --progress"
        )));
        let errors: Vec<_> = lines
            .iter()
            .filter(|line| !line.open && !line.text.starts_with("args:"))
            .skip(1)
            .map(|line| (line.text.as_str(), line.problem))
            .collect();
        assert_eq!(
            errors,
            [
                (format!("Cloning into '{shown}'...").as_str(), false),
                ("Receiving objects: 100%, done.", false),
                ("fatal: early EOF", true),
            ]
        );
    }

    /// A `gh` that keeps its arguments, one a line, beside itself and
    /// prints an open issue and a closed one.
    const LISTING_GH: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$(dirname "$0")/args"
printf '[{"number":12,"title":"Slow search","url":"https://github.com/o/r/issues/12","state":"OPEN","updatedAt":"2026-10-28T12:00:00Z"},'
printf '{"number":9,"title":"Old search","url":"https://github.com/o/r/issues/9","state":"CLOSED","updatedAt":"2026-01-01T00:00:00Z"}]'
"#;

    /// A `gh` that keeps its arguments, one a line, beside itself and
    /// lists nothing.
    const EMPTY_GH: &str = r#"#!/bin/sh
printf '%s\n' "$@" > "$(dirname "$0")/args"
printf '[]'
"#;

    /// A folder holding `script` as `gh`, and a config that runs it.
    fn fake_gh(script: &str) -> (tempfile::TempDir, Config) {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        std::fs::write(&gh, script).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = Config::new(Places::under(dir.path()));
        config.gh = gh;
        (dir, config)
    }

    #[tokio::test]
    async fn issues_list_every_open_and_closed_one_with_the_typed_words_newest_first() {
        let (dir, config) = fake_gh(LISTING_GH);

        let issues = issue_list(&config, dir.path(), Some("o/r"), true, "  slow search ")
            .await
            .unwrap();

        assert_eq!(
            issues,
            [
                IssueInfo {
                    number: 12,
                    title: "Slow search".to_owned(),
                    url: "https://github.com/o/r/issues/12".to_owned(),
                    closed: false,
                    updated_at: "2026-10-28T12:00:00Z".to_owned(),
                    forge: Some(Forge::Github),
                },
                IssueInfo {
                    number: 9,
                    title: "Old search".to_owned(),
                    url: "https://github.com/o/r/issues/9".to_owned(),
                    closed: true,
                    updated_at: "2026-01-01T00:00:00Z".to_owned(),
                    forge: Some(Forge::Github),
                },
            ]
        );
        let args = std::fs::read_to_string(dir.path().join("args")).unwrap();
        assert_eq!(
            args.lines().collect::<Vec<_>>(),
            [
                "issue",
                "list",
                "--state",
                "all",
                "--limit",
                "100",
                "--search",
                "slow search sort:updated-desc",
                "--json",
                "number,title,url,state,updatedAt",
                "--repo",
                "o/r",
            ]
        );
        assert_eq!(search_words(""), "sort:updated-desc");
        assert_eq!(
            search_words(&"x".repeat(500)).len(),
            200 + " sort:updated-desc".len()
        );
    }

    #[tokio::test]
    async fn a_pull_request_search_asks_for_every_state_newest_first_and_no_search_asks_none() {
        let (dir, config) = fake_gh(EMPTY_GH);
        let args = || std::fs::read_to_string(dir.path().join("args")).unwrap();
        let fields = "number,title,author,headRefName,baseRefName,url,isDraft,state,isCrossRepository,updatedAt";

        let found = pr_list(&config, dir.path(), Some("o/r"), true, " 247 ")
            .await
            .unwrap();
        let searched = args();
        let _open = pr_list(&config, dir.path(), None, false, "  ")
            .await
            .unwrap();

        assert_eq!(found, Vec::<PullRequestInfo>::new());
        assert_eq!(
            searched.lines().collect::<Vec<_>>(),
            [
                "pr",
                "list",
                "--state",
                "all",
                "--limit",
                "200",
                "--search",
                "247 sort:updated-desc",
                "--json",
                fields,
                "--repo",
                "o/r",
            ]
        );
        assert_eq!(
            args().lines().collect::<Vec<_>>(),
            [
                "pr", "list", "--state", "open", "--limit", "200", "--json", fields
            ]
        );
    }

    #[test]
    fn a_pull_request_reads_from_gh_json() {
        let json = br#"{"number":7,"title":"Add it","url":"https://github.com/o/r/pull/7",
            "headRefName":"pr-head","baseRefName":"main","isCrossRepository":false}"#;

        let pull: PullRequest = parse(json, GhCommand::PrView).unwrap();

        assert_eq!(pull.head_ref_name, "pr-head");
        assert_eq!(pull.base_ref_name, "main");
    }

    #[test]
    fn a_listed_pull_request_keeps_its_author_s_login_its_state_and_a_deleted_one_is_blank() {
        let json = br#"[{"number":7,"title":"Add it","author":{"id":"U1","is_bot":false,"login":"octocat","name":"Mona"},
            "headRefName":"pr-head","baseRefName":"main","url":"https://github.com/o/r/pull/7",
            "isDraft":true,"state":"OPEN","isCrossRepository":false,"updatedAt":"2026-10-28T12:00:00Z"},
            {"number":8,"title":"Old","author":null,"headRefName":"old","baseRefName":"main",
            "url":"https://github.com/o/r/pull/8","isDraft":false,"state":"MERGED","isCrossRepository":true,
            "updatedAt":"2026-01-01T00:00:00Z"},
            {"number":6,"title":"Dropped","author":null,"headRefName":"dropped","baseRefName":"main",
            "url":"https://github.com/o/r/pull/6","isDraft":false,"state":"CLOSED","isCrossRepository":false,
            "updatedAt":"2025-12-01T00:00:00Z"}]"#;

        let listed: Vec<Listed> = parse(json, GhCommand::PrList).unwrap();
        let pulls: Vec<PullRequestInfo> = listed.into_iter().map(PullRequestInfo::from).collect();

        assert_eq!(pulls[0].author, "octocat");
        assert_eq!(pulls[0].head, "pr-head");
        assert!(pulls[0].draft);
        assert_eq!(pulls[1].author, "");
        assert!(pulls[1].cross_repository);
        let states: Vec<PullRequestState> = pulls.iter().map(|pull| pull.state).collect();
        assert_eq!(
            states,
            [
                PullRequestState::Open,
                PullRequestState::Merged,
                PullRequestState::Closed
            ]
        );
    }

    /// The fake `gh` the daemon's tests share.
    const FAKE_GH: &str = include_str!("../tests/support/fake-gh");

    #[tokio::test]
    async fn an_api_call_reads_the_status_of_a_failing_gh_and_sends_the_etag() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("bin/gh");
        std::fs::create_dir_all(gh.parent().unwrap()).unwrap();
        std::fs::write(&gh, FAKE_GH).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let state = dir.path().join("gh/api/GET");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("repos_o_r_pulls_1.json"), "{\"number\":1}").unwrap();
        std::fs::write(state.join("repos_o_r_pulls_1.etag"), "W/\"p1\"").unwrap();
        std::fs::write(
            state.join("repos_o_r_pulls_1.headers"),
            "X-RateLimit-Remaining: 4000\n",
        )
        .unwrap();
        let mut config = Config::new(Places::under(&dir.path().join("dirs")));
        config.gh = gh;

        let fresh = api(&config, None, "GET", "repos/o/r/pulls/1", None).await;
        let unchanged = api(&config, None, "GET", "repos/o/r/pulls/1", Some("W/\"p1\"")).await;
        let missing = api(&config, None, "GET", "repos/o/r/pulls/2", None).await;

        let fresh = fresh.unwrap();
        assert!(fresh.ok());
        assert_eq!(fresh.etag.as_deref(), Some("W/\"p1\""));
        assert_eq!(fresh.rate.remaining, Some(4000));
        assert_eq!(fresh.body, b"{\"number\":1}\n");
        assert_eq!(unchanged.unwrap().status, 304);
        assert_eq!(missing.unwrap().status, 404);
    }

    #[tokio::test]
    async fn an_api_call_with_no_status_line_fails_with_the_exit_status() {
        let dir = tempfile::tempdir().unwrap();
        let gh = dir.path().join("gh");
        std::fs::write(&gh, "#!/bin/sh\necho 'not logged in' >&2\nexit 4\n").unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut config = Config::new(Places::under(dir.path()));
        config.gh = gh;

        let answer = api(&config, None, "GET", "user", None).await;
        config.gh = dir.path().join("missing");
        let missing = api(&config, None, "GET", "user", None).await;

        assert_eq!(
            answer,
            Err(Failure::GhFailed {
                command: GhCommand::ApiUser,
                status: Some(4)
            })
        );
        assert_eq!(missing, Err(Failure::GhUnavailable));
    }
}
