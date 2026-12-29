//! The pull request's local tables (`review::LOCAL`): the last snapshot of
//! each Workspace's pull request, its GitHub threads, and each Project's
//! repository facts. Never synced (ADR 0113); values are JSON.

#[cfg(test)]
use ensemblr_core::forge::GITHUB_HOST;
use ensemblr_core::forge::{Forge, ForgeCapabilities, ForgeRepo};
use ensemblr_core::review::merge::GitlabMergePolicy;
use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{ForgeThread, PrRef, PrSnapshot};
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::RefreshFailure;
use rusqlite::{Connection, OptionalExtension as _, Transaction, params};
use serde::{Deserialize, Serialize};

use super::monitor::Scope;
use crate::git::remote::RemoteKey;
use crate::shared::Shared;
use crate::store::StoreError;

/// A Project's repository on its forge, and what the daemon found out about
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::review) struct Repo {
    pub(in crate::review) forge: ForgeRepo,
    /// The project's numeric id on GitLab, which its REST paths can use in
    /// place of the encoded path; `None` on GitHub.
    pub(in crate::review) project_id: Option<u64>,
    /// The merge methods it allows, the default first.
    pub(in crate::review) methods: Vec<MergeMethod>,
    /// What a GitLab project forces on its merges; `None` on GitHub.
    pub(in crate::review) merge_policy: Option<GitlabMergePolicy>,
    /// What its host and project were found to support.
    pub(in crate::review) capabilities: ForgeCapabilities,
}

impl Repo {
    /// A GitHub repository `owner/name`, with the merge `methods` it
    /// allows.
    #[cfg(test)]
    pub(in crate::review) fn github(path: &str, methods: Vec<MergeMethod>) -> Self {
        Self::github_on(GITHUB_HOST, path, methods)
    }

    /// A GitHub repository `owner/name` on `host` (an Enterprise server or
    /// github.com), with the merge `methods` it allows.
    pub(in crate::review) fn github_on(host: &str, path: &str, methods: Vec<MergeMethod>) -> Self {
        Self {
            forge: ForgeRepo::new(Forge::Github, host, path),
            project_id: None,
            methods,
            merge_policy: None,
            capabilities: ForgeCapabilities::default(),
        }
    }

    /// What `gh --repo` is given: always `host/owner/name`, so a `GH_HOST`
    /// pointing at a corporate server never redirects a github.com repository.
    pub(in crate::review) fn target(&self) -> String {
        self.forge.host_path()
    }

    /// Its owner on GitHub: the first segment of its path.
    pub(in crate::review) fn owner(&self) -> &str {
        self.forge.path.split('/').next().unwrap_or_default()
    }

    /// Its name: the last segment of its path.
    pub(in crate::review) fn name(&self) -> &str {
        self.forge.path.rsplit('/').next().unwrap_or_default()
    }
}

/// The repository a refresh read a Workspace's pull request from, after any
/// redirect, and what the Workspace's remote said then.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::review) struct Verified {
    pub(in crate::review) remote: RemoteKey,
    pub(in crate::review) repo: ForgeRepo,
}

/// A stored snapshot: `verified` stands beside the snapshot's own fields, where
/// a daemon that knows only those reads past it.
#[derive(Serialize, Deserialize)]
struct Row {
    #[serde(flatten)]
    snapshot: PrSnapshot,
    #[serde(default)]
    verified: Option<Verified>,
}

/// The stored time of a forge that never answered: a refresh that failed is
/// kept too, and the column takes no null.
const NEVER: i64 = 0;

/// A Workspace's stored pull request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::review) struct Stored {
    /// The last good snapshot; `None` when the branch had no pull request.
    pub(in crate::review) snapshot: Option<PrSnapshot>,
    /// Where the last good refresh looked, kept in memory only while there is
    /// no snapshot; `None` too for one an earlier daemon stored.
    pub(in crate::review) verified: Option<Verified>,
    /// When it was taken.
    pub(in crate::review) fetched_at: Option<i64>,
    /// When checks were last seen on it.
    pub(in crate::review) checks_seen_at: Option<i64>,
    /// Why the last refresh failed, if it did.
    pub(in crate::review) failure: Option<RefreshFailure>,
    /// Its threads on the forge.
    pub(in crate::review) threads: Vec<ForgeThread>,
    /// When they were read.
    pub(in crate::review) threads_at: Option<i64>,
}

impl Stored {
    /// The repository `scope`'s remote names, as far as this Machine can tell
    /// by itself: the one a refresh verified while the remote said the same,
    /// else the one its address names. `None` when neither does.
    pub(super) fn repository<'a>(&'a self, scope: &'a Scope) -> Option<&'a ForgeRepo> {
        let now = scope.remote.as_ref().ok()?;
        let named = now.forge.as_ref();
        self.verified
            .as_ref()
            .filter(|verified| verified.remote.holds(&now.key))
            .map(|verified| &verified.repo)
            .filter(|repo| named.is_none_or(|named| named.forge == repo.forge))
            .or(named)
    }

    /// The stored pull request, when it is the Owned branch's on the repository
    /// `scope`'s remote names now: the one test of whether it may be shown or
    /// acted on (ADR 0272).
    pub(super) fn current(&self, scope: &Scope) -> Option<&PrSnapshot> {
        let repo = self.repository(scope)?;
        let ours = |pr: &PrRef| pr.head == scope.branch && pr.belongs_to(repo);
        self.snapshot.as_ref().filter(|snapshot| ours(&snapshot.pr))
    }
}

fn encode(value: &impl Serialize) -> Result<String, StoreError> {
    serde_json::to_string(value).map_err(|error| StoreError::Encode(error.to_string()))
}

fn decode<T: for<'de> Deserialize<'de> + Default>(text: Option<&str>) -> T {
    text.and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default()
}

/// Reads `workspace`'s row. Threads count only beside a verified repository: an
/// earlier daemon could leave the ones of a pull request it no longer had.
fn stored(connection: &Connection, workspace: WorkspaceId) -> Result<Stored, StoreError> {
    let id = workspace.to_string();
    let snapshot = connection
        .query_row(
            "SELECT snapshot, fetched_at, checks_seen_at, failure FROM pr_snapshots
             WHERE workspace = ?1",
            params![id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()?;
    let threads = connection
        .query_row(
            "SELECT threads, fetched_at FROM github_threads WHERE workspace = ?1",
            params![id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let mut stored = Stored::default();
    if let Some((snapshot, fetched_at, checks_seen_at, failure)) = snapshot {
        if let Some(row) = decode::<Option<Row>>(Some(&snapshot)) {
            (stored.snapshot, stored.verified) = (Some(row.snapshot), row.verified);
        }
        stored.fetched_at = Some(fetched_at).filter(|at| *at != NEVER);
        stored.checks_seen_at = checks_seen_at;
        stored.failure = decode(failure.as_deref());
    }
    if let Some((threads, at)) = threads.filter(|_| stored.verified.is_some()) {
        stored.threads = decode(Some(&threads));
        stored.threads_at = Some(at);
    }
    Ok(stored)
}

/// `workspace`'s stored pull request; nothing, logged, when the store
/// fails.
pub(in crate::review) fn load(shared: &Shared, workspace: WorkspaceId) -> Stored {
    shared
        .state
        .store()
        .read(|connection| stored(connection, workspace))
        .unwrap_or_else(|error| {
            tracing::warn!(%error, %workspace, "couldn't read the stored pull request");
            Stored::default()
        })
}

/// Writes `workspace`'s pull request row, and its threads or that there are
/// none read.
pub(in crate::review) fn save(shared: &Shared, workspace: WorkspaceId, stored: &Stored) {
    let written = shared
        .state
        .store()
        .local(|sql| put(sql, workspace, stored));
    if let Err(error) = written {
        tracing::warn!(%error, %workspace, "couldn't keep the pull request's snapshot");
    }
}

fn put(sql: &Transaction<'_>, workspace: WorkspaceId, stored: &Stored) -> Result<(), StoreError> {
    let id = workspace.to_string();
    let failure = stored.failure.as_ref().map(encode).transpose()?;
    let row = stored.snapshot.clone().map(|snapshot| Row {
        snapshot,
        verified: stored.verified.clone(),
    });
    sql.execute(
        "INSERT OR REPLACE INTO pr_snapshots
         (workspace, snapshot, fetched_at, checks_seen_at, failure) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            id,
            encode(&row)?,
            stored.fetched_at.unwrap_or(NEVER),
            stored.checks_seen_at,
            failure
        ],
    )?;
    if let Some(at) = stored.threads_at {
        sql.execute(
            "INSERT OR REPLACE INTO github_threads (workspace, threads, fetched_at)
             VALUES (?1, ?2, ?3)",
            params![id, encode(&stored.threads)?, at],
        )?;
    } else {
        sql.execute("DELETE FROM github_threads WHERE workspace = ?1", [&id])?;
    }
    Ok(())
}

/// `project`'s stored repository facts.
pub(in crate::review) fn repo(shared: &Shared, project: ProjectId) -> Option<Repo> {
    let read = shared.state.store().read(|connection| {
        Ok(connection
            .query_row(
                "SELECT forge, host, path, project_id, merge_methods, merge_policy, capabilities,
                        web_url
                 FROM forge_repo WHERE project = ?1",
                params![project.to_string()],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<i64>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, String>(7)?,
                    ))
                },
            )
            .optional()?)
    });
    match read {
        Ok(row) => row.and_then(
            |(forge, host, path, project_id, methods, policy, capabilities, web_url)| {
                let forge = serde_json::from_value(serde_json::Value::String(forge)).ok()?;
                Some(Repo {
                    forge: ForgeRepo {
                        web_url,
                        ..ForgeRepo::new(forge, &host, &path)
                    },
                    project_id: project_id.and_then(|id| u64::try_from(id).ok()),
                    methods: decode(Some(&methods)),
                    merge_policy: policy
                        .as_deref()
                        .and_then(|text| serde_json::from_str(text).ok()),
                    capabilities: decode(Some(&capabilities)),
                })
            },
        ),
        Err(error) => {
            tracing::warn!(%error, %project, "couldn't read the repository's facts");
            None
        }
    }
}

/// Keeps `project`'s repository facts.
pub(in crate::review) fn put_repo(shared: &Shared, project: ProjectId, repo: &Repo, at: i64) {
    let written = shared.state.store().local(|sql| {
        let forge = repo.forge.forge;
        sql.execute(
            "INSERT OR REPLACE INTO forge_repo
             (project, forge, host, path, project_id, web_url, merge_methods, merge_policy,
              capabilities, fetched_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                project.to_string(),
                match forge {
                    Forge::Github => "github",
                    Forge::Gitlab => "gitlab",
                },
                repo.forge.host,
                repo.forge.path,
                repo.project_id.and_then(|id| i64::try_from(id).ok()),
                repo.forge.web_url,
                encode(&repo.methods)?,
                repo.merge_policy.as_ref().map(encode).transpose()?,
                encode(&repo.capabilities)?,
                at
            ],
        )?;
        Ok(())
    });
    if let Err(error) = written {
        tracing::warn!(%error, %project, "couldn't keep the repository's facts");
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::forge::{Forge, ForgeCapabilities, ForgeRepo};
    use ensemblr_protocol::RefreshProblem;

    use super::{RefreshFailure, Repo, Stored, load, put_repo, repo, save};
    use crate::review::forge::fixture::World;

    #[tokio::test]
    async fn a_web_address_under_a_subpath_is_read_back_as_the_forge_gave_it() {
        let world = World::new().await;
        let project = world.shared.state.records().workspaces[&world.workspace]
            .workspace
            .project;
        let kept = Repo {
            forge: ForgeRepo {
                web_url: "https://git.example.test/gitlab/group/project".to_owned(),
                ..ForgeRepo::new(Forge::Gitlab, "git.example.test", "group/project")
            },
            project_id: Some(42),
            methods: Vec::new(),
            merge_policy: None,
            capabilities: ForgeCapabilities::default(),
        };

        put_repo(&world.shared, project, &kept, 1);

        assert_eq!(repo(&world.shared, project), Some(kept));
    }
    #[tokio::test]
    async fn a_forge_that_never_answered_has_no_time_when_read_back() {
        let world = World::new().await;
        let refused = Stored {
            failure: Some(RefreshFailure {
                problem: RefreshProblem::GhNotAuthenticated,
                since: 1,
            }),
            ..Stored::default()
        };

        save(&world.shared, world.workspace, &refused);

        assert_eq!(load(&world.shared, world.workspace), refused);
    }
}
