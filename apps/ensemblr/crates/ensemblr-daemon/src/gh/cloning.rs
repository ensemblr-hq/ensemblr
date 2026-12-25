//! Cloning repositories and streaming the command's progress.

use super::{progress, run, succeeded};
use crate::{config::Config, spawn};
use ensemblr_core::forge::Forge;
use ensemblr_protocol::settings::CloneLine;
use ensemblr_protocol::{Failure, GhCommand, GitCommand};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncRead, AsyncReadExt as _};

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
pub(super) fn helper_arguments(config: &Config, helper: &CredentialHelper) -> Option<Vec<String>> {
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
