//! `gh`, through `spawn::command`: `repo clone`, `pr view`, `issue view` and
//! `api user`, whose login is cached for the daemon's run (phase 4,
//! Builder C).

use std::ffi::OsStr;
use std::path::Path;

use ensemblr_protocol::{Failure, GhCommand};
use serde::Deserialize;

use crate::config::Config;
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

/// How a `gh` command ended, when it ran.
struct Ran {
    status: Option<i32>,
    stdout: Vec<u8>,
    stderr: String,
}

/// Runs `gh` with `args` in `dir`.
async fn run<I, S>(config: &Config, dir: Option<&Path>, args: I) -> Result<Ran, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut command = spawn::command(config, &config.gh);
    command.args(args);
    if let Some(dir) = dir {
        command.current_dir(dir);
    }
    let output = command.output().await.map_err(|error| {
        tracing::warn!(%error, gh = %config.gh.display(), "couldn't start gh");
        Failure::GhUnavailable
    })?;
    Ok(Ran {
        status: output.status.code(),
        stdout: output.stdout,
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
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

/// `gh repo clone <repository> <destination>`.
pub(crate) async fn repo_clone(
    config: &Config,
    repository: &str,
    destination: &Path,
) -> Result<(), Failure> {
    let ran = run(
        config,
        None,
        [
            OsStr::new("repo"),
            OsStr::new("clone"),
            OsStr::new(repository),
            destination.as_os_str(),
        ],
    )
    .await?;
    succeeded(ran, GhCommand::RepoClone).map(|_| ())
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

#[cfg(test)]
mod tests {
    use super::{PullRequest, parse};
    use ensemblr_protocol::GhCommand;

    #[test]
    fn a_pull_request_reads_from_gh_json() {
        let json = br#"{"number":7,"title":"Add it","url":"https://github.com/o/r/pull/7",
            "headRefName":"pr-head","baseRefName":"main","isCrossRepository":false}"#;

        let pull: PullRequest = parse(json, GhCommand::PrView).unwrap();

        assert_eq!(pull.head_ref_name, "pr-head");
        assert_eq!(pull.base_ref_name, "main");
    }
}
