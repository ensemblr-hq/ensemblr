//! Projects: open a checkout in place, clone one into `repos/`, list them,
//! and forget one, never its files (phase 4, Builder C).

mod folder;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_core::events::{self, ProjectEvent, WorkspaceEvent, fold_project};
use ensemblr_core::forge::ForgeSetting;
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::naming;
use ensemblr_core::paths::Isolation;
use ensemblr_core::paths::Places;
use ensemblr_core::{Lifecycle, ProjectId, ProjectName, SessionId, WorkspaceId};
use ensemblr_protocol::{Failure, ProjectInfo, Response};
use tokio::sync::OwnedMutexGuard;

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

/// The `origin` of the checkout at `path`, normalised
/// (`ensemblr_core::project_key::normalize`); `None` when it has none that
/// names a repository.
pub(crate) fn origin_key_of(path: &Path) -> Option<String> {
    origin_of(path).0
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

/// Tells the hub every Project of `shared`, as the daemon starts.
pub(crate) fn publish_all(shared: &Shared) {
    for entry in entries(shared) {
        shared.live.hub.put_project(info(shared, &entry));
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
/// root's `repos/`. An absolute path or `file://` URL opens that checkout in
/// place, as does a matching checkout already at the destination. Otherwise a
/// known forge address or shorthand uses its signed-in CLI; other addresses
/// use `git clone` exactly as supplied, each
/// streaming its progress to `log`. Returns the Project opened or registered
/// in `shared`.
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
    if let Some(path) = local_source(&repository)? {
        return add(shared, path).await;
    }
    let source = clone_source(shared, &repository).ok_or_else(invalid_repository)?;
    clone_from_source(shared, source, destination, log).await
}

/// Clones the path `repository` on `host` into `destination`, passing progress
/// to `log`. Uses `shared` for forge classification and registration.
/// Returns the registered Project, or invalid-request, clone or registration failures.
pub(crate) async fn clone_hosted(
    shared: &Arc<Shared>,
    host: String,
    repository: String,
    destination: Option<PathBuf>,
    log: gh::CloneLog<'_>,
) -> Result<Response, Failure> {
    check_destination(shared, destination.as_deref())?;
    if host.contains(['/', '@', '?', '#', '%', '\\'])
        || host.starts_with('-')
        || repository.split('/').count() < 2
        || !repository.split('/').all(is_safe_segment)
    {
        return Err(invalid_repository());
    }
    let address = format!("https://{host}/{repository}");
    let target = crate::forge::classify_url(shared, &address, ForgeSetting::Auto)
        .ok_or_else(invalid_repository)?;
    let source = shorthand_source(address, target).ok_or_else(invalid_repository)?;
    clone_from_source(shared, source, destination, log).await
}

/// Clones validated `source` using `shared`, into `destination`, streaming to
/// `log`. Returns the registered Project or destination, clone and store failures.
async fn clone_from_source(
    shared: &Arc<Shared>,
    source: CloneSource,
    destination: Option<PathBuf>,
    log: gh::CloneLog<'_>,
) -> Result<Response, Failure> {
    let repository = source.address.clone();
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
    run_clone(shared, &source, &destination, log).await?;
    let real = std::fs::canonicalize(&destination).map_err(|_| Failure::NotARepository {
        path: destination.clone(),
    })?;
    let remote = source
        .target
        .as_ref()
        .and_then(|target| clone_remote(target, &repository));
    register(shared, real, true, remote)
}

/// Clones `source` into `destination`, streaming progress to `log`. An
/// explicit address always runs through plain git exactly as written, SSH
/// ports and users included; an explicit HTTPS address on a forge whose CLI
/// is signed in gets that CLI as git's only credential helper. A forge
/// shorthand uses the signed-in CLI by repository path, else git on its
/// web address. Every git child is limited to HTTPS and SSH.
/// Returns clone startup and process failures.
async fn run_clone(
    shared: &Shared,
    source: &CloneSource,
    destination: &Path,
    log: gh::CloneLog<'_>,
) -> Result<(), Failure> {
    use ensemblr_core::forge::Forge;

    let config = &shared.config;
    let Some(target) = source.target.as_ref() else {
        return gh::git_clone(config, &source.address, destination, log).await;
    };
    if source.explicit && !is_https(&source.address) {
        return gh::git_clone(config, &source.address, destination, log).await;
    }
    let signed_in = forge_signed_in(config, target).await;
    if source.explicit {
        let helper = signed_in.then(|| gh::CredentialHelper {
            forge: target.forge,
            host: target.host.clone(),
        });
        return gh::git_clone_with(config, &source.address, destination, helper.as_ref(), log)
            .await;
    }
    if !signed_in {
        return gh::git_clone(config, &target.web_url, destination, log).await;
    }
    let tried = match target.forge {
        Forge::Github => gh::repo_clone(config, &target.web_url, destination, log).await,
        Forge::Gitlab => crate::glab::repo_clone(config, &target.web_url, destination, log).await,
    };
    match tried {
        Err(Failure::GhUnavailable | Failure::GlabUnavailable) => {
            gh::git_clone(config, &target.web_url, destination, log).await
        }
        tried => tried,
    }
}

/// Whether `address` is an `https://` URL.
fn is_https(address: &str) -> bool {
    address
        .get(..8)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
}

/// Whether the forge CLI is signed in on `target`'s host. GitHub asks
/// `gh api user` for that host; GitLab asks `glab api user` for that
/// authority alone, never the other configured instances.
async fn forge_signed_in(
    config: &crate::config::Config,
    target: &ensemblr_core::forge::ForgeRepo,
) -> bool {
    use ensemblr_core::forge::Forge;
    match target.forge {
        Forge::Github => crate::review::run::gh_ran(
            config,
            None,
            ["api", "user", "--hostname", &target.host, "--jq", ".login"],
        )
        .await
        .is_ok_and(|ran| ran.succeeded() && !ran.stdout.is_empty()),
        Forge::Gitlab => crate::glab::api(config, &target.host, "GET", "user", &[], None)
            .await
            .is_ok_and(|answer| answer.status == 200),
    }
}

/// What a clone request names and how to reach it.
struct CloneSource {
    /// What the clone is handed: the address as written, or a forge
    /// shorthand's repository.
    address: String,
    /// The forge repository the address names, when its host has a forge.
    target: Option<ensemblr_core::forge::ForgeRepo>,
    /// Whether the user wrote a whole address (`https://…`, `ssh://…`,
    /// `user@host:…`), which is preserved for plain-git fallback.
    explicit: bool,
}

/// The checkout `input` names when it is a local path (absolute, or a
/// `file://` URL): such a request opens that checkout in place.
///
/// # Errors
///
/// `InvalidRequest` for a `file://` URL that isn't a plain local path.
fn local_source(input: &str) -> Result<Option<PathBuf>, Failure> {
    if input.starts_with('/') {
        return Ok(Some(PathBuf::from(input)));
    }
    if !input
        .get(..7)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file://"))
    {
        return Ok(None);
    }
    url::Url::parse(input)
        .ok()
        .filter(|url| url.query().is_none() && url.fragment().is_none())
        .and_then(|url| url.to_file_path().ok())
        .map(Some)
        .ok_or_else(invalid_repository)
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

/// Works out how to clone `input`, a whole address or a forge shorthand, using
/// `shared`'s known hosts. Refuses an option-like value, credentials, a query
/// or fragment, a scheme other than `https` and `ssh`, an SSH user that isn't
/// plain, an empty, dash-led or dot-led host and a path with an unsafe
/// segment. A host no forge owns is allowed.
fn clone_source(shared: &Shared, input: &str) -> Option<CloneSource> {
    use ensemblr_core::forge::{Forge, ForgeRepo, ForgeSetting};
    if input.starts_with('-') || input.contains(['?', '#', '%', '\\']) {
        return None;
    }
    let names_user = |input: &str| {
        input
            .split('/')
            .next()
            .is_some_and(|first| first.contains('@'))
    };
    if input.contains("://") || names_user(input) {
        return explicit_source(shared, input);
    }
    let parts: Vec<_> = input.trim_end_matches('/').split('/').collect();
    if let [owner, _] = parts.as_slice()
        && !owner.contains('.')
    {
        let path = github_repository_path(input)?;
        let target = ForgeRepo::new(Forge::Github, "github.com", &path);
        return shorthand_source(input.to_owned(), target);
    }
    let https = format!("https://{input}");
    match crate::forge::classify_url(shared, &https, ForgeSetting::Auto) {
        Some(target) if target.forge == Forge::Gitlab => {
            shorthand_source(target.web_url.clone(), target)
        }
        Some(target) => shorthand_source(input.to_owned(), target),
        None => explicit_source(shared, &https),
    }
}

/// A forge shorthand's source: `address` is what its CLI gets, provided
/// every segment of the repository's path is plain.
fn shorthand_source(
    address: String,
    target: ensemblr_core::forge::ForgeRepo,
) -> Option<CloneSource> {
    target
        .path
        .split('/')
        .all(is_safe_segment)
        .then_some(CloneSource {
            address,
            target: Some(target),
            explicit: false,
        })
}

/// Classifies a whole `input` address using `shared`, preserving it for fallback.
/// Returns its source, or `None` for an unsafe address.
fn explicit_source(shared: &Shared, input: &str) -> Option<CloneSource> {
    if input.contains("://") {
        let parsed = url::Url::parse(input).ok()?;
        if !matches!(parsed.scheme(), "https" | "ssh")
            || parsed.password().is_some()
            || parsed.host_str().is_none()
            || (parsed.scheme() == "https" && !parsed.username().is_empty())
        {
            return None;
        }
    }
    let (host, path) = ensemblr_core::project_key::host_and_path(input)?;
    if host.starts_with(['-', '.'])
        || !ensemblr_core::project_key::takes_ssh_user(input)
        || !path.split('/').all(is_safe_segment)
    {
        return None;
    }
    Some(CloneSource {
        address: input.to_owned(),
        target: crate::forge::classify_url(shared, input, ForgeSetting::Auto),
        explicit: true,
    })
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

/// Returns the github.com repository that `remote` of the checkout at `root`
/// names, reading its addresses as [`crate::forge::Remote`] does: the
/// configured one, then what git's `insteadOf` makes of it. `None` when neither
/// is on github.com or the remote can't be read through `shared`.
pub(crate) async fn remote_github_repository(
    shared: &Shared,
    root: &Path,
    remote: &str,
) -> Option<String> {
    let read = crate::forge::Remote::read(shared, root, remote, ForgeSetting::Auto).await;
    read.ok()?
        .urls
        .iter()
        .find_map(|url| github_repository(url))
}

/// `owner/repo` from `remote`, a GitHub URL or an scp-like address, whatever
/// its SSH user; `None` for any other.
pub(crate) fn github_repository(remote: &str) -> Option<String> {
    if !remote.contains("://") {
        let (host, path) = ensemblr_core::project_key::host_and_path(remote)?;
        return github_repository_path(&path).filter(|_| host == "github.com");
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

/// Records a new Project at `path` in `shared`, with `cloned` provenance and
/// optional `remote`, and returns its response or a naming/storage failure.
fn register(
    shared: &Arc<Shared>,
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
    let slug = naming::slug(name.as_str()).unwrap_or_else(|| FALLBACK_SLUG.to_owned());
    let taken = folder::taken(shared, &slug, &path);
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
    shared.state.records_mut().projects.insert(id, entry);
    shared.live.hub.put_project(project.clone());
    crate::setup::projects_changed(shared);
    crate::integrations::trackers::changed(shared);
    Ok(Response::Project { project })
}

/// What a removal deletes, and the locks that keep it from changing.
struct Removable {
    /// Each archived Workspace with its Sessions.
    archived: Vec<(WorkspaceId, Vec<SessionId>)>,
    /// The Workspaces' operation locks.
    held: Vec<OwnedMutexGuard<()>>,
}

/// Checks that `project` may be removed and takes its Workspaces' locks.
/// [`remove`] runs it before the automation's teardown, so a removal these
/// checks refuse cancels nothing, and again after it, so a Workspace
/// created meanwhile is seen.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project to remove.
///
/// # Returns
///
/// The archived Workspaces and their locks.
///
/// # Errors
///
/// An unknown Project, live or locked Workspaces or an incoming Move, and
/// a Workspace another operation holds.
fn removable(shared: &Arc<Shared>, project: ProjectId) -> Result<Removable, Failure> {
    let arriving = crate::moves::arriving_in(shared, project).map_err(Failure::Move)?;
    let (archived, held) = {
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
    Ok(Removable { archived, held })
}

/// Removes `project` from `shared` and forgets its archived Workspaces and
/// their cached pictures, then refreshes the Backlog. Project files stay on
/// disk.
///
/// The checks run twice. The first refuses a removal that is already known to
/// fail, before anything is cancelled: only a refusal there guarantees that no
/// run was cancelled. Then the Project's automation is torn down, and the
/// removal is refused if its run can't be ended. Then the Project's lock is
/// taken and the checks run again, so a Workspace created while the teardown
/// waited is seen; this second check is the only one that can refuse after
/// a run was cancelled. The lock is held to the deletion, so a creation that
/// finishes meanwhile waits and then finds the Project gone. The automation's
/// rows and files go, and its gate with them, only once the Project is out of
/// the records.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project to remove.
///
/// # Returns
///
/// [`Response::Done`] once the Project is out of the records and the store.
///
/// # Errors
///
/// Refuses a Project with live or locked Workspaces or an incoming Move, and
/// one whose automation run didn't end in time (`automation` `busy`). Also
/// returns busy and storage failures.
pub(crate) async fn remove(shared: &Arc<Shared>, project: ProjectId) -> Result<Response, Failure> {
    removable(shared, project)?;
    let _automations = crate::automation::removing(shared, project).await?;
    let git_lock = shared.state.project_lock(project);
    let _creating = git_lock.lock().await;
    let Removable {
        archived,
        held: _held,
    } = removable(shared, project)?;
    for (workspace, sessions) in archived {
        crate::media::forget(shared, sessions);
        workspaces::record(
            shared,
            workspace,
            &WorkspaceEvent::Deleted,
            workspaces::drop_rows(workspace),
        )?;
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
    let clone = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone());
    shared.state.records_mut().projects.remove(&project);
    shared.live.hub.remove_project(project);
    crate::automation::project_removed(shared, project, clone);
    crate::setup::projects_changed(shared);
    crate::integrations::trackers::changed(shared);
    Ok(Response::Done)
}

/// Persists `setting` for `project` in `shared` and republishes affected views.
/// Returns Done, or an unknown-project or storage failure.
pub(crate) fn set_personal(
    shared: &Arc<Shared>,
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
    let forge = matches!(setting, PersonalSetting::Forge(_));
    if let Some(entry) = shared.state.records_mut().projects.get_mut(&project) {
        entry.personal = entry.personal.with(setting);
    }
    if forge {
        let entry = shared.state.records().projects.get(&project).cloned();
        if let Some(entry) = entry {
            shared.live.hub.put_project(info(shared, &entry));
        }
        crate::setup::projects_changed(shared);
        crate::review::project_forge_changed(shared, project);
    }
    if mode {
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
    use super::{clone_source, github_repository};
    use crate::control::ops::workspace::tests::fixture::Fixture;

    #[tokio::test]
    async fn an_explicit_ssh_address_keeps_a_plain_user_and_refuses_any_other() {
        let fixture = Fixture::with_config(|_| {}).await;
        for address in [
            "org-123@github.com:org/repo.git",
            "a.b_c@git.example.test:team/sub/app.git",
            ".bot@github.com:org/repo.git",
            ".bot@git.example.test:team/sub/app.git",
            "ssh://.bot@github.com/org/repo.git",
            "ssh://org-123@github.com/org/repo.git",
            "git@github.com:org/repo.git",
        ] {
            let source = clone_source(&fixture.shared, address).expect(address);
            assert!(source.explicit, "{address}");
            assert_eq!(source.address, address);
        }
        for refused in [
            "-oProxyCommand=x@github.com:org/repo.git",
            "ssh://-oProxyCommand=x@github.com/org/repo.git",
            "ssh://-l@github.com/org/repo.git",
            "ssh://user:password@github.com/org/repo.git",
            "a$b@github.com:org/repo.git",
            "a$b@github.com:org/sub/repo.git",
            "a@b@github.com:org/repo.git",
            "git@-oProxyCommand:org/repo.git",
            ".bot@-oProxyCommand:org/repo.git",
            ".bot@github.com/org/repo",
            "./bot@github.com:org/repo.git",
            "../bot@github.com:org/repo.git",
            "./repo",
            "../repo",
            "org-123@github.com/org/repo",
        ] {
            assert!(
                clone_source(&fixture.shared, refused).is_none(),
                "{refused}"
            );
        }
    }

    #[test]
    fn a_github_url_names_its_repository() {
        for url in [
            "git@github.com:octocat/hello.git",
            "org-123@github.com:octocat/hello.git",
            ".bot@github.com:octocat/hello.git",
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
