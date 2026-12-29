//! GitHub and GitLab issues in the Issues view (ADR 0314). A forge is no
//! Tracker account (ADR 0253), so these requests stay beside the seam.
//!
//! The daemon reads and writes only the repositories of its own Projects
//! ([`index`]). Lists are kept in memory ([`list`]); searches and single
//! issues are asked each time. An edit is read, compared and then written
//! ([`edit`]), and a picture is fetched from the issue's own forge alone
//! ([`pictures`]).

mod call;
mod detail;
mod edit;
pub(crate) mod index;
mod list;
pub(crate) mod pictures;
mod refresh;
mod rows;
mod search;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{ContainerId, TrackerKey};
use ensemblr_protocol::{
    Failure, ForgeIssueRefusal, IntegrationsFailure, IntegrationsRequest, IntegrationsResponse,
    Response, SourceProblem,
};
use tokio::sync::Mutex as AsyncMutex;

use self::call::{Ask, Viewer};
use self::index::{Aliases, Repository};
use crate::shared::Shared;
use crate::state::lock;

/// One lock for each issue edited, by repository and number.
type Edits = HashMap<(ContainerId, u64), Arc<AsyncMutex<()>>>;

/// What the daemon keeps of the forges' issues, all of it gone with it.
#[derive(Debug, Default)]
pub(crate) struct State {
    /// The repositories, sign-ins and lists being read, and what they found.
    work: refresh::Work,
    /// Other names the repositories answered with.
    aliases: Mutex<Aliases>,
    /// The page of each repository that goes by another name now.
    paths: Mutex<HashMap<ContainerId, String>>,
    /// Each repository's open issues.
    lists: list::Lists,
    /// Who was last seen signed in to each host.
    viewers: Mutex<HashMap<String, String>>,
    /// So that the edits of one issue run one at a time.
    edits: Mutex<Edits>,
}

impl State {
    /// Answers the requests that wait for the lists to change, so a stopping
    /// daemon doesn't wait out their connections' grace.
    pub(crate) fn release(&self) {
        self.lists.publish();
    }
}

/// Answers one of the forge issue requests.
///
/// # Errors
///
/// The [`ForgeIssueRefusal`] of an issue that can't be read or changed, one of
/// no Project's repository included; [`Failure::Unsupported`] for another
/// request.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::ForgeIssues { force, seen } => {
            let listing = refresh::list(shared, force, seen).await;
            Ok(Response::Integrations(IntegrationsResponse::ForgeListing {
                listing,
            }))
        }
        IntegrationsRequest::SearchForgeIssues {
            term,
            forge,
            repository,
        } => {
            let list = search::answer(shared, &term, forge, repository.as_deref()).await;
            Ok(Response::Integrations(IntegrationsResponse::ForgeIssues {
                list,
            }))
        }
        IntegrationsRequest::ForgeIssue { url } => {
            let target = detail::target(shared, &url).await?;
            let read = detail::read(shared, &target).await.map_err(refused)?;
            Ok(Response::Integrations(IntegrationsResponse::ForgeIssue {
                detail: Box::new(read.detail),
            }))
        }
        IntegrationsRequest::UpdateForgeIssue {
            url,
            id,
            viewer,
            patch,
        } => {
            let seen = edit::Seen {
                id: id.as_deref(),
                viewer: viewer.as_deref(),
            };
            let (outcome, detail) = edit::save(shared, &url, seen, &patch).await?;
            Ok(Response::Integrations(
                IntegrationsResponse::ForgeIssueUpdated {
                    outcome,
                    detail: Box::new(detail),
                },
            ))
        }
        _ => Err(Failure::Unsupported),
    }
}

/// `refusal` as the failure of a request.
fn refused(refusal: ForgeIssueRefusal) -> Failure {
    Failure::Integrations(IntegrationsFailure::ForgeIssue { refusal })
}

/// The Projects that hold the repository of the GitHub or GitLab issue `key`.
pub(crate) async fn takers(shared: &Arc<Shared>, key: &TrackerKey) -> Vec<ProjectId> {
    let index = refresh::named(shared, |index| !index.takers(key).is_empty()).await;
    index.takers(key).to_vec()
}

/// Notes what a sign-in check of `host` said. One that failed in passing
/// leaves who was last seen.
fn noted(shared: &Shared, host: &str, viewer: &Result<Viewer, SourceProblem>) {
    let mut viewers = lock(&shared.integrations.forge_issues.viewers);
    match viewer {
        Ok(viewer) => {
            viewers.insert(host.to_owned(), viewer.login.clone());
        }
        Err(problem) if list::signs_out(problem) => {
            viewers.remove(host);
        }
        Err(_) => {}
    }
}

/// Who was last seen signed in to `host`.
fn known_viewer(shared: &Shared, host: &str) -> Option<String> {
    lock(&shared.integrations.forge_issues.viewers)
        .get(host)
        .cloned()
}

/// Takes in `url`, the page a forge gave for issue `number` of `repository`:
/// another name is kept as an alias of it and as the name it goes by now, and
/// its own name ends that.
fn learn(shared: &Shared, repository: &Repository, url: &str, number: u64) {
    let Some(page) = index::repository_page(repository, url, number) else {
        return;
    };
    let state = &shared.integrations.forge_issues;
    let id = repository.id();
    let mut paths = lock(&state.paths);
    if page.eq_ignore_ascii_case(&repository.repo.web_url) {
        paths.remove(&id);
    } else {
        lock(&state.aliases).insert(page.clone(), id.clone());
        paths.insert(id, page);
    }
}

/// The path `repository` goes by now: GitHub's search follows no rename.
fn path_now(shared: &Shared, repository: &Repository) -> String {
    let id: ContainerId = repository.id();
    let host = format!("https://{}/", repository.repo.host);
    lock(&shared.integrations.forge_issues.paths)
        .get(&id)
        .and_then(|page| page.strip_prefix(&host))
        .map_or_else(|| repository.repo.path.clone(), str::to_owned)
}

/// Who is signed in to each host of `repositories`, asked anew.
async fn viewers(
    shared: &Arc<Shared>,
    repositories: &[Repository],
) -> HashMap<String, Result<Viewer, SourceProblem>> {
    let mut hosts: HashMap<String, (Forge, &Repository)> = HashMap::new();
    for repository in repositories {
        hosts
            .entry(repository.repo.host.clone())
            .or_insert((repository.repo.forge, repository));
    }
    let mut runs = tokio::task::JoinSet::new();
    for (host, (forge, repository)) in hosts {
        let Some(dir) = index::checkout(shared, repository) else {
            continue;
        };
        let shared = Arc::clone(shared);
        runs.spawn(async move {
            let ask = Ask {
                shared: &shared,
                dir: &dir,
                waited: false,
            };
            let viewer = call::viewer(ask, forge, &host).await;
            (host, viewer)
        });
    }
    let mut viewers = HashMap::new();
    while let Some(Ok((host, viewer))) = runs.join_next().await {
        refresh::checked(shared, &host, &viewer);
        viewers.insert(host, viewer);
    }
    viewers
}
