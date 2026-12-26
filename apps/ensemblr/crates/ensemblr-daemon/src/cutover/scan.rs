//! A bounded, deterministic and read-only scan of the legacy places.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use ensemblr_core::cutover::{
    ConfigDigest, CutoverFacts, CutoverNotMigrated, CutoverPath, CutoverPathProblem, CutoverPlaces,
    CutoverPlan, CutoverProject, CutoverSession, CutoverSkip, CutoverSkipReason, CutoverVerdict,
    CutoverWorkspace, NotMigratedKind,
};
use ensemblr_core::root::ManagedDir;
use ensemblr_core::{HarnessId, ProjectId};
use ensemblr_harness::{DiscoveryBudget, DiscoveryError, DiscoveryLimits, DiscoveryOverflow};
use ensemblr_protocol::{CutoverFailure, CutoverResource, CutoverScanProblem, Failure};

use crate::config::Config;
use crate::projects;
use crate::root::ConfirmedRoot;
use crate::shared::Shared;

use super::{evidence, settings::Transfer};

const CONFIG_BYTES_MAX: u64 = 1024 * 1024;
const DIRECTORY_ENTRIES_MAX: u64 = 10_000;
const HARNESS_ENTRIES_MAX: u64 = 100_000;
const HARNESS_BYTES_MAX: u64 = 16 * 1024 * 1024 * 1024;
const HARNESS_RESULTS_MAX: u64 = 10_000;
const GIT_OUTPUT_BYTES_MAX: usize = 64 * 1024;
const GIT_POLL_INTERVAL: Duration = Duration::from_millis(5);

#[derive(Debug, Clone, PartialEq, Eq)]
struct GitFacts {
    top: PathBuf,
    common: PathBuf,
    git_dir: PathBuf,
    branch: Option<String>,
    head: String,
    remote: Option<String>,
}

#[derive(Debug, Clone)]
struct WorkspaceFound {
    project: String,
    source: PathBuf,
    common: PathBuf,
    name: String,
    branch: String,
    head: String,
}

struct ScanBasis {
    repos: Option<PathBuf>,
    worktree_root: Option<PathBuf>,
    config_bytes: Vec<u8>,
    transfer: Transfer,
    places: CutoverPlaces,
    confirmed: ConfirmedRoot,
}

type ProjectScan = (Vec<CutoverProject>, BTreeMap<PathBuf, Option<ProjectId>>);

#[derive(Debug, Clone)]
enum SessionClaim {
    Existing(PathBuf),
    Planned(PathBuf),
}

#[derive(Debug, Default)]
struct EntryBudget {
    entries: u64,
}

#[derive(Debug)]
struct GitCommandOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
}

#[derive(Debug)]
enum GitCommandError {
    Io(io::Error),
    Timeout,
    OutputOverflow,
}

#[derive(Debug, Clone, Copy)]
enum PipeSignal {
    Done,
    ReadError,
    OutputOverflow,
}

impl EntryBudget {
    fn add(&mut self, count: usize) -> Result<(), Failure> {
        self.entries = self
            .entries
            .checked_add(u64::try_from(count).map_err(|_| directory_overflow())?)
            .ok_or_else(directory_overflow)?;
        if self.entries > DIRECTORY_ENTRIES_MAX {
            return Err(directory_overflow());
        }
        Ok(())
    }
}

/// Builds a canonical, read-only cutover plan from this daemon’s source and state.
pub(super) fn plan(
    shared: &Shared,
    root: &Path,
) -> Result<(CutoverPlan, Transfer, ConfirmedRoot), Failure> {
    let ScanBasis {
        repos,
        worktree_root,
        config_bytes,
        transfer,
        places,
        confirmed,
    } = scan_basis(shared, root)?;
    let mut skips = Vec::new();
    let mut budget = EntryBudget::default();
    let mut repositories = repos.as_deref().map_or_else(
        || Ok(BTreeMap::new()),
        |repos| repositories(&shared.config, repos, &mut budget, &mut skips),
    )?;
    let mut discovered_workspaces = worktree_root.as_deref().map_or_else(
        || Ok(Vec::new()),
        |root| workspace_facts(&shared.config, root, &mut budget, &mut skips),
    )?;
    infer_external_projects(&shared.config, &mut repositories, &discovered_workspaces)?;
    assign_projects(&repositories, &mut discovered_workspaces, &mut skips);
    let (projects, project_ids) = projects(shared, repositories)?;
    let workspaces = workspaces(shared, discovered_workspaces, &project_ids, &mut skips)?;
    let sessions = sessions(shared, &workspaces)?;
    let facts = CutoverFacts {
        places,
        root_identity: confirmed.identity(),
        config_digest: ConfigDigest::of(&config_bytes),
        config: transfer.keys.clone(),
        projects,
        workspaces,
        sessions,
        skips,
        not_migrated: [
            NotMigratedKind::Board,
            NotMigratedKind::Pins,
            NotMigratedKind::ChatTabs,
            NotMigratedKind::UiPreferences,
        ]
        .into_iter()
        .map(|kind| CutoverNotMigrated { kind, count: None })
        .collect(),
    };
    CutoverPlan::from_facts(facts)
        .map(|plan| (plan, transfer, confirmed))
        .map_err(|error| {
            tracing::error!(%error, "couldn't fingerprint the cutover scan");
            Failure::Internal
        })
}

/// Captures the confirmed root and reads the config for the scan.
fn scan_basis(shared: &Shared, root: &Path) -> Result<ScanBasis, Failure> {
    let config = &shared.config;
    let source_root = container(root, None)?;
    let confirmed = ConfirmedRoot::capture(root)?;
    confirmed.verify(&source_root)?;
    let source_config = evidence::config_dir(config);
    let repos = optional_container(&source_root.join("repos"), Some(&source_root))?;
    let worktree_root = optional_container(&source_root.join("workspaces"), Some(&source_root))?;
    for dir in [ManagedDir::Worktrees, ManagedDir::ArchivedContexts] {
        optional_container(&source_root.join(dir.name()), Some(&source_root))?;
    }
    crate::root::validate(&source_root, &config.isolation, true)?;
    let places = cutover_places(config, &source_root, &source_config)?;
    let config_bytes = evidence::config_bytes(config)?;
    let transfer = Transfer::plan(config, &config_bytes)?;
    Ok(ScanBasis {
        repos,
        worktree_root,
        config_bytes,
        transfer,
        places,
        confirmed,
    })
}

/// Refuses any existing managed container under `root` that is not a real directory.
pub(crate) fn validate_managed(root: &Path) -> Result<(), Failure> {
    for dir in ManagedDir::ALL {
        optional_container(&root.join(dir.name()), Some(root))?;
    }
    Ok(())
}

/// Reads bounded bytes from the regular file reached by `config_file`.
/// Opening a pipe never blocks. A missing file returns `None`.
pub(super) fn legacy_config(config_file: &Path) -> Result<Option<Vec<u8>>, Failure> {
    match crate::files::read_small(config_file, CONFIG_BYTES_MAX) {
        Ok(Some(bytes)) => Ok(Some(bytes)),
        Ok(None) => Err(unsafe_source(CutoverPathProblem::NotDirectory)),
        Err(error)
            if error.kind() == io::ErrorKind::NotFound
                && config_file.symlink_metadata().is_err_and(|metadata_error| {
                    metadata_error.kind() == io::ErrorKind::NotFound
                }) =>
        {
            Ok(None)
        }
        Err(error) if error.kind() == io::ErrorKind::FileTooLarge => {
            Err(resource_limit(CutoverResource::ConfigBytes))
        }
        Err(error) => Err(scan_error(
            CutoverScanProblem::ConfigRead,
            config_file,
            &error,
        )),
    }
}

/// Describes the legacy root and config, and the daemon places that receive the result.
///
/// The config paths may be aliases. Managed Workspace containers use the stricter scan checks.
fn cutover_places(
    config: &Config,
    source_root: &Path,
    source_config: &Path,
) -> Result<CutoverPlaces, Failure> {
    let source_config = ensemblr_protocol::places::physical(source_config);
    let destination_config = ensemblr_protocol::places::physical(&config.places.config_dir);
    Ok(CutoverPlaces {
        source_root: path(source_root)?,
        source_config: path(&optional_container(&source_config, None)?.unwrap_or(source_config))?,
        destination_root: path(source_root)?,
        destination_config: path(&container(&destination_config, None)?)?,
        destination_data: path(&container(&config.places.data_dir, None)?)?,
    })
}

/// Scans root clones directly under `repos`, recording unsupported entries in `skips`.
fn repositories(
    config: &Config,
    repos: &Path,
    budget: &mut EntryBudget,
    skips: &mut Vec<CutoverSkip>,
) -> Result<BTreeMap<PathBuf, (String, GitFacts)>, Failure> {
    let mut found = BTreeMap::new();
    for entry in entries(repos, budget)? {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            skips.push(unsafe_skip(None, CutoverPathProblem::NonUtf8));
            continue;
        };
        let item = Some(format!("repos/{name}"));
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            skips.push(CutoverSkip {
                item,
                reason: CutoverSkipReason::NotDirectory,
            });
            continue;
        }
        let candidate = container(&entry.path(), Some(repos))?;
        match git_facts(config, &candidate)? {
            Some(facts)
                if facts.git_dir == facts.common
                    && facts.top == candidate
                    && candidate.parent() == Some(repos) =>
            {
                found.insert(facts.common.clone(), (name, facts));
            }
            _ => skips.push(CutoverSkip {
                item,
                reason: CutoverSkipReason::NotRepository,
            }),
        }
    }
    Ok(found)
}

fn workspace_facts(
    config: &Config,
    worktree_root: &Path,
    budget: &mut EntryBudget,
    skips: &mut Vec<CutoverSkip>,
) -> Result<Vec<WorkspaceFound>, Failure> {
    let mut found = Vec::new();
    for group in entries(worktree_root, budget)? {
        let Some(project) = group.file_name().to_str().map(str::to_owned) else {
            skips.push(unsafe_skip(None, CutoverPathProblem::NonUtf8));
            continue;
        };
        if !group.file_type().is_ok_and(|kind| kind.is_dir()) {
            skips.push(CutoverSkip {
                item: Some(format!("workspaces/{project}")),
                reason: CutoverSkipReason::NotDirectory,
            });
            continue;
        }
        let group = container(&group.path(), Some(worktree_root))?;
        for entry in entries(&group, budget)? {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                skips.push(unsafe_skip(None, CutoverPathProblem::NonUtf8));
                continue;
            };
            let item = Some(format!("workspaces/{project}/{name}"));
            if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                skips.push(CutoverSkip {
                    item,
                    reason: CutoverSkipReason::NotDirectory,
                });
                continue;
            }
            let candidate = container(&entry.path(), Some(&group))?;
            let Some(facts) = git_facts(config, &candidate)? else {
                skips.push(CutoverSkip {
                    item,
                    reason: CutoverSkipReason::BrokenWorktree,
                });
                continue;
            };
            if facts.top != candidate || candidate.parent() != Some(group.as_path()) {
                skips.push(CutoverSkip {
                    item,
                    reason: CutoverSkipReason::BrokenWorktree,
                });
                continue;
            }
            let Some(branch) = facts.branch else {
                skips.push(CutoverSkip {
                    item,
                    reason: CutoverSkipReason::BrokenWorktree,
                });
                continue;
            };
            found.push(WorkspaceFound {
                project: project.clone(),
                source: facts.top,
                common: facts.common,
                name,
                branch,
                head: facts.head,
            });
        }
    }
    Ok(found)
}

/// Adds main checkouts identified by the scanned Workspaces when `repositories` lacks them.
fn infer_external_projects(
    config: &Config,
    repositories: &mut BTreeMap<PathBuf, (String, GitFacts)>,
    workspaces: &[WorkspaceFound],
) -> Result<(), Failure> {
    for workspace in workspaces {
        if repositories.contains_key(&workspace.common) {
            continue;
        }
        let Some(candidate) = workspace.common.parent() else {
            continue;
        };
        if let Some(facts) = git_facts(config, candidate)?
            && facts.git_dir == facts.common
            && facts.common == workspace.common
            && same_file(&facts.top, candidate)
        {
            repositories.insert(workspace.common.clone(), (workspace.project.clone(), facts));
        }
    }
    Ok(())
}

fn assign_projects(
    repositories: &BTreeMap<PathBuf, (String, GitFacts)>,
    workspaces: &mut Vec<WorkspaceFound>,
    skips: &mut Vec<CutoverSkip>,
) {
    workspaces.retain(|workspace| {
        if repositories.contains_key(&workspace.common) {
            true
        } else {
            skips.push(CutoverSkip {
                item: Some(format!(
                    "workspaces/{}/{}",
                    workspace.project, workspace.name
                )),
                reason: CutoverSkipReason::NotRepository,
            });
            false
        }
    });
}

fn projects(
    shared: &Shared,
    repositories: BTreeMap<PathBuf, (String, GitFacts)>,
) -> Result<ProjectScan, Failure> {
    let records = shared.state.records();
    let mut ids = BTreeMap::new();
    let mut projects = Vec::with_capacity(repositories.len());
    for (common, (name, facts)) in repositories {
        let existing = records
            .projects
            .iter()
            .find_map(|(id, entry)| same_file(&entry.place.path, &facts.top).then_some(*id));
        ids.insert(common.clone(), existing);
        projects.push(CutoverProject {
            name,
            source: path(&facts.top)?,
            destination: path(&facts.top)?,
            remote: facts.remote,
            branch: facts.branch,
            head: Some(facts.head),
            common_dir: path(&common)?,
            verdict: existing.map_or(CutoverVerdict::Adopt, |_| CutoverVerdict::AlreadyPresent),
        });
    }
    Ok((projects, ids))
}

fn workspaces(
    shared: &Shared,
    mut found: Vec<WorkspaceFound>,
    project_ids: &BTreeMap<PathBuf, Option<ProjectId>>,
    skips: &mut Vec<CutoverSkip>,
) -> Result<Vec<CutoverWorkspace>, Failure> {
    found.sort_by(|one, two| one.source.cmp(&two.source));
    let records = shared.state.records();
    let mut source_branches = BTreeSet::new();
    let mut result = Vec::new();
    for found in found {
        let item = Some(format!("workspaces/{}/{}", found.project, found.name));
        if !source_branches.insert((found.common.clone(), found.branch.clone())) {
            skips.push(CutoverSkip {
                item,
                reason: CutoverSkipReason::BranchCollision,
            });
            continue;
        }
        let existing = records
            .workspaces
            .values()
            .find(|entry| same_file(&entry.place.path, &found.source));
        let collision = project_ids
            .get(&found.common)
            .copied()
            .flatten()
            .is_some_and(|project| {
                records.workspaces.values().any(|entry| {
                    entry.workspace.project == project
                        && entry.workspace.branch.as_str() == found.branch
                        && !same_file(&entry.place.path, &found.source)
                })
            });
        let verdict = if existing.is_some() {
            CutoverVerdict::AlreadyPresent
        } else if collision {
            CutoverVerdict::Skip {
                reason: CutoverSkipReason::BranchCollision,
            }
        } else {
            CutoverVerdict::Adopt
        };
        result.push(CutoverWorkspace {
            project: found.project,
            name: found.name,
            source: path(&found.source)?,
            destination: path(&found.source)?,
            branch: found.branch,
            head: found.head,
            common_dir: path(&found.common)?,
            verdict,
        });
    }
    Ok(result)
}

/// Discovers bounded Harness Session metadata in the daemon's configured homes,
/// consulting its existing Session claims for the reviewed `workspaces`.
fn sessions(
    shared: &Shared,
    workspaces: &[CutoverWorkspace],
) -> Result<Vec<CutoverSession>, Failure> {
    let limits = DiscoveryLimits {
        entries: HARNESS_ENTRIES_MAX,
        bytes: HARNESS_BYTES_MAX,
    };
    let mut budget = DiscoveryBudget::new(limits);
    let homes = &shared.config.harness_homes;
    let claude_home = homes.home.join(".claude");
    let codex_home = &homes.codex;
    let pi_home = &homes.pi;
    let claude = ensemblr_claude::transcripts_by_cwd(&claude_home, &mut budget)
        .map_err(|error| discovery_error(&claude_home, &error))?;
    let codex = ensemblr_codex::rollouts_by_cwd(codex_home, &mut budget)
        .map_err(|error| discovery_error(codex_home, &error))?;
    let pi = ensemblr_pi::sessions_by_cwd(pi_home, &mut budget)
        .map_err(|error| discovery_error(pi_home, &error))?;
    let result_count = index_count(&claude)
        .and_then(|count| count.checked_add(index_count(&codex)?))
        .and_then(|count| count.checked_add(index_count(&pi)?))
        .filter(|count| *count <= HARNESS_RESULTS_MAX)
        .ok_or_else(|| resource_limit(CutoverResource::HarnessResults))?;
    tracing::debug!(result_count, "indexed the legacy Harness Sessions");
    let records = shared.state.records();
    let mut claimed = BTreeMap::new();
    for entry in records.workspaces.values() {
        for session in entry.workspace.sessions.values() {
            if let Some(id) = session.harness_session {
                claimed
                    .entry((session.harness, id.to_string()))
                    .or_insert_with(|| SessionClaim::Existing(entry.place.path.clone()));
            }
        }
    }
    drop(records);
    let mut sessions = Vec::new();
    for workspace in workspaces.iter().filter(|workspace| {
        matches!(
            workspace.verdict,
            CutoverVerdict::Adopt | CutoverVerdict::AlreadyPresent
        )
    }) {
        let cwd = Path::new(workspace.source.as_str());
        add_sessions(
            &mut sessions,
            &mut claimed,
            workspace,
            cwd,
            HarnessId::ClaudeCode,
            claude
                .get(cwd)
                .into_iter()
                .flatten()
                .map(|session| session.id.to_string()),
        );
        add_sessions(
            &mut sessions,
            &mut claimed,
            workspace,
            cwd,
            HarnessId::Codex,
            codex
                .get(cwd)
                .into_iter()
                .flatten()
                .map(|session| session.id.to_string()),
        );
        add_sessions(
            &mut sessions,
            &mut claimed,
            workspace,
            cwd,
            HarnessId::Pi,
            pi.get(cwd)
                .into_iter()
                .flatten()
                .map(|session| session.id.to_string()),
        );
    }
    Ok(sessions)
}

fn index_count<T>(index: &BTreeMap<PathBuf, Vec<T>>) -> Option<u64> {
    index.values().try_fold(0_u64, |total, sessions| {
        total.checked_add(u64::try_from(sessions.len()).ok()?)
    })
}

fn add_sessions(
    sessions: &mut Vec<CutoverSession>,
    claimed: &mut BTreeMap<(HarnessId, String), SessionClaim>,
    workspace: &CutoverWorkspace,
    cwd: &Path,
    harness: HarnessId,
    ids: impl Iterator<Item = String>,
) {
    for id in ids {
        let key = (harness, id.clone());
        let verdict = match claimed.get(&key) {
            Some(SessionClaim::Existing(path)) if same_file(path, cwd) => {
                CutoverVerdict::AlreadyPresent
            }
            Some(SessionClaim::Planned(path)) if same_file(path, cwd) => continue,
            Some(SessionClaim::Existing(_) | SessionClaim::Planned(_)) => CutoverVerdict::Skip {
                reason: CutoverSkipReason::SessionCollision,
            },
            None => {
                claimed.insert(key, SessionClaim::Planned(cwd.to_owned()));
                CutoverVerdict::Adopt
            }
        };
        sessions.push(CutoverSession {
            project: workspace.project.clone(),
            workspace: workspace.name.clone(),
            harness,
            harness_session: id,
            verdict,
        });
    }
}

fn entries(path: &Path, budget: &mut EntryBudget) -> Result<Vec<fs::DirEntry>, Failure> {
    let directory = fs::read_dir(path)
        .map_err(|error| scan_error(CutoverScanProblem::DirectoryRead, path, &error))?;
    let mut entries = Vec::new();
    for entry in directory {
        let entry =
            entry.map_err(|error| scan_error(CutoverScanProblem::DirectoryRead, path, &error))?;
        budget.add(1)?;
        entries.push(entry);
    }
    entries.sort_by_key(fs::DirEntry::file_name);
    Ok(entries)
}

/// Reads the checkout and branch facts at `candidate` within the scan's Git limits.
fn git_facts(config: &Config, candidate: &Path) -> Result<Option<GitFacts>, Failure> {
    let Some(top) = git_path(config, candidate, &["rev-parse", "--show-toplevel"])? else {
        return Ok(None);
    };
    let Some(common) = git_path(
        config,
        candidate,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?
    else {
        return Ok(None);
    };
    let Some(git_dir) = git_path(config, candidate, &["rev-parse", "--absolute-git-dir"])? else {
        return Ok(None);
    };
    let Some(head) = git_line(config, candidate, &["rev-parse", "HEAD"])? else {
        return Ok(None);
    };
    let branch = git_line(config, candidate, &["symbolic-ref", "HEAD"])?
        .and_then(|reference| reference.strip_prefix("refs/heads/").map(str::to_owned));
    let remote = git_line(config, candidate, &["remote", "get-url", "origin"])?
        .and_then(|url| projects::github_repository(&url));
    Ok(Some(GitFacts {
        top: canonical(&top),
        common: canonical(&common),
        git_dir: canonical(&git_dir),
        branch,
        head,
        remote,
    }))
}

/// Rediscovers the reviewed Project within the scan's Git deadlines.
pub(crate) fn discover_project(
    config: &Config,
    project: &CutoverProject,
) -> Result<(crate::git::cli::Discovered, Option<String>), Failure> {
    let source = Path::new(project.source.as_str());
    let changed = || Failure::NotARepository {
        path: source.to_owned(),
    };
    if project.source != project.destination || !real_directory(source) {
        return Err(changed());
    }
    let current = git_facts(config, source)?.ok_or_else(changed)?;
    if current.top != source
        || current.common != Path::new(project.common_dir.as_str())
        || current.branch != project.branch
        || Some(current.head.as_str()) != project.head.as_deref()
        || current.remote != project.remote
        || !real_directory(source)
    {
        return Err(changed());
    }
    Ok((
        crate::git::cli::Discovered {
            toplevel: Some(current.top),
            git_dir: current.git_dir,
            common_dir: current.common,
        },
        current.remote,
    ))
}

/// Compares the Workspace at its reviewed path with its reviewed Git facts.
pub(super) fn workspace_still_matches(
    config: &Config,
    workspace: &CutoverWorkspace,
) -> Result<bool, Failure> {
    let source = Path::new(workspace.source.as_str());
    if workspace.source != workspace.destination || !real_directory(source) {
        return Ok(false);
    }
    let Some(current) = git_facts(config, source)? else {
        return Ok(false);
    };
    Ok(current.top == source
        && current.common == Path::new(workspace.common_dir.as_str())
        && current.branch.as_deref() == Some(workspace.branch.as_str())
        && current.head == workspace.head)
}

fn real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|metadata| metadata.is_dir() && !metadata.file_type().is_symlink())
}

fn git_line(config: &Config, cwd: &Path, args: &[&str]) -> Result<Option<String>, Failure> {
    git_output(config, cwd, args)
        .map(|output| output.and_then(|bytes| String::from_utf8(bytes).ok()))
}

fn git_path(config: &Config, cwd: &Path, args: &[&str]) -> Result<Option<PathBuf>, Failure> {
    git_output(config, cwd, args)
        .map(|output| output.map(|bytes| PathBuf::from(OsString::from_vec(bytes))))
}

/// Runs `git args` in `cwd` within the scan's limit: its trimmed output, or
/// `None` when it exits unsuccessfully.
///
/// # Errors
///
/// The scan failure when it can't run, is too slow or prints too much.
fn git_output(config: &Config, cwd: &Path, args: &[&str]) -> Result<Option<Vec<u8>>, Failure> {
    let mut command = Command::new(&config.git);
    command
        .env_clear()
        .env("PATH", &config.path)
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("--no-optional-locks")
        .arg("-C")
        .arg(cwd)
        .args(args);
    let output = bounded_git_output(command, config.cutover_git_limit)
        .map_err(|error| git_command_failure(cwd, &error))?;
    Ok(output.status.success().then(|| trim_line(output.stdout)))
}

/// Runs `command` in a process group of its own, killed if it takes longer
/// than `limit` or prints too much: its status and standard output.
///
/// # Errors
///
/// Why it couldn't run to its end.
fn bounded_git_output(
    mut command: Command,
    limit: Duration,
) -> Result<GitCommandOutput, GitCommandError> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    let mut child = command.spawn().map_err(GitCommandError::Io)?;
    let Some(stdout) = child.stdout.take() else {
        kill_and_reap(&mut child);
        return Err(GitCommandError::Io(io::Error::other(
            "the Git command has no stdout pipe",
        )));
    };
    let Some(stderr) = child.stderr.take() else {
        kill_and_reap(&mut child);
        return Err(GitCommandError::Io(io::Error::other(
            "the Git command has no stderr pipe",
        )));
    };
    let deadline = Instant::now() + limit;
    thread::scope(|scope| {
        let (signals, events) = mpsc::channel();
        let stdout_signals = signals.clone();
        let stdout = scope.spawn(move || read_capped(stdout, &stdout_signals));
        let stderr = scope.spawn(move || read_capped(stderr, &signals));
        let termination = wait_for_git(&mut child, &events, deadline);
        if termination.is_err() {
            kill_and_reap(&mut child);
        }
        let stdout = stdout
            .join()
            .map_err(|_| GitCommandError::Io(io::Error::other("the stdout reader panicked")))?
            .map_err(GitCommandError::Io)?;
        stderr
            .join()
            .map_err(|_| GitCommandError::Io(io::Error::other("the stderr reader panicked")))?
            .map_err(GitCommandError::Io)?;
        let status = termination?;
        Ok(GitCommandOutput { status, stdout })
    })
}

/// Waits until `child` exits and both its pipes, told of on `events`, are
/// drained: its status.
///
/// # Errors
///
/// A timeout once `deadline` passes, an unreadable pipe or too much output.
fn wait_for_git(
    child: &mut Child,
    events: &mpsc::Receiver<PipeSignal>,
    deadline: Instant,
) -> Result<ExitStatus, GitCommandError> {
    let mut status = None;
    let mut finished_pipes = 0_u8;
    loop {
        while let Ok(signal) = events.try_recv() {
            match signal {
                PipeSignal::Done => finished_pipes = finished_pipes.saturating_add(1),
                PipeSignal::ReadError => {
                    return Err(GitCommandError::Io(io::Error::other(
                        "couldn't read a Git command pipe",
                    )));
                }
                PipeSignal::OutputOverflow => return Err(GitCommandError::OutputOverflow),
            }
        }
        if status.is_none() {
            status = child.try_wait().map_err(GitCommandError::Io)?;
        }
        if let Some(status) = status.filter(|_| finished_pipes == 2) {
            return Ok(status);
        }
        if Instant::now() >= deadline {
            return Err(GitCommandError::Timeout);
        }
        thread::sleep(GIT_POLL_INTERVAL);
    }
}

fn read_capped(mut pipe: impl io::Read, signals: &mpsc::Sender<PipeSignal>) -> io::Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut buffer = [0_u8; 8192];
    let mut overflowed = false;
    loop {
        let read = match pipe.read(&mut buffer) {
            Ok(read) => read,
            Err(error) => {
                let _sent = signals.send(PipeSignal::ReadError);
                return Err(error);
            }
        };
        if read == 0 {
            let _sent = signals.send(PipeSignal::Done);
            return Ok(output);
        }
        let available = GIT_OUTPUT_BYTES_MAX.saturating_sub(output.len());
        let Some(chunk) = buffer.get(..read.min(available)) else {
            let _sent = signals.send(PipeSignal::ReadError);
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a Git command returned an invalid pipe read length",
            ));
        };
        output.extend_from_slice(chunk);
        if read > available && !overflowed {
            overflowed = true;
            let _sent = signals.send(PipeSignal::OutputOverflow);
        }
    }
}

fn kill_and_reap(child: &mut Child) {
    let group = i32::try_from(child.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw);
    if let Some(group) = group {
        let _killed = rustix::process::kill_process_group(group, rustix::process::Signal::KILL);
    }
    let _killed = child.kill();
    let _reaped = child.wait();
}

fn git_command_failure(path: &Path, error: &GitCommandError) -> Failure {
    match error {
        GitCommandError::Io(error) => scan_error(CutoverScanProblem::GitFacts, path, error),
        GitCommandError::Timeout => {
            tracing::warn!(path = %path.display(), "the cutover Git command timed out");
            scan_failure(CutoverScanProblem::GitTimeout)
        }
        GitCommandError::OutputOverflow => {
            tracing::warn!(path = %path.display(), "the cutover Git command output was too large");
            resource_limit(CutoverResource::GitOutputBytes)
        }
    }
}

fn trim_line(mut bytes: Vec<u8>) -> Vec<u8> {
    while matches!(bytes.last(), Some(b'\n' | b'\r')) {
        bytes.pop();
    }
    bytes
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// Resolves an optional scan directory `path` within its expected parent.
/// An absent directory is a valid empty source.
fn optional_container(path: &Path, within: Option<&Path>) -> Result<Option<PathBuf>, Failure> {
    if fs::symlink_metadata(path).is_err_and(|error| error.kind() == io::ErrorKind::NotFound) {
        return Ok(None);
    }
    container(path, within).map(Some)
}

fn container(path: &Path, within: Option<&Path>) -> Result<PathBuf, Failure> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| scan_error(CutoverScanProblem::DirectoryRead, path, &error))?;
    if metadata.file_type().is_symlink() {
        return Err(unsafe_source(CutoverPathProblem::Symlink));
    }
    if !metadata.is_dir() {
        return Err(unsafe_source(CutoverPathProblem::NotDirectory));
    }
    let canonical = fs::canonicalize(path)
        .map_err(|error| scan_error(CutoverScanProblem::DirectoryRead, path, &error))?;
    if within.is_some_and(|root| canonical == root || !canonical.starts_with(root)) {
        return Err(unsafe_source(CutoverPathProblem::EscapesRoot));
    }
    Ok(canonical)
}

fn same_file(one: &Path, two: &Path) -> bool {
    canonical(one) == canonical(two)
}

fn path(path: &Path) -> Result<CutoverPath, Failure> {
    CutoverPath::from_path(path)
        .map_err(|path_problem| Failure::Cutover(CutoverFailure::UnsafeSource { path_problem }))
}

fn unsafe_skip(item: Option<String>, problem: CutoverPathProblem) -> CutoverSkip {
    CutoverSkip {
        item,
        reason: CutoverSkipReason::UnsafePath { problem },
    }
}

fn scan_failure(detail: CutoverScanProblem) -> Failure {
    Failure::Cutover(CutoverFailure::Scan { detail })
}

fn unsafe_source(path_problem: CutoverPathProblem) -> Failure {
    Failure::Cutover(CutoverFailure::UnsafeSource { path_problem })
}

fn resource_limit(resource: CutoverResource) -> Failure {
    Failure::Cutover(CutoverFailure::Scan {
        detail: CutoverScanProblem::ResourceLimit { resource },
    })
}

fn directory_overflow() -> Failure {
    resource_limit(CutoverResource::DirectoryEntries)
}

fn discovery_error(path: &Path, error: &DiscoveryError) -> Failure {
    let detail = match error {
        DiscoveryError::Overflow(DiscoveryOverflow::Entries { .. }) => {
            return resource_limit(CutoverResource::HarnessEntries);
        }
        DiscoveryError::Overflow(DiscoveryOverflow::Bytes { .. }) => {
            return resource_limit(CutoverResource::HarnessBytes);
        }
        DiscoveryError::Io(_) => CutoverScanProblem::HarnessSessions,
    };
    scan_error(detail, path, &error)
}

fn scan_error(detail: CutoverScanProblem, path: &Path, error: &dyn std::fmt::Display) -> Failure {
    tracing::warn!(%error, path = %path.display(), ?detail, "the cutover scan failed");
    scan_failure(detail)
}
