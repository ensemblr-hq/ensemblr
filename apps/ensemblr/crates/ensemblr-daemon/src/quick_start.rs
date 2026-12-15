//! The wizard's GitHub side (phase 15 §1.6, §2.5, Builder B): the owners a
//! repository can be created under (`gh api user`, then
//! `user/memberships/orgs`; an organization is Owners only when members
//! can't create repositories and the user isn't an admin, No access on a
//! 403), the repositories to open (`gh api user/repos`, every one the
//! user reaches, or `gh repo list <owner>`), and Quick start: `git
//! init`, one empty commit, then `gh repo create <owner>/<name> --private
//! --source . --push`, best effort. A failed publish leaves the local
//! Project with a notice. The owner used last is kept in the local table
//! under `gh.last_owner`.
//!
//! `GhCommand` names no command of these but `api user`, so every `gh`
//! failure here is reported as that one until the protocol grows the
//! others; `git init` and its commit failing is `internal`, with the
//! reason in the log.

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::NameProblem;
use ensemblr_protocol::settings::{
    GhOwner, GhRepo, OwnerBlock, OwnerKind, PublishProblem, SettingsNotice, SettingsResponse,
};
use ensemblr_protocol::{Failure, GhCommand, Notice, Response};
use serde::Deserialize;

use crate::config::Config;
use crate::git::cli;
use crate::review::run::{Ran, gh_ran};
use crate::shared::Shared;
use crate::{projects, spawn, store};

/// The local table's key for the owner used last.
const LAST_OWNER: &str = "gh.last_owner";

/// How many repositories the dialog lists, at most.
const REPOSITORIES: usize = 1000;

/// How many repositories one `user/repos` page holds, GitHub's most.
const PAGE: usize = 100;

/// The longest name GitHub takes for a repository.
const NAME_MAX: usize = 100;

/// The first commit's message.
const FIRST_COMMIT: &str = "Initial commit";

/// Runs `gh` with `args`, in `dir` when given, with review's deadline.
async fn gh<I, S>(config: &Config, dir: Option<&Path>, args: I) -> Result<Ran, Failure>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    gh_ran(config, dir, args).await.map_err(|error| {
        tracing::warn!(%error, gh = %config.gh.display(), "couldn't start gh");
        Failure::GhUnavailable
    })
}

/// `output`'s standard output when it exited 0.
fn succeeded(output: Ran) -> Result<Vec<u8>, Failure> {
    if output.succeeded() {
        return Ok(output.stdout);
    }
    tracing::warn!(
        status = ?output.status,
        stderr = %output.stderr.trim(),
        "gh failed"
    );
    Err(Failure::GhFailed {
        command: GhCommand::ApiUser,
        status: output.status,
    })
}

fn parse<T: for<'de> Deserialize<'de>>(json: &[u8]) -> Result<T, Failure> {
    serde_json::from_slice(json).map_err(|error| {
        tracing::warn!(%error, "gh printed something that isn't what was asked for");
        Failure::GhFailed {
            command: GhCommand::ApiUser,
            status: Some(0),
        }
    })
}

#[derive(Deserialize)]
struct User {
    login: String,
}

#[derive(Deserialize)]
struct Membership {
    organization: User,
    role: String,
    state: String,
}

#[derive(Deserialize)]
struct Organization {
    members_can_create_repositories: Option<bool>,
}

/// The owners → `GhOwners`.
///
/// # Errors
///
/// `gh_unavailable`, `gh_failed`.
pub(crate) async fn owners(shared: &Arc<Shared>) -> Result<Response, Failure> {
    let config = &shared.config;
    let user: User = parse(&succeeded(gh(config, None, ["api", "user"]).await?)?)?;
    let memberships: Vec<Membership> = parse(&succeeded(
        gh(config, None, ["api", "--paginate", "user/memberships/orgs"]).await?,
    )?)?;
    let mut owners = vec![GhOwner {
        login: user.login,
        kind: OwnerKind::User,
        blocked: None,
    }];
    let mut organizations: Vec<GhOwner> = Vec::new();
    for membership in memberships.into_iter().filter(|m| m.state == "active") {
        let login = membership.organization.login;
        let blocked = if membership.role == "admin" {
            None
        } else {
            blocked(config, &login).await
        };
        organizations.push(GhOwner {
            login,
            kind: OwnerKind::Organization,
            blocked,
        });
    }
    organizations.sort_by_key(|owner| owner.login.to_lowercase());
    owners.extend(organizations);
    let last = shared
        .state
        .store()
        .read(|connection| store::local_setting(connection, LAST_OWNER))
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "couldn't read the last GitHub owner");
            None
        })
        .filter(|last| owners.iter().any(|owner| owner.login == *last));
    Ok(Response::Settings(SettingsResponse::GhOwners {
        owners,
        last,
    }))
}

/// Why a member who isn't an admin can't create repositories in
/// `organization`, if they can't.
async fn blocked(config: &Config, organization: &str) -> Option<OwnerBlock> {
    let path = format!("orgs/{organization}");
    let output = gh(config, None, ["api", path.as_str()]).await.ok()?;
    if !output.succeeded() {
        return output
            .stderr
            .contains("403")
            .then_some(OwnerBlock::NoAccess);
    }
    let organization: Organization = serde_json::from_slice(&output.stdout).ok()?;
    (organization.members_can_create_repositories == Some(false)).then_some(OwnerBlock::OwnersOnly)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    name_with_owner: String,
    description: Option<String>,
    is_private: bool,
    updated_at: Option<String>,
}

/// One repository as `GET user/repos` gives it.
#[derive(Deserialize)]
struct Reachable {
    full_name: String,
    description: Option<String>,
    private: bool,
    updated_at: Option<String>,
}

/// `owner`'s repositories, or every one the user reaches → `GhRepositories`.
///
/// # Errors
///
/// `gh_unavailable`, `gh_failed`; `invalid_request` for an owner `gh`
/// would read as an option.
pub(crate) async fn repositories(
    shared: &Arc<Shared>,
    owner: Option<String>,
) -> Result<Response, Failure> {
    if owner.as_deref().is_some_and(|owner| owner.starts_with('-')) {
        return Err(Failure::InvalidRequest {
            field: "owner".to_owned(),
        });
    }
    let mut repositories = match owner {
        Some(owner) => owned(&shared.config, &owner).await?,
        None => reachable(&shared.config).await?,
    };
    // ISO 8601 times sort as text.
    repositories.sort_by(|one, two| two.updated_at.cmp(&one.updated_at));
    Ok(Response::Settings(SettingsResponse::GhRepositories {
        repositories,
    }))
}

/// `owner`'s repositories, from `gh repo list <owner>`.
async fn owned(config: &Config, owner: &str) -> Result<Vec<GhRepo>, Failure> {
    let limit = REPOSITORIES.to_string();
    let args = [
        "repo",
        "list",
        owner,
        "--json",
        "nameWithOwner,description,isPrivate,updatedAt",
        "--limit",
        limit.as_str(),
    ];
    let listed: Vec<Listed> = parse(&succeeded(gh(config, None, args).await?)?)?;
    Ok(listed
        .into_iter()
        .map(|listed| GhRepo {
            name_with_owner: listed.name_with_owner,
            description: described(listed.description),
            private: listed.is_private,
            updated_at: listed.updated_at,
        })
        .collect())
}

/// Every repository the user reaches, their own, their organizations' and
/// those they collaborate on, newest updated first. `gh repo list` with no
/// owner lists only the user's own, so this reads `user/repos` a page at a
/// time and stops at a short page or at `REPOSITORIES`.
async fn reachable(config: &Config) -> Result<Vec<GhRepo>, Failure> {
    let mut repositories = Vec::new();
    for page in 1..=REPOSITORIES.div_ceil(PAGE) {
        let path = format!(
            "user/repos?affiliation=owner,collaborator,organization_member\
             &sort=updated&per_page={PAGE}&page={page}"
        );
        let listed: Vec<Reachable> =
            parse(&succeeded(gh(config, None, ["api", path.as_str()]).await?)?)?;
        let short = listed.len() < PAGE;
        repositories.extend(listed.into_iter().map(|listed| GhRepo {
            name_with_owner: listed.full_name,
            description: described(listed.description),
            private: listed.private,
            updated_at: listed.updated_at,
        }));
        if short {
            break;
        }
    }
    Ok(repositories)
}

/// A description worth showing: none when GitHub's is blank.
fn described(description: Option<String>) -> Option<String> {
    description.filter(|text| !text.trim().is_empty())
}

/// `name` as a repository's name, which is the folder's too.
fn repository_name(name: &str) -> Result<&str, Failure> {
    let invalid = |problem| Err(Failure::InvalidName { problem });
    let name = name.trim();
    if name.is_empty() {
        return invalid(NameProblem::Empty);
    }
    if name.len() > NAME_MAX {
        return invalid(NameProblem::TooLong);
    }
    if name.starts_with('.') {
        return invalid(NameProblem::LeadingDot);
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return invalid(NameProblem::Disallowed);
    }
    Ok(name)
}

/// A new Project named `name` in `parent`, or `<root>/repos/`, published
/// under `owner` on `target` (GitHub when absent) → `ProjectCreated`.
///
/// # Errors
///
/// `invalid_name`, `destination_exists`, `forbidden_place`, `internal`
/// when `git` couldn't make the repository.
pub(crate) async fn create(
    shared: &Arc<Shared>,
    name: String,
    parent: Option<PathBuf>,
    owner: Option<String>,
    target: Option<ensemblr_protocol::settings::ForgeTarget>,
) -> Result<Response, Failure> {
    let name = repository_name(&name)?;
    let parent = parent.unwrap_or_else(|| shared.config.places.repos());
    if !parent.is_absolute() {
        return Err(Failure::InvalidRequest {
            field: "parent".to_owned(),
        });
    }
    if owner.as_deref().is_some_and(|owner| owner.starts_with('-')) {
        return Err(Failure::InvalidRequest {
            field: "owner".to_owned(),
        });
    }
    let destination = parent.join(name);
    if let Some(path) = projects::forbidden(&destination, &shared.config.isolation) {
        return Err(Failure::ForbiddenPlace { path });
    }
    make_folder(&parent, &destination)?;
    if let Err(error) = initialize(&shared.config, &destination).await {
        let _gone = std::fs::remove_dir_all(&destination);
        return Err(error);
    }
    let mut notices = Vec::new();
    if let Some(owner) = owner {
        let gitlab = target
            .as_ref()
            .filter(|target| target.forge == ensemblr_core::forge::Forge::Gitlab);
        let published = match gitlab {
            Some(target) => publish_gitlab(shared, &destination, &target.host, &owner, name).await,
            None => publish(&shared.config, &destination, &owner, name).await,
        };
        match published {
            Ok(()) => {
                if let Some(target) = gitlab {
                    let key = format!("glab.{}.last_owner", target.host);
                    if let Err(error) = shared
                        .state
                        .store()
                        .local(|sql| store::put_local_setting(sql, &key, Some(&owner)))
                    {
                        tracing::warn!(%error, "couldn't keep the last GitLab owner");
                    }
                } else {
                    remember(shared, &owner);
                }
            }
            Err(reason) => {
                notices.push(Notice::Settings(SettingsNotice::PublishSkipped { reason }));
            }
        }
    }
    match projects::add(shared, destination).await? {
        Response::Project { project } => Ok(Response::Settings(SettingsResponse::ProjectCreated {
            project,
            notices,
        })),
        _ => Err(Failure::Internal),
    }
}

/// Makes `destination` under `parent`, refusing one that exists, even one
/// made a moment ago by another request.
fn make_folder(parent: &Path, destination: &Path) -> Result<(), Failure> {
    let made = std::fs::create_dir_all(parent).and_then(|()| std::fs::create_dir(destination));
    match made {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => Err(Failure::DestinationExists {
            path: destination.to_owned(),
        }),
        Err(error) => {
            tracing::warn!(%error, path = %destination.display(), "couldn't make the new Project's folder");
            Err(Failure::Internal)
        }
    }
}

/// `git init` in the new folder `destination`, then one empty commit.
async fn initialize(config: &Config, destination: &Path) -> Result<(), Failure> {
    let steps: [&[&str]; 2] = [
        &["init", "--quiet", "--initial-branch=master"],
        &["commit", "--quiet", "--allow-empty", "-m", FIRST_COMMIT],
    ];
    for args in steps {
        let mut command = cli::git(config, destination, &[]);
        command.args(args);
        let output = command.output().await.map_err(|error| {
            tracing::warn!(%error, "couldn't start git");
            Failure::Internal
        })?;
        if !output.status.success() {
            tracing::warn!(
                ?args,
                status = ?output.status.code(),
                stderr = %String::from_utf8_lossy(&output.stderr).trim(),
                "git couldn't make the new Project"
            );
            return Err(Failure::Internal);
        }
    }
    Ok(())
}

/// Publishes `destination` as the private GitHub repository `owner`/`name` using
/// `config`; returns success or the classified creation or push failure.
async fn publish(
    config: &Config,
    destination: &Path,
    owner: &str,
    name: &str,
) -> Result<(), PublishProblem> {
    let repository = format!("{owner}/{name}");
    let args = [
        "repo",
        "create",
        repository.as_str(),
        "--private",
        "--source",
        ".",
        "--push",
    ];
    let mut command = spawn::command(config, &config.gh);
    command.args(args).current_dir(destination);
    let output = match command.output().await {
        Ok(output) => output,
        Err(error) if error.kind() == ErrorKind::NotFound => return Err(PublishProblem::GhMissing),
        Err(error) => {
            tracing::warn!(%error, "couldn't start gh to publish");
            return Err(PublishProblem::Failed);
        }
    };
    if output.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    tracing::warn!(status = ?output.status.code(), stderr = %said.trim(), "gh repo create failed");
    Err(if said.contains("gh auth login") {
        PublishProblem::GhSignedOut
    } else if said.contains("403") {
        PublishProblem::OwnerRefused
    } else {
        PublishProblem::Failed
    })
}

/// Keeps `owner` as the one used last.
fn remember(shared: &Shared, owner: &str) {
    let kept = shared
        .state
        .store()
        .local(|sql| store::put_local_setting(sql, LAST_OWNER, Some(owner)));
    if let Err(error) = kept {
        tracing::warn!(%error, "couldn't keep the last GitHub owner");
    }
}

/// Whether `host` is a bare host name: no port, user information or path.
///
/// # Parameters
/// - `host`: the GitLab host as the app named it.
///
/// # Returns
/// Whether `https://<host>/` parses back to exactly that host.
pub(crate) fn is_bare_host(host: &str) -> bool {
    url::Url::parse(&format!("https://{host}/")).is_ok_and(|parsed| {
        parsed.host_str() == Some(host)
            && parsed.port().is_none()
            && parsed.username().is_empty()
            && parsed.path() == "/"
    })
}

/// Reads JSON from `host` and `path`, returning a typed API failure on rejection.
pub(crate) async fn gitlab_json<T: serde::de::DeserializeOwned>(
    shared: &Shared,
    host: &str,
    path: &str,
) -> Result<T, Failure> {
    if !is_bare_host(host) {
        return Err(Failure::InvalidRequest {
            field: "host".to_owned(),
        });
    }
    let answer = crate::glab::api(&shared.config, host, "GET", path, &[], None).await?;
    if !answer.ok() {
        return Err(Failure::GlabFailed {
            command: ensemblr_protocol::GlabCommand::Api,
            status: Some(i32::from(answer.status)),
        });
    }
    serde_json::from_slice(&answer.body).map_err(|_| Failure::GlabFailed {
        command: ensemblr_protocol::GlabCommand::Api,
        status: Some(0),
    })
}

/// Reads `key` of a JSON object as a string.
///
/// # Arguments
///
/// * `value` - The JSON value to read from.
/// * `key` - The object key.
///
/// # Returns
///
/// The string, or `None` when the key is missing or not a string.
fn str_field<'a>(value: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(serde_json::Value::as_str)
}

/// Finds the display name GitLab gives the user's own namespace.
///
/// # Arguments
///
/// * `shared` - The daemon's shared state.
/// * `host` - The GitLab host.
/// * `username` - The user's path.
///
/// # Returns
///
/// The namespace name, or `None` when no namespace carries one.
async fn user_namespace_name(
    shared: &Arc<Shared>,
    host: &str,
    username: &str,
) -> Result<Option<String>, Failure> {
    let mut found = None;
    for page in 1..=REPOSITORIES.div_ceil(PAGE) {
        let namespaces: Vec<serde_json::Value> = gitlab_json(
            shared,
            host,
            &format!("namespaces?per_page={PAGE}&page={page}"),
        )
        .await?;
        let short = namespaces.len() < PAGE;
        for namespace in &namespaces {
            if str_field(namespace, "kind") == Some("user")
                && str_field(namespace, "full_path") == Some(username)
                && let Some(name) = str_field(namespace, "name")
            {
                found = Some(name.to_owned());
            }
        }
        if short {
            break;
        }
    }
    Ok(found)
}

/// Decides whether a member of `group` at access `level` may create projects
/// there. `noone` blocks everyone but admins, which GitLab refuses to Owners.
///
/// # Arguments
///
/// * `level` - The user's access level in the group: 30, 40 or 50.
/// * `group` - The group's entry of the group list, which carries
///   `project_creation_level`.
///
/// # Returns
///
/// `Some(OwnersOnly)` when `level` is below what the group requires.
fn creation_block(level: u64, group: &serde_json::Value) -> Option<OwnerBlock> {
    let required = match str_field(group, "project_creation_level") {
        Some("developer") => 30,
        Some("maintainer") => 40,
        Some("owner") => 50,
        _ => u64::MAX,
    };
    (level < required).then_some(OwnerBlock::OwnersOnly)
}

/// The paths of the groups where the user has at least access `level`, from
/// `groups?min_access_level=<level>`.
///
/// # Errors
///
/// What [`gitlab_json`] returns.
async fn group_paths(
    shared: &Arc<Shared>,
    host: &str,
    level: u32,
) -> Result<std::collections::HashSet<String>, Failure> {
    let mut paths = std::collections::HashSet::new();
    for page in 1..=REPOSITORIES.div_ceil(PAGE) {
        let groups: Vec<serde_json::Value> = gitlab_json(
            shared,
            host,
            &format!(
                "groups?min_access_level={level}&all_available=false&per_page={PAGE}&page={page}"
            ),
        )
        .await?;
        let short = groups.len() < PAGE;
        paths.extend(
            groups
                .iter()
                .filter_map(|group| str_field(group, "full_path").map(str::to_owned)),
        );
        if short {
            break;
        }
    }
    Ok(paths)
}

/// Builds the owner entry for one group.
///
/// # Arguments
///
/// * `group` - One entry of the user's group list.
/// * `level` - The user's access level in it.
///
/// # Returns
///
/// The group as a `ForgeOwner`, blocked when its creation level is above `level`.
fn group_owner(
    group: &serde_json::Value,
    level: u64,
) -> Result<ensemblr_protocol::settings::ForgeOwner, Failure> {
    use ensemblr_protocol::settings::{ForgeOwner, ForgeOwnerKind};
    let path = str_field(group, "full_path").ok_or(Failure::Internal)?;
    Ok(ForgeOwner {
        name: str_field(group, "name").unwrap_or(path).to_owned(),
        path: path.to_owned(),
        kind: ForgeOwnerKind::Group,
        blocked: creation_block(level, group),
    })
}

/// Lists the groups where the user is at least a developer, as owners. The
/// user's level in each comes from two more lists (maintainer and above,
/// owner), not a call per group.
///
/// # Arguments
///
/// * `shared` - The daemon's shared state.
/// * `host` - The GitLab host.
///
/// # Returns
///
/// One `ForgeOwner` per group, in listing order.
async fn group_owners(
    shared: &Arc<Shared>,
    host: &str,
) -> Result<Vec<ensemblr_protocol::settings::ForgeOwner>, Failure> {
    let maintainers = group_paths(shared, host, 40).await?;
    let owners = group_paths(shared, host, 50).await?;
    let level_of = |group: &serde_json::Value| {
        let path = str_field(group, "full_path").unwrap_or_default();
        if owners.contains(path) {
            50
        } else if maintainers.contains(path) {
            40
        } else {
            30
        }
    };
    let mut found = Vec::new();
    for page in 1..=REPOSITORIES.div_ceil(PAGE) {
        let groups: Vec<serde_json::Value> = gitlab_json(
            shared,
            host,
            &format!("groups?min_access_level=30&all_available=false&per_page={PAGE}&page={page}"),
        )
        .await?;
        let short = groups.len() < PAGE;
        for group in &groups {
            found.push(group_owner(group, level_of(group))?);
        }
        if short {
            break;
        }
    }
    Ok(found)
}

/// GitHub's owners in the forge-neutral shape → `ForgeOwners`: the user,
/// then each organization, named by their login.
///
/// # Errors
///
/// What [`owners`] returns.
pub(crate) async fn github_forge_owners(shared: &Arc<Shared>) -> Result<Response, Failure> {
    use ensemblr_protocol::settings::{ForgeOwner, ForgeOwnerKind};
    match owners(shared).await? {
        Response::Settings(SettingsResponse::GhOwners { owners, last }) => {
            let owners = owners
                .into_iter()
                .map(|owner| ForgeOwner {
                    name: owner.login.clone(),
                    path: owner.login,
                    kind: match owner.kind {
                        OwnerKind::User => ForgeOwnerKind::User,
                        OwnerKind::Organization => ForgeOwnerKind::Group,
                    },
                    blocked: owner.blocked,
                })
                .collect();
            Ok(Response::Settings(SettingsResponse::ForgeOwners {
                owners,
                last,
            }))
        }
        other => Ok(other),
    }
}

/// GitHub's repositories in the forge-neutral shape → `ForgeRepositories`.
/// GitHub has no `internal` repositories here: a private one is `Private`.
///
/// # Errors
///
/// What [`repositories`] returns.
pub(crate) async fn github_forge_repositories(
    shared: &Arc<Shared>,
    owner: Option<String>,
) -> Result<Response, Failure> {
    use ensemblr_protocol::settings::{ForgeRepoInfo, ForgeVisibility};
    match repositories(shared, owner).await? {
        Response::Settings(SettingsResponse::GhRepositories { repositories }) => {
            let repositories = repositories
                .into_iter()
                .map(|repo| ForgeRepoInfo {
                    path: repo.name_with_owner,
                    description: repo.description,
                    visibility: if repo.private {
                        ForgeVisibility::Private
                    } else {
                        ForgeVisibility::Public
                    },
                    updated_at: repo.updated_at,
                })
                .collect();
            Ok(Response::Settings(SettingsResponse::ForgeRepositories {
                repositories,
            }))
        }
        other => Ok(other),
    }
}

/// Lists creation namespaces on `host`, returning the user and groups with their permission blocks.
pub(crate) async fn forge_owners(shared: &Arc<Shared>, host: String) -> Result<Response, Failure> {
    use ensemblr_protocol::settings::{ForgeOwner, ForgeOwnerKind};
    let user: serde_json::Value = gitlab_json(shared, &host, "user").await?;
    let username = str_field(&user, "username")
        .ok_or(Failure::Internal)?
        .to_owned();
    let name = match user_namespace_name(shared, &host, &username).await? {
        Some(name) => name,
        None => str_field(&user, "name").unwrap_or(&username).to_owned(),
    };
    let mut owners = vec![ForgeOwner {
        path: username,
        name,
        kind: ForgeOwnerKind::User,
        blocked: None,
    }];
    owners.extend(group_owners(shared, &host).await?);
    let key = format!("glab.{host}.last_owner");
    let last = shared
        .state
        .store()
        .read(|sql| store::local_setting(sql, &key))
        .map_err(|_| Failure::Internal)?
        .filter(|last| owners.iter().any(|owner| owner.path == *last));
    Ok(Response::Settings(SettingsResponse::ForgeOwners {
        owners,
        last,
    }))
}

/// Lists visible projects on `host`, optionally restricted to the namespace `owner`.
pub(crate) async fn forge_repositories(
    shared: &Arc<Shared>,
    host: String,
    owner: Option<String>,
) -> Result<Response, Failure> {
    use ensemblr_protocol::settings::{ForgeRepoInfo, ForgeVisibility};
    let mut repositories = Vec::new();
    for page in 1..=REPOSITORIES.div_ceil(PAGE) {
        let listed: Vec<serde_json::Value> = gitlab_json(shared, &host, &format!("projects?membership=true&order_by=last_activity_at&sort=desc&per_page={PAGE}&page={page}")).await?;
        let short = listed.len() < PAGE;
        repositories.extend(listed.into_iter().filter_map(|project| {
            let path = str_field(&project, "path_with_namespace")?;
            if owner.as_ref().is_some_and(|owner| {
                path.rsplit_once('/')
                    .is_none_or(|(namespace, _)| namespace != owner)
            }) {
                return None;
            }
            Some(ForgeRepoInfo {
                path: path.to_owned(),
                description: described(str_field(&project, "description").map(str::to_owned)),
                visibility: match str_field(&project, "visibility") {
                    Some("public") => ForgeVisibility::Public,
                    Some("internal") => ForgeVisibility::Internal,
                    _ => ForgeVisibility::Private,
                },
                updated_at: str_field(&project, "last_activity_at").map(str::to_owned),
            })
        }));
        if short {
            break;
        }
    }
    Ok(Response::Settings(SettingsResponse::ForgeRepositories {
        repositories,
    }))
}

/// Uses `shared` to create the private GitLab repository `owner`/`name` on `host`,
/// then pushes `destination`'s initial commit. Returns success or a publish failure.
async fn publish_gitlab(
    shared: &Shared,
    destination: &Path,
    host: &str,
    owner: &str,
    name: &str,
) -> Result<(), PublishProblem> {
    let search =
        url::form_urlencoded::byte_serialize(owner.rsplit('/').next().unwrap_or(owner).as_bytes())
            .collect::<String>();
    let mut namespace = None;
    for page in 1..=REPOSITORIES.div_ceil(PAGE) {
        let namespaces: Vec<serde_json::Value> = gitlab_json(
            shared,
            host,
            &format!("namespaces?search={search}&per_page={PAGE}&page={page}"),
        )
        .await
        .map_err(|error| {
            if matches!(error, Failure::GlabUnavailable) {
                PublishProblem::GlabMissing
            } else {
                PublishProblem::GlabFailed
            }
        })?;
        let short = namespaces.len() < PAGE;
        namespace = namespaces
            .iter()
            .find(|namespace| str_field(namespace, "full_path") == Some(owner))
            .and_then(|namespace| namespace.get("id").and_then(serde_json::Value::as_u64))
            .or(namespace);
        if namespace.is_some() || short {
            break;
        }
    }
    let namespace = namespace.ok_or(PublishProblem::OwnerRefused)?.to_string();
    let answer = crate::glab::api(
        &shared.config,
        host,
        "POST",
        "projects",
        &[
            ("name", name),
            ("path", name),
            ("namespace_id", &namespace),
            ("visibility", "private"),
            ("initialize_with_readme", "false"),
        ],
        None,
    )
    .await
    .map_err(|_| PublishProblem::GlabFailed)?;
    if !answer.ok() {
        return Err(if answer.status == 403 {
            PublishProblem::OwnerRefused
        } else {
            PublishProblem::GlabFailed
        });
    }
    let project: serde_json::Value =
        serde_json::from_slice(&answer.body).map_err(|_| PublishProblem::GlabFailed)?;
    let mut command = spawn::command(&shared.config, &shared.config.glab);
    crate::glab::scope_tokens(&shared.config, &mut command, Some(host));
    command.args(["config", "get", "git_protocol", "--host", host]);
    let https = tokio::time::timeout(std::time::Duration::from_secs(45), command.output())
        .await
        .ok()
        .and_then(Result::ok)
        .filter(|output| output.status.success())
        .is_some_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "https");
    let remote = str_field(
        &project,
        if https {
            "http_url_to_repo"
        } else {
            "ssh_url_to_repo"
        },
    )
    .ok_or(PublishProblem::GlabFailed)?;
    for args in [
        vec!["remote", "add", "origin", remote],
        vec!["push", "--set-upstream", "origin", "HEAD"],
    ] {
        let output = cli::git(&shared.config, destination, &[])
            .args(args)
            .output()
            .await
            .map_err(|_| PublishProblem::GlabFailed)?;
        if !output.status.success() {
            return Err(PublishProblem::GlabFailed);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::NameProblem;
    use ensemblr_protocol::Failure;

    use super::{make_folder, repository_name};

    #[test]
    fn a_folder_made_meanwhile_is_refused_not_taken_over() {
        let temp = tempfile::tempdir().unwrap();
        let parent = temp.path().join("repos");
        let destination = parent.join("app");

        let first = make_folder(&parent, &destination);
        let second = make_folder(&parent, &destination);

        assert_eq!(first, Ok(()));
        assert_eq!(
            second,
            Err(Failure::DestinationExists {
                path: destination.clone()
            })
        );
    }

    #[test]
    fn a_repository_name_is_one_github_takes() {
        assert_eq!(repository_name(" my-app.v2 "), Ok("my-app.v2"));
        let problem = |name: &str| match repository_name(name) {
            Err(Failure::InvalidName { problem }) => Some(problem),
            _ => None,
        };
        assert_eq!(problem("  "), Some(NameProblem::Empty));
        assert_eq!(problem(".hidden"), Some(NameProblem::LeadingDot));
        assert_eq!(problem("a/b"), Some(NameProblem::Disallowed));
        assert_eq!(problem(&"a".repeat(101)), Some(NameProblem::TooLong));
    }
}
