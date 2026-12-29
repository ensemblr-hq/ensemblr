//! The `gh` and `glab` calls of the Issues view (ADR 0313): the answer's
//! status read from `--include`, a request body on standard input, and what a
//! call that gave no answer means.

use std::path::Path;

use ensemblr_core::forge::{Forge, GITHUB_HOST};
use ensemblr_protocol::{Failure, ForgeIssueRefusal, SourceProblem};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::forge::api::{ApiAnswer, parse_include};
use crate::integrations::trackers::gh_problem;
use crate::review::run::{GH_PATIENCE, Ran, READ_PATIENCE, gh_fed, gh_ran_within};
use crate::shared::Shared;

/// Why a forge call gave nothing to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Miss {
    /// It isn't there, or this user can't see it.
    NotFound,
    /// This user may not do that.
    Denied,
    /// The forge couldn't be asked.
    Unread(SourceProblem),
}

impl Miss {
    /// What a repository's banner says for it.
    pub(super) fn problem(self, forge: Forge) -> SourceProblem {
        match self {
            Self::Unread(problem) => problem,
            Self::NotFound | Self::Denied => failed(forge),
        }
    }
}

impl From<Miss> for ForgeIssueRefusal {
    /// What one issue's request is refused with. A [`Miss`] that isn't about
    /// the issue says the forge couldn't be asked.
    fn from(miss: Miss) -> Self {
        match miss {
            Miss::NotFound => Self::NotFound,
            Miss::Denied => Self::Denied,
            Miss::Unread(problem) => Self::Unread { problem },
        }
    }
}

/// `forge`'s "the command failed".
pub(super) const fn failed(forge: Forge) -> SourceProblem {
    match forge {
        Forge::Github => SourceProblem::GhFailed,
        Forge::Gitlab => SourceProblem::GlabFailed,
    }
}

/// Where a call runs and whose lane it takes.
#[derive(Clone, Copy)]
pub(super) struct Ask<'a> {
    /// The daemon's state.
    pub(super) shared: &'a Shared,
    /// The checkout the CLI runs in.
    pub(super) dir: &'a Path,
    /// Whether the user waits on this one call, rather than on a list.
    pub(super) waited: bool,
}

impl Ask<'_> {
    /// Calls GitHub's API at `path` with `method`, `body` on standard input.
    /// A `PATCH` gets a write's deadline; a GraphQL query is a `POST` that
    /// reads.
    ///
    /// # Errors
    ///
    /// The [`Miss`] of a call that gave no 2xx answer.
    pub(super) async fn github(
        self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<ApiAnswer, Miss> {
        let permit = self
            .shared
            .review
            .forge
            .permit(Forge::Github, GITHUB_HOST, self.waited)
            .await;
        let config = &self.shared.config;
        let ran = match body {
            Some(body) => {
                let args = [
                    "api", "--include", "--method", method, "--input", "-", path,
                ];
                let input = body.to_string().into_bytes();
                let patience = if method == "PATCH" {
                    GH_PATIENCE
                } else {
                    READ_PATIENCE
                };
                gh_fed(config, self.dir, &args, input, patience).await
            }
            None => {
                let args = ["api", "--include", "--method", method, path];
                gh_ran_within(config, Some(self.dir), args, READ_PATIENCE).await
            }
        };
        drop(permit);
        let ran = ran.map_err(|error| {
            tracing::warn!(%error, gh = %config.gh.display(), "couldn't start gh");
            Miss::Unread(SourceProblem::GhMissing)
        })?;
        match parse_include(&ran.stdout) {
            Some(answer) => accepted(answer, Forge::Github, GITHUB_HOST),
            None => Err(Miss::Unread(said(&ran))),
        }
    }

    /// Calls `host`'s GitLab API at `path` with `method`, `body` on standard
    /// input.
    ///
    /// # Errors
    ///
    /// The [`Miss`] of a call that gave no 2xx answer.
    pub(super) async fn gitlab(
        self,
        host: &str,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<ApiAnswer, Miss> {
        let permit = self
            .shared
            .review
            .forge
            .permit(Forge::Gitlab, host, self.waited)
            .await;
        let config = &self.shared.config;
        let answer = match body {
            Some(body) => {
                let input = body.to_string().into_bytes();
                crate::glab::api_fed(config, host, method, path, input).await
            }
            None => crate::glab::api(config, host, method, path, &[], None).await,
        };
        drop(permit);
        let answer = answer.map_err(|error| {
            Miss::Unread(match error {
                Failure::GlabUnavailable => SourceProblem::GlabMissing,
                _ => SourceProblem::GlabFailed,
            })
        })?;
        accepted(answer, Forge::Gitlab, host)
    }

    /// The JSON `host`'s GitLab answers a `GET` of `path` with.
    ///
    /// # Errors
    ///
    /// The [`Miss`] of a call that gave no such answer.
    pub(super) async fn gitlab_get<T: DeserializeOwned>(
        self,
        host: &str,
        path: &str,
    ) -> Result<T, Miss> {
        let answer = self.gitlab(host, "GET", path, None).await?;
        read(&answer, Forge::Gitlab)
    }
}

/// `answer`'s body as `T`.
///
/// # Errors
///
/// `forge`'s "the command failed" for a body that isn't one.
pub(super) fn read<T: DeserializeOwned>(answer: &ApiAnswer, forge: Forge) -> Result<T, Miss> {
    serde_json::from_slice(&answer.body).map_err(|error| {
        tracing::warn!(?forge, line = error.line(), "a forge's answer didn't read");
        Miss::Unread(failed(forge))
    })
}

/// `answer` when its status is 2xx, else what the status means.
fn accepted(answer: ApiAnswer, forge: Forge, host: &str) -> Result<ApiAnswer, Miss> {
    if answer.ok() {
        return Ok(answer);
    }
    if answer.rate_limited() {
        return Err(Miss::Unread(match forge {
            Forge::Github => SourceProblem::GhRateLimited,
            Forge::Gitlab => SourceProblem::GlabRateLimited,
        }));
    }
    tracing::warn!(?forge, status = answer.status, "a forge refused a request");
    Err(match answer.status {
        401 => Miss::Unread(match forge {
            Forge::Github => SourceProblem::GhNotAuthenticated,
            Forge::Gitlab => SourceProblem::GlabNotAuthenticated {
                host: host.to_owned(),
            },
        }),
        403 => Miss::Denied,
        404 | 410 => Miss::NotFound,
        _ => Miss::Unread(failed(forge)),
    })
}

/// What a `gh` that printed no answer meant.
fn said(ran: &Ran) -> SourceProblem {
    gh_problem(&ran.stderr).unwrap_or(SourceProblem::GhFailed)
}

/// The signed-in user of one host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Viewer {
    /// GitHub's login or GitLab's username.
    pub(super) login: String,
    /// GitLab's numeric user id, which its member lookups take.
    pub(super) id: Option<u64>,
}

/// Who is signed in to `host`, asked anew.
///
/// # Errors
///
/// The [`SourceProblem`] of a signed-out, missing or failing CLI.
pub(super) async fn viewer(
    ask: Ask<'_>,
    forge: Forge,
    host: &str,
) -> Result<Viewer, SourceProblem> {
    match forge {
        Forge::Github => github_viewer(ask.shared, host).await,
        Forge::Gitlab => {
            #[derive(serde::Deserialize)]
            struct User {
                id: u64,
                username: String,
            }
            let user: User = ask
                .gitlab_get(host, "user")
                .await
                .map_err(|miss| miss.problem(Forge::Gitlab))?;
            Ok(Viewer {
                login: user.username,
                id: Some(user.id),
            })
        }
    }
}

/// The login `gh` is signed in as on `host`.
///
/// # Errors
///
/// As [`viewer`].
async fn github_viewer(shared: &Shared, host: &str) -> Result<Viewer, SourceProblem> {
    let permit = shared
        .review
        .forge
        .permit(Forge::Github, host, false)
        .await;
    let args = ["api", "user", "--hostname", host, "--jq", ".login"];
    let ran = gh_ran_within(&shared.config, None, args, READ_PATIENCE).await;
    drop(permit);
    let ran = ran.map_err(|error| {
        tracing::warn!(%error, gh = %shared.config.gh.display(), "couldn't start gh");
        SourceProblem::GhMissing
    })?;
    let login = String::from_utf8_lossy(&ran.stdout).trim().to_owned();
    if !ran.succeeded() || login.is_empty() {
        return Err(said(&ran));
    }
    Ok(Viewer { login, id: None })
}
