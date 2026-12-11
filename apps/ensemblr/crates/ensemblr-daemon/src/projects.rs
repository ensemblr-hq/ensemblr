//! Projects: open a checkout in place, clone one into `repos/`, list them,
//! and forget one, never its files (phase 4, Builder C).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_core::events::{self, ProjectEvent, WorkspaceEvent, fold_project};
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::naming::{self, Taken};
use ensemblr_core::paths::Isolation;
use ensemblr_core::paths::Places;
use ensemblr_core::{Lifecycle, ProjectId, ProjectName};
use ensemblr_protocol::{Failure, ProjectInfo, Response};

use crate::git::cli;
use crate::shared::Shared;
use crate::state::ProjectEntry;
use crate::store::{self, ProjectPlace};
use crate::{gh, workspaces};

/// A Project's folder name when nothing usable is left of its name.
const FALLBACK_SLUG: &str = "project";

/// What `git remote get-url origin` prints in the checkout at `path`;
/// `None` when it has no `origin` or isn't readable.
pub(crate) fn origin_url_of(path: &Path) -> Option<String> {
    origin_of(path).1
}

/// What `git remote get-url origin` prints in the checkout at `path`, and
/// that address normalised (`ensemblr_core::project_key::normalize`); both
/// `None` when it has no `origin` or isn't readable.
fn origin_of(path: &Path) -> (Option<String>, Option<String>) {
    let url = crate::git::read::open(path)
        .ok()
        .and_then(|repo| origin_url(&repo));
    let key = url
        .as_deref()
        .and_then(ensemblr_core::project_key::normalize);
    (key, url)
}

/// Returns the fetch URL of `repo`'s origin, if it has one.
fn origin_url(repo: &gix::Repository) -> Option<String> {
    let remote = repo.find_remote("origin").ok()?;
    let url = remote.url(gix::remote::Direction::Fetch)?;
    Some(url.to_bstring().to_string())
}

/// Every Project's entry, taken out of the records so that building its
/// info (which reads files and the store) holds no lock.
fn entries(shared: &Shared) -> Vec<ProjectEntry> {
    shared.state.records().projects.values().cloned().collect()
}

/// `entry` as clients see it.
fn info(shared: &Shared, entry: &ProjectEntry) -> ProjectInfo {
    let (origin, origin_url) = origin_of(&entry.place.path);
    let forge = origin_url.as_deref().and_then(|url| {
        let project = entry.project.id;
        let repo =
            crate::forge::classify_url(shared, url, crate::forge::setting_of_entry(shared, entry))?;
        Some(ensemblr_protocol::ForgeInfo {
            forge: repo.forge,
            host: repo.host,
            path: repo.path,
            web_url: repo.web_url,
            capabilities: crate::review::capabilities(shared, project),
        })
    });
    ProjectInfo {
        id: entry.project.id,
        name: entry.project.name.clone(),
        remote: entry.project.remote.clone(),
        path: entry.place.path.clone(),
        cloned: entry.place.cloned,
        origin,
        origin_url,
        forge,
    }
}

/// `ListProjects`: by name.
pub(crate) fn list(shared: &Shared) -> Response {
    let entries = entries(shared);
    let mut projects: Vec<_> = entries.iter().map(|entry| info(shared, entry)).collect();
    projects.sort_by(|one, two| one.name.cmp(&two.name));
    Response::Projects { projects }
}

/// Tells the hub every Project, as the daemon starts.
pub(crate) fn publish_all(shared: &Shared) {
    let projects: Vec<_> = entries(shared)
        .iter()
        .map(|entry| info(shared, entry))
        .collect();
    for project in projects {
        shared.live.hub.put_project(project);
    }
}

/// `path`, if it is a place `isolation` keeps this daemon off (ADR 0106,
/// ADR 0218).
pub(crate) fn forbidden(path: &Path, isolation: &Isolation) -> Option<PathBuf> {
    let home = ensemblr_protocol::places::home()?;
    let places = Places {
        root: path.to_owned(),
        config_dir: path.to_owned(),
        data_dir: path.to_owned(),
        socket: path.to_owned(),
    };
    crate::daemon::forbidden_places(&places, &home, isolation)
}

/// `AddProject`: the checkout at `path`, in place.
pub(crate) async fn add(shared: &Arc<Shared>, path: PathBuf) -> Result<Response, Failure> {
    add_inner(shared, path, None).await
}

/// Registers the reviewed Project using cutover's bounded Git queries.
pub(crate) async fn add_cutover(
    shared: &Arc<Shared>,
    project: &ensemblr_core::cutover::CutoverProject,
) -> Result<Response, Failure> {
    add_inner(
        shared,
        PathBuf::from(project.source.as_str()),
        Some(project),
    )
    .await
}

/// Finds the checkout at `path` using `reviewed` discovery if supplied.
/// Returns the existing Project or registers it in the daemon's `shared` state.
///
/// # Errors
///
/// Refuses invalid or forbidden paths and propagates discovery and registration failures.
async fn add_inner(
    shared: &Arc<Shared>,
    path: PathBuf,
    reviewed: Option<&ensemblr_core::cutover::CutoverProject>,
) -> Result<Response, Failure> {
    if !path.is_absolute() {
        return Err(Failure::InvalidRequest {
            field: "path".to_owned(),
        });
    }
    let real =
        std::fs::canonicalize(&path).map_err(|_| Failure::NotARepository { path: path.clone() })?;
    if let Some(path) = forbidden(&real, &shared.config.isolation) {
        return Err(Failure::ForbiddenPlace { path });
    }
    let (found, remote) = if let Some(project) = reviewed {
        let scanning = Arc::clone(shared);
        let project = project.clone();
        let (found, remote) = tokio::task::spawn_blocking(move || {
            crate::cutover::discover_project(&scanning.config, &project)
        })
        .await
        .map_err(|error| {
            tracing::error!(%error, "cutover Project discovery task failed");
            Failure::Internal
        })??;
        (Some(found), remote)
    } else {
        (cli::discover(&shared.config, &real).await?, None)
    };
    let found = found.ok_or_else(|| Failure::NotARepository { path: path.clone() })?;
    if let Some(path) = forbidden(&found.common_dir, &shared.config.isolation) {
        return Err(Failure::ForbiddenPlace { path });
    }
    let Some(toplevel) = found.toplevel else {
        return Err(Failure::NotRepositoryRoot {
            path,
            root: found.git_dir,
        });
    };
    if found.git_dir != found.common_dir {
        let root = found
            .common_dir
            .parent()
            .map_or(found.common_dir.clone(), Path::to_owned);
        return Err(Failure::NotRepositoryRoot { path, root });
    }
    if toplevel != real {
        return Err(Failure::NotRepositoryRoot {
            path,
            root: toplevel,
        });
    }
    let existing = entries(shared)
        .into_iter()
        .find(|entry| entry.place.path == real);
    if let Some(existing) = existing {
        return Ok(Response::Project {
            project: info(shared, &existing),
        });
    }
    let remote = if reviewed.is_some() {
        remote
    } else {
        cli::remote_url(&shared.config, &real, ensemblr_core::layers::DEFAULT_REMOTE)
            .await?
            .as_deref()
            .and_then(github_repository)
    };
    register(shared, real, false, remote)
}

/// Destinations with a clone or adoption in progress in this daemon.
#[derive(Debug, Default)]
pub(crate) struct CloneClaims(Mutex<HashSet<PathBuf>>);

impl CloneClaims {
    /// Reserves `path` until the returned claim drops, or returns `None` if held.
    fn claim(&self, path: PathBuf) -> Option<CloneClaim<'_>> {
        let claimed = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.clone());
        if claimed {
            Some(CloneClaim { claims: self, path })
        } else {
            None
        }
    }
}

/// Releases the destination on registration, failure, or request cancellation.
struct CloneClaim<'a> {
    claims: &'a CloneClaims,
    path: PathBuf,
}

impl Drop for CloneClaim<'_> {
    /// Releases the reserved destination.
    fn drop(&mut self) {
        self.claims
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.path);
    }
}

/// Opens `repository` as a Project at `destination/<repo>` or under the
/// root's `repos/`. A matching checkout is opened in place. Otherwise
/// `gh repo clone` runs and streams its progress to `log`. Returns the Project
/// opened or registered in `shared`.
///
/// The claim folds ASCII case to protect one destination on case-insensitive
/// disks. On case-sensitive disks, case variants can still be cloned sequentially.
///
/// # Errors
///
/// Refuses invalid requests, forbidden places, in-flight destinations and
/// occupied destinations without a matching checkout. Returns failures from
/// preparing the parent directory, cloning or registering.
pub(crate) async fn clone(
    shared: &Arc<Shared>,
    repository: String,
    destination: Option<PathBuf>,
    log: gh::CloneLog<'_>,
) -> Result<Response, Failure> {
    check_destination(shared, destination.as_deref())?;
    let target = clone_target(shared, &repository).ok_or_else(invalid_repository)?;
    if target.path.split('/').any(|part| !is_safe_segment(part)) {
        return Err(invalid_repository());
    }
    let repository = if target.forge == ensemblr_core::forge::Forge::Gitlab {
        target.web_url.clone()
    } else {
        repository
    };
    let name = checkout_name(&repository).ok_or_else(invalid_repository)?;
    let repos = destination.unwrap_or_else(|| crate::root::places(shared).repos());
    let destination = repos.join(&name);
    let canonical_parent = std::fs::create_dir_all(&repos)
        .and_then(|()| repos.canonicalize())
        .map_err(|error| {
            tracing::warn!(%error, "couldn't prepare the Project destination");
            Failure::Internal
        })?;
    let Some(_claim) = shared
        .clone_claims
        .claim(canonical_parent.join(name.to_ascii_lowercase()))
    else {
        return Err(Failure::CloneDestinationExists { path: destination });
    };
    if destination.symlink_metadata().is_ok() {
        let path = matching_checkout(&destination, &repository)
            .ok_or(Failure::CloneDestinationExists { path: destination })?;
        return add(shared, path).await;
    }
    match target.forge {
        ensemblr_core::forge::Forge::Github => {
            gh::repo_clone(&shared.config, &repository, &destination, log).await?;
        }
        ensemblr_core::forge::Forge::Gitlab => {
            crate::glab::repo_clone(&shared.config, &repository, &destination, log).await?;
        }
    }
    let real = std::fs::canonicalize(&destination).map_err(|_| Failure::NotARepository {
        path: destination.clone(),
    })?;
    let remote = clone_remote(&target, &repository);
    register(shared, real, true, remote)
}

/// The error for a repository argument that cannot be cloned.
fn invalid_repository() -> Failure {
    Failure::InvalidRequest {
        field: "repository".to_owned(),
    }
}

/// Checks a requested clone destination.
///
/// # Arguments
///
/// * `shared` - The daemon's shared state, for its isolation rules.
/// * `destination` - The requested parent folder, if any.
///
/// # Errors
///
/// Fails when the path is relative or lies in a forbidden place.
fn check_destination(shared: &Shared, destination: Option<&Path>) -> Result<(), Failure> {
    let Some(destination) = destination else {
        return Ok(());
    };
    if !destination.is_absolute() {
        return Err(Failure::InvalidRequest {
            field: "destination".to_owned(),
        });
    }
    match forbidden(destination, &shared.config.isolation) {
        Some(path) => Err(Failure::ForbiddenPlace { path }),
        None => Ok(()),
    }
}

/// Tells whether `part` is a plain path segment: no leading dot, only ASCII
/// letters, digits, `.`, `_` and `-`.
fn is_safe_segment(part: &str) -> bool {
    !part.starts_with('.')
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Derives the checkout folder name from a repository URL or path.
///
/// # Returns
///
/// The last segment without `.git`, or `None` when it is empty or unsafe.
fn checkout_name(repository: &str) -> Option<String> {
    repository
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .map(|name| name.strip_suffix(".git").unwrap_or(name))
        .filter(|name| !name.is_empty() && is_safe_segment(name))
        .map(str::to_owned)
}

/// Works out the remote slug a cloned Project is registered under.
///
/// # Arguments
///
/// * `target` - The classified clone target.
/// * `repository` - The repository argument as cloned.
///
/// # Returns
///
/// `host/path` for GitLab, the GitHub slug otherwise, or the bare `owner/repo`.
fn clone_remote(target: &ensemblr_core::forge::ForgeRepo, repository: &str) -> Option<String> {
    (target.forge == ensemblr_core::forge::Forge::Gitlab)
        .then(|| format!("{}/{}", target.host, target.path))
        .or_else(|| github_repository(repository))
        .or_else(|| {
            let parts: Vec<_> = repository.split('/').collect();
            (parts.len() == 2 && !repository.contains(':')).then(|| repository.to_owned())
        })
}

/// Resolves `input` as a safe typed clone target using `shared`'s known hosts;
/// returns no target for credentials, query strings, unknown hosts or malformed paths.
fn clone_target(shared: &Shared, input: &str) -> Option<ensemblr_core::forge::ForgeRepo> {
    use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
    if input.starts_with('-') || input.contains(['?', '#', '%', '\\']) {
        return None;
    }
    if input.contains("://") {
        let parsed = url::Url::parse(input).ok()?;
        if !matches!(parsed.scheme(), "https" | "ssh")
            || parsed.password().is_some()
            || (parsed.scheme() == "https" && !parsed.username().is_empty())
            || (parsed.scheme() == "ssh" && !matches!(parsed.username(), "" | "git"))
        {
            return None;
        }
        return crate::forge::classify_url(shared, input, ForgeSetting::Auto);
    }
    if input.starts_with("git@") {
        return crate::forge::classify_url(shared, input, ForgeSetting::Auto);
    }
    let parts: Vec<_> = input.trim_end_matches('/').split('/').collect();
    if let [owner, _] = parts.as_slice()
        && !owner.contains('.')
    {
        let path = github_repository_path(input)?;
        return Some(ForgeRepo::new(Forge::Github, "github.com", &path));
    }
    crate::forge::classify_url(shared, &format!("https://{input}"), ForgeSetting::Auto)
}

/// Returns the canonical path of the checkout at a real directory
/// `destination` if its fetch origin matches `repository`, including a GitHub
/// `owner/repo`. Symlinks are allowed in parent directories.
fn matching_checkout(destination: &Path, repository: &str) -> Option<PathBuf> {
    use ensemblr_core::project_key::normalize;

    if !destination.symlink_metadata().ok()?.is_dir() {
        return None;
    }
    let key = normalize(repository).or_else(|| {
        let (owner, _) = repository.trim_end_matches('/').split_once('/')?;
        if owner.is_empty()
            || !owner
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return None;
        }
        let slug = github_repository_path(repository)?;
        normalize(&format!("https://github.com/{slug}"))
    })?;
    let real = destination.canonicalize().ok()?;
    let repo = crate::git::read::open(&real).ok()?;
    let workdir = repo.workdir()?.canonicalize().ok()?;
    if workdir != real {
        return None;
    }
    let origin = normalize(&origin_url(&repo)?)?;
    (origin == key).then_some(real)
}

/// Returns the github.com repository named by `remote` in the checkout at `root`.
pub(crate) async fn remote_github_repository(
    config: &crate::config::Config,
    root: &Path,
    remote: &str,
) -> Option<String> {
    cli::remote_url(config, root, remote)
        .await
        .ok()
        .flatten()
        .and_then(|url| github_repository(&url))
}

/// `owner/repo` from a GitHub URL, either form.
pub(crate) fn github_repository(remote: &str) -> Option<String> {
    const SCP_PREFIX: &str = "git@github.com:";
    if let Some(path) = remote.strip_prefix(SCP_PREFIX) {
        return github_repository_path(path);
    }
    let remote = url::Url::parse(remote).ok()?;
    if !matches!(remote.scheme(), "git" | "http" | "https" | "ssh")
        || remote.host_str() != Some("github.com")
        || remote.query().is_some()
        || remote.fragment().is_some()
    {
        return None;
    }
    github_repository_path(remote.path())
}

/// `owner/repo` from the path part of a verified GitHub remote.
fn github_repository_path(path: &str) -> Option<String> {
    let rest = path.trim_start_matches('/');
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut parts = rest.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !owner.is_empty() && !repo.is_empty())
        .then(|| format!("{owner}/{repo}"))
}

/// Records a new Project at `path`.
fn register(
    shared: &Shared,
    path: PathBuf,
    cloned: bool,
    remote: Option<String>,
) -> Result<Response, Failure> {
    let folder_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(FALLBACK_SLUG)
        .to_owned();
    let name = ProjectName::new(folder_name).map_err(|problem| Failure::InvalidName { problem })?;
    let mut taken = Taken::default();
    if let Ok(entries) = std::fs::read_dir(crate::root::places(shared).workspaces()) {
        taken
            .slugs
            .extend(entries.filter_map(|entry| entry.ok()?.file_name().into_string().ok()));
    }
    taken.slugs.extend(
        shared
            .state
            .records()
            .projects
            .values()
            .map(|entry| entry.place.slug.clone()),
    );
    let slug = naming::slug(name.as_str()).unwrap_or_else(|| FALLBACK_SLUG.to_owned());
    let place = ProjectPlace {
        path,
        slug: naming::allocate(&slug, &taken),
        cloned,
    };
    let id = ProjectId::from_uuid(uuid::Uuid::now_v7());
    let event = ProjectEvent::Registered { name, remote };
    let project = fold_project(None, id, &event).ok_or(Failure::Internal)?;
    shared
        .state
        .store()
        .record(events::PROJECT, id.uuid(), &event, |sql| {
            store::put_project_place(sql, id, &place)
        })
        .map_err(|error| workspaces::internal(&error))?;
    let entry = ProjectEntry {
        project,
        place,
        personal: ensemblr_core::layers::PersonalSettings::default(),
    };
    let project = info(shared, &entry);
    shared.state.records().projects.insert(id, entry);
    shared.live.hub.put_project(project.clone());
    Ok(Response::Project { project })
}

/// Removes `project` from `shared` and forgets its archived Workspaces and
/// their cached pictures. Project files stay on disk.
///
/// # Errors
///
/// Refuses a Project with live or locked Workspaces or an incoming Move.
/// Also returns busy and storage failures.
pub(crate) fn remove(shared: &Shared, project: ProjectId) -> Result<Response, Failure> {
    let arriving = crate::moves::arriving_in(shared, project).map_err(Failure::Move)?;
    let (archived, _held) = {
        let records = shared.state.records();
        if !records.projects.contains_key(&project) {
            return Err(Failure::UnknownProject { project });
        }
        let ours: Vec<_> = records
            .workspaces
            .values()
            .filter(|entry| entry.workspace.project == project)
            .collect();
        let live = ours
            .iter()
            .filter(|entry| entry.workspace.lifecycle == Lifecycle::Live)
            .count()
            + arriving;
        if live > 0 {
            return Err(Failure::ProjectHasWorkspaces {
                count: u32::try_from(live).unwrap_or(u32::MAX),
            });
        }
        let locked = ours.iter().filter(|entry| entry.workspace.locked).count();
        if locked > 0 {
            return Err(Failure::ProjectHasLockedWorkspaces {
                count: u32::try_from(locked).unwrap_or(u32::MAX),
            });
        }
        let held = ours
            .iter()
            .map(|entry| shared.state.workspace_lock(entry.workspace.id))
            .collect::<Result<Vec<_>, _>>()?;
        let archived: Vec<_> = ours
            .iter()
            .map(|entry| {
                let sessions: Vec<_> = entry.workspace.sessions.keys().copied().collect();
                (entry.workspace.id, sessions)
            })
            .collect();
        (archived, held)
    };
    for (workspace, sessions) in archived {
        crate::media::forget(shared, sessions);
        workspaces::record(
            shared,
            workspace,
            &WorkspaceEvent::Deleted,
            workspaces::drop_rows(workspace),
        )?;
        shared.live.hub.remove_workspace(workspace);
    }
    shared
        .state
        .store()
        .record(
            events::PROJECT,
            project.uuid(),
            &ProjectEvent::Removed,
            |sql| store::drop_project(sql, project),
        )
        .map_err(|error| workspaces::internal(&error))?;
    shared.state.records().projects.remove(&project);
    shared.live.hub.remove_project(project);
    Ok(Response::Done)
}

/// `SetPersonalSetting`.
pub(crate) fn set_personal(
    shared: &Shared,
    project: ProjectId,
    setting: PersonalSetting,
) -> Result<Response, Failure> {
    if !shared.state.records().projects.contains_key(&project) {
        return Err(Failure::UnknownProject { project });
    }
    shared
        .state
        .store()
        .local(|sql| store::put_personal(sql, project, &setting))
        .map_err(|error| workspaces::internal(&error))?;
    let mode = matches!(setting, PersonalSetting::PermissionMode(_));
    if let Some(entry) = shared.state.records().projects.get_mut(&project) {
        entry.personal = entry.personal.with(setting);
    }
    if mode {
        // Its Workspaces' summaries carry the mode they run in.
        let workspaces: Vec<_> = shared
            .state
            .records()
            .workspaces
            .values()
            .filter(|entry| entry.workspace.project == project)
            .map(|entry| entry.workspace.id)
            .collect();
        for workspace in workspaces {
            workspaces::publish(shared, workspace);
        }
    }
    Ok(Response::Done)
}

#[cfg(test)]
mod tests {
    use super::github_repository;

    #[test]
    fn a_github_url_names_its_repository() {
        for url in [
            "git@github.com:octocat/hello.git",
            "https://github.com/octocat/hello",
            "https://github.com/octocat/hello.git/",
            "ssh://git@github.com/octocat/hello.git",
        ] {
            assert_eq!(
                github_repository(url).as_deref(),
                Some("octocat/hello"),
                "{url}"
            );
        }
        assert_eq!(github_repository("/srv/git/hello.git"), None);
    }

    #[test]
    fn a_host_that_only_contains_githubs_name_is_not_github() {
        for url in [
            "https://evilgithub.com/octocat/hello.git",
            "https://github.com.evil.example/octocat/hello.git",
            "git@evilgithub.com:octocat/hello.git",
            "git@github.com.evil.example:octocat/hello.git",
            "https://github.com/octocat/hello.git?token=secret",
            "https://github.com/octocat/hello.git#fragment",
        ] {
            assert_eq!(github_repository(url), None, "{url}");
        }
    }
}
