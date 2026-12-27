//! The automation checkout (ADR 0250): one detached git worktree per
//! Project, of the Project's own clone, kept at the Base branch's remote tip.
//! A run executes there, but its declaration, its environment's settings and
//! the next Base branch come from the settings blob at the revision the
//! checkout was moved to, read through git and kept in the store: never from
//! the working tree a run may have edited or linked elsewhere, so only
//! merged settings take effect (security rule 3).
//!
//! The checkout is moved only by [`refresh`], and the engine calls it only
//! while none of the Project's runs is queued or running, so a run always
//! executes the revision its declaration was read from.

use std::path::Path;
use std::time::Duration;

use ensemblr_core::integrations::LinkTracker;
use ensemblr_core::layers;
use ensemblr_core::settings::{FILE, RepoSettings};
use ensemblr_core::{DiagnosticCode, ProjectId};

use super::{Cached, places, store};
use crate::config::Config;
use crate::files::SMALL_FILE_MAX;
use crate::git::cli;
use crate::settings;
use crate::shared::Shared;

/// How long a fetch of the Base branch may take before the remote counts as
/// out of reach: a minute, and eight seconds under test so a stuck fetch can be
/// tested.
const FETCH_TIMEOUT: Duration = if cfg!(test) {
    Duration::from_secs(8)
} else {
    Duration::from_secs(60)
};

/// How long any other git command here may take.
const GIT_TIMEOUT: Duration = Duration::from_secs(30);

/// How long the `git checkout` that moves or fills the checkout may take. It
/// writes the whole tree, and one killed at the limit starts from nothing next
/// time, so the limit has to fit a large clone.
const MOVE_TIMEOUT: Duration = Duration::from_mins(5);

/// How long a lookup of a ref may take before the fetch fails: the same
/// deadline as any git command here, and two seconds under test so a hung
/// lookup can be tested.
const LOOKUP_TIMEOUT: Duration = if cfg!(test) {
    Duration::from_secs(2)
} else {
    GIT_TIMEOUT
};

/// The branches tried, in order, when neither a layer nor `<remote>/HEAD`
/// names the Base branch.
const FALLBACK_BRANCHES: [&str; 2] = ["main", "master"];

/// Why the checkout couldn't be brought to the Base branch's tip; the message
/// is what the user sees as the fetch's error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub(crate) struct CheckoutError(pub(crate) String);

/// Whether the Project's automation checkout exists.
///
/// # Arguments
///
/// * `shared` - the daemon's state, for its places.
/// * `project` - the Project.
///
/// # Returns
///
/// `true` once [`refresh`] has made it.
pub(crate) fn exists(shared: &Shared, project: ProjectId) -> bool {
    places::checkout_dir(&shared.config.places, project)
        .join(".git")
        .exists()
}

/// What the store says the checkout last verified: the declarations of the
/// settings blob at the revision it was pinned to, and those settings. A
/// Project that was never fetched, or whose row predates the store keeping
/// it, has none until its next fetch. So has one whose stored settings don't
/// parse, which counts as never verified and carries the parse error.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
pub(crate) fn load_pinned(shared: &Shared, project: ProjectId) -> Cached {
    let found = store::checkout(&shared.state.store(), project)
        .inspect_err(|error| tracing::warn!(%project, %error, "couldn't read the automation checkout's settings"))
        .ok()
        .flatten();
    found.map_or_else(Cached::default, |(revision, text)| {
        parsed(project, &revision, &text).unwrap_or_else(|error| Cached {
            fetch_error: Some(error.0),
            ..Cached::default()
        })
    })
}

/// The cache of `text`, a settings file at the verified revision.
///
/// # Arguments
///
/// * `project` - the Project, for the log.
/// * `revision` - the commit the file was read at, for the error.
/// * `text` - the settings file's text.
///
/// # Returns
///
/// The cache holding its declarations and settings. When `[linear] teams` or
/// `[linear] projects` can't be read, the file names nothing on Linear: each
/// narrows the other, so one alone would have a pickup take issues the file
/// leaves out.
///
/// # Errors
///
/// A [`CheckoutError`] when the text isn't TOML. Any other problem in it is
/// logged and ignored.
fn parsed(project: ProjectId, revision: &str, text: &str) -> Result<Cached, CheckoutError> {
    let parsed = ensemblr_core::settings::parse(text);
    for diagnostic in &parsed.diagnostics {
        if let DiagnosticCode::Unparseable { line, column } = diagnostic.code {
            return Err(CheckoutError(format!(
                "the settings file at {revision} doesn't parse at line {line}, column {column}"
            )));
        }
        tracing::info!(
            %project,
            path = %diagnostic.path,
            code = ?diagnostic.code,
            "ignoring a problem in the automation checkout's settings"
        );
    }
    let unread_links: Vec<LinkTracker> = LinkTracker::ALL
        .into_iter()
        .filter(|tracker| parsed.unread_links(*tracker).is_some())
        .collect();
    let settings = if unread_links.contains(&LinkTracker::Linear) {
        RepoSettings {
            linear_teams: None,
            linear_projects: None,
            ..parsed.settings
        }
    } else {
        parsed.settings
    };
    Ok(Cached {
        declared: Some(std::sync::Arc::new(settings.automations.clone())),
        settings: Some(std::sync::Arc::new(settings)),
        unread_links,
        fetch_error: None,
    })
}

/// What a fetch verified: the commit, the settings file's text there and the
/// cache that text parses to.
#[derive(Debug)]
pub(crate) struct Verified {
    /// The commit the checkout is at.
    pub(crate) revision: String,
    /// The settings file's text at that commit, untouched.
    pub(crate) text: String,
    /// What it declares and sets.
    pub(crate) cached: Cached,
}

/// Reads the settings file the checkout holds at `revision` as a bounded
/// regular blob. A symbolic link, anything else that isn't a regular file, a
/// blob over [`SMALL_FILE_MAX`] bytes, bytes that aren't UTF-8 and text that
/// isn't TOML refuse the
/// revision. Nothing is stored or cached: the caller keeps what this returns
/// and publishes it once the store holds it.
///
/// The caller holds the Project's gate and has just moved the checkout to
/// `revision` with [`refresh`].
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `revision` - the commit the checkout is at.
///
/// # Errors
///
/// A [`CheckoutError`] naming why the settings couldn't be read or parsed.
pub(crate) async fn verify(
    shared: &Shared,
    project: ProjectId,
    revision: &str,
) -> Result<Verified, CheckoutError> {
    let checkout = places::checkout_dir(&shared.config.places, project);
    let text = settings_at(&shared.config, &checkout, revision).await?;
    let cached = parsed(project, revision, &text)?;
    Ok(Verified {
        revision: revision.to_owned(),
        text,
        cached,
    })
}

/// The text of the settings file at `revision` in the repository of
/// `checkout`: empty when the revision has none.
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `checkout` - the automation checkout, whose repository is read.
/// * `revision` - the commit to read the file at.
///
/// # Errors
///
/// A [`CheckoutError`] when the entry isn't a regular file, is too large,
/// isn't UTF-8 or git can't be run.
async fn settings_at(
    config: &Config,
    checkout: &Path,
    revision: &str,
) -> Result<String, CheckoutError> {
    let refused = |why: &str| CheckoutError(format!("the settings file at {revision} {why}"));
    let listed = git(
        config,
        checkout,
        &["ls-tree", revision, "--", FILE],
        GIT_TIMEOUT,
        false,
    )
    .await?;
    let Some((entry, _path)) = listed.split_once('\t') else {
        return Ok(String::new());
    };
    let mut fields = entry.split_whitespace();
    let (mode, kind, object) = (fields.next(), fields.next(), fields.next());
    let (Some(mode), Some("blob"), Some(object)) = (mode, kind, object) else {
        return Err(refused("isn't a regular file"));
    };
    if !matches!(mode, "100644" | "100755") {
        return Err(refused("isn't a regular file"));
    }
    let size = git(
        config,
        checkout,
        &["cat-file", "-s", object],
        GIT_TIMEOUT,
        false,
    )
    .await?;
    if size
        .trim()
        .parse::<u64>()
        .map_or(true, |size| size > SMALL_FILE_MAX)
    {
        return Err(refused("is too large"));
    }
    let bytes = git_bytes(
        config,
        checkout,
        &["cat-file", "blob", object],
        GIT_TIMEOUT,
        false,
    )
    .await?;
    String::from_utf8(bytes).map_err(|_| refused("isn't UTF-8"))
}

/// Fetches the Base branch and moves the checkout, detached, to its remote
/// tip, making the checkout first when the Project has none.
///
/// The caller holds the Project's gate and has seen none of its runs queued
/// or running.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
///
/// # Returns
///
/// The Base branch's remote tip the checkout is at.
///
/// # Errors
///
/// A [`CheckoutError`] naming what failed: the Project is unknown, no Base
/// branch is known, the fetch failed or timed out, or git couldn't place the
/// checkout.
pub(crate) async fn refresh(shared: &Shared, project: ProjectId) -> Result<String, CheckoutError> {
    let clone = {
        let records = shared.state.records();
        records
            .projects
            .get(&project)
            .map(|entry| entry.place.path.clone())
            .ok_or_else(|| CheckoutError("the Project is unknown".to_owned()))?
    };
    let checkout = places::checkout_dir(&shared.config.places, project);
    let (remote, branch) = base_branch(shared, project, &clone).await?;
    git(
        &shared.config,
        &clone,
        &fetch_args(&remote, &branch),
        FETCH_TIMEOUT,
        true,
    )
    .await
    .map_err(|error| CheckoutError(format!("couldn't fetch the branch {branch}: {}", error.0)))?;
    let tip = format!("refs/remotes/{remote}/{branch}");
    let revision = bounded(cli::rev_parse(&shared.config, &clone, &tip))
        .await
        .ok_or_else(|| CheckoutError(format!("couldn't read the branch {branch}")))?
        .ok_or_else(|| CheckoutError(format!("the remote has no branch {branch}")))?;
    place(&shared.config, &clone, &checkout, &revision).await?;
    Ok(revision)
}

/// The arguments of the fetch of `branch` from `remote` into its
/// remote-tracking ref.
fn fetch_args(remote: &str, branch: &str) -> Vec<String> {
    vec![
        "fetch".to_owned(),
        "--quiet".to_owned(),
        "--no-tags".to_owned(),
        "--no-write-fetch-head".to_owned(),
        "--".to_owned(),
        remote.to_owned(),
        format!("+refs/heads/{branch}:refs/remotes/{remote}/{branch}"),
    ]
}

/// Puts the checkout at `revision` with [`move_to`], first making it with
/// [`add`] when it isn't a worktree yet or can't be moved, as after a killed
/// `git checkout` left an `index.lock`.
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `clone` - the Project's clone.
/// * `checkout` - where the automation checkout is, or goes.
/// * `revision` - the commit to put it at.
///
/// # Errors
///
/// A [`CheckoutError`] saying the checkout couldn't be placed and which git
/// operation failed.
async fn place(
    config: &Config,
    clone: &Path,
    checkout: &Path,
    revision: &str,
) -> Result<(), CheckoutError> {
    if checkout.join(".git").exists() {
        match move_to(config, checkout, revision).await {
            Ok(()) => return Ok(()),
            Err(error) => tracing::info!(
                checkout = %checkout.display(),
                %error,
                "couldn't move the automation checkout: making it again"
            ),
        }
    }
    let made = async {
        add(config, clone, checkout, revision).await?;
        move_to(config, checkout, revision).await
    };
    made.await.map_err(|error| {
        CheckoutError(format!(
            "couldn't place the automation checkout: {}",
            error.0
        ))
    })
}

/// Moves the checkout's `HEAD`, detached, to `revision` and writes its tree,
/// discarding what a run left in tracked files.
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `checkout` - the automation checkout.
/// * `revision` - the commit to put it at.
///
/// # Errors
///
/// A [`CheckoutError`] when git fails or runs past [`MOVE_TIMEOUT`].
async fn move_to(config: &Config, checkout: &Path, revision: &str) -> Result<(), CheckoutError> {
    let moved = ["checkout", "--detach", "--force", "--quiet", revision];
    git(config, checkout, &moved, MOVE_TIMEOUT, false)
        .await
        .map(|_| ())
}

/// Registers the checkout at `revision` without writing its files, removing
/// whatever is at its path first. [`move_to`] writes them: `git worktree add`
/// would do it in a child `git reset` that outlives a kill.
///
/// `git worktree add` gets `--force` twice: one that was killed midway leaves
/// its registration locked, which `git worktree prune` skips and a plain `add`
/// refuses.
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `clone` - the Project's clone.
/// * `checkout` - where the automation checkout goes.
/// * `revision` - the commit to put it at.
///
/// # Errors
///
/// A [`CheckoutError`] when the old folder can't be removed or a git
/// operation fails.
async fn add(
    config: &Config,
    clone: &Path,
    checkout: &Path,
    revision: &str,
) -> Result<(), CheckoutError> {
    if checkout.exists() {
        tokio::fs::remove_dir_all(checkout)
            .await
            .map_err(|error| CheckoutError(error.to_string()))?;
    }
    git(config, clone, &["worktree", "prune"], GIT_TIMEOUT, false).await?;
    if let Some(parent) = checkout.parent() {
        std::fs::create_dir_all(parent).map_err(|error| CheckoutError(error.to_string()))?;
    }
    let path = checkout.to_string_lossy();
    let added = [
        "worktree",
        "add",
        "--force",
        "--force",
        "--detach",
        "--no-checkout",
        "--quiet",
        &*path,
        revision,
    ];
    git(config, clone, &added, GIT_TIMEOUT, false)
        .await
        .map(|_| ())
}

/// The remote and the Base branch the checkout follows: the same resolution
/// `SourceRequest::DefaultBranch` uses, from the layers (the committed one
/// the settings at the last verified revision, never a working tree and never
/// the user's checkout), else `<remote>/HEAD`, else `main` or `master`.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `clone` - the Project's clone, where the refs are read.
///
/// # Returns
///
/// The remote's name and the branch.
///
/// # Errors
///
/// A [`CheckoutError`] when the Project is unknown, a ref lookup fails or
/// runs out of time, or no Base branch is found.
async fn base_branch(
    shared: &Shared,
    project: ProjectId,
    clone: &Path,
) -> Result<(String, String), CheckoutError> {
    let committed = shared
        .automations
        .cached(shared, project)
        .settings
        .map_or_else(RepoSettings::default, |known| (*known).clone());
    let data = settings::layer_data(shared, project, committed)
        .map_err(|_| CheckoutError("the Project is unknown".to_owned()))?;
    let remote = layers::remote(&data.layers());
    let named = layers::branch_from(&data.layers()).map(|name| {
        name.strip_prefix(&format!("{remote}/"))
            .map_or(name.clone(), str::to_owned)
    });
    if let Some(branch) = named {
        return Ok((remote, branch));
    }
    let head = bounded(cli::remote_head(&shared.config, clone, &remote))
        .await
        .ok_or_else(|| CheckoutError("couldn't read the remote's HEAD".to_owned()))?;
    if let Some(branch) = head {
        return Ok((remote, branch));
    }
    for candidate in FALLBACK_BRANCHES {
        for reference in [
            format!("refs/heads/{candidate}"),
            format!("refs/remotes/{remote}/{candidate}"),
        ] {
            let found = bounded(cli::rev_parse(&shared.config, clone, &reference))
                .await
                .ok_or_else(|| CheckoutError(format!("couldn't look up the branch {candidate}")))?;
            if found.is_some() {
                return Ok((remote, candidate.to_owned()));
            }
        }
    }
    Err(CheckoutError(
        "the Project has no Base branch to follow".to_owned(),
    ))
}

/// Forgets the registrations of worktrees whose folders are gone in `clone`:
/// the automation checkout of a Project that was removed. Best effort.
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `clone` - the Project's clone.
pub(crate) async fn prune(config: &Config, clone: &Path) {
    if clone.exists()
        && let Err(error) = git(config, clone, &["worktree", "prune"], GIT_TIMEOUT, false).await
    {
        tracing::info!(clone = %clone.display(), %error, "couldn't prune the clone's worktrees");
    }
}

/// Waits for a git lookup at most [`LOOKUP_TIMEOUT`]. Dropping the lookup
/// kills its process.
///
/// # Arguments
///
/// * `lookup` - the lookup.
///
/// # Returns
///
/// What the lookup answered, or `None` when it failed or ran out of time.
async fn bounded<T, E>(lookup: impl Future<Output = Result<T, E>>) -> Option<T> {
    tokio::time::timeout(LOOKUP_TIMEOUT, lookup)
        .await
        .ok()
        .and_then(Result::ok)
}

/// Runs `git args` in `dir` and returns its trimmed standard output, for git's
/// own metadata. With `quiet_prompts` it can't ask for a password or a
/// passphrase: a key the agent doesn't hold fails instead of opening a
/// dialog.
///
/// # Arguments
///
/// * `config` - the daemon's config, which names the git to run and its
///   environment.
/// * `dir` - where git runs.
/// * `args` - git's arguments.
/// * `timeout` - how long it may run before it is killed.
/// * `quiet_prompts` - whether it may not ask for a password.
///
/// # Errors
///
/// A [`CheckoutError`] naming the operation and its exit status, or saying
/// that git couldn't start or ran out of `timeout`.
async fn git(
    config: &Config,
    dir: &Path,
    args: &[impl AsRef<std::ffi::OsStr>],
    timeout: Duration,
    quiet_prompts: bool,
) -> Result<String, CheckoutError> {
    let bytes = git_bytes(config, dir, args, timeout, quiet_prompts).await?;
    Ok(String::from_utf8_lossy(&bytes).trim().to_owned())
}

/// Runs `git args` in `dir` and returns its standard output as it is.
///
/// A failure says only the operation (the first argument) and the exit
/// status: git's standard error can carry a credential a helper printed, so
/// none of it is kept.
///
/// # Arguments
///
/// * `config` - the daemon's config.
/// * `dir` - where git runs.
/// * `args` - git's arguments.
/// * `timeout` - how long it may run.
/// * `quiet_prompts` - whether it may not ask for a password.
///
/// # Errors
///
/// A [`CheckoutError`] when git can't start, runs out of time or exits
/// non-zero.
async fn git_bytes(
    config: &Config,
    dir: &Path,
    args: &[impl AsRef<std::ffi::OsStr>],
    timeout: Duration,
    quiet_prompts: bool,
) -> Result<Vec<u8>, CheckoutError> {
    let operation = args.first().map_or_else(String::new, |first| {
        first.as_ref().to_string_lossy().into_owned()
    });
    let mut command = cli::git(config, dir, &[]);
    if quiet_prompts {
        command.envs([
            ("GIT_ASKPASS", ""),
            ("SSH_ASKPASS_REQUIRE", "never"),
            ("GIT_TERMINAL_PROMPT", "0"),
        ]);
    }
    command.args(args).kill_on_drop(true);
    let output = tokio::time::timeout(timeout, command.output())
        .await
        .map_err(|_| {
            CheckoutError(format!(
                "git {operation} timed out after {} seconds",
                timeout.as_secs()
            ))
        })?
        .map_err(|error| CheckoutError(format!("couldn't start git {operation}: {error}")))?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    Err(CheckoutError(format!(
        "git {operation} exited with {}",
        output.status
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Linear teams and projects a verified file with the `[linear]` table
    /// `table` names.
    fn linear(table: &str) -> (Option<Vec<String>>, Option<Vec<String>>) {
        let text = format!("[linear]\n{table}\n");
        let cached = parsed(ProjectId::from_uuid(uuid::Uuid::nil()), "abc", &text).unwrap();
        let settings = cached.settings.unwrap();
        (
            settings.linear_teams.clone(),
            settings.linear_projects.clone(),
        )
    }

    #[test]
    fn a_linear_list_that_cannot_be_read_never_widens_the_other() {
        let named = |name: &str| Some(vec![name.to_owned()]);
        for unread in [
            "teams = [\"ENG\"]\nprojects = \"Website\"",
            "teams = [\"ENG\"]\nprojects = [\"Website\", 3]",
            "teams = \"ENG\"\nprojects = [\"Website\"]",
            "teams = [\"ENG\", 3]\nprojects = [\"Website\"]",
        ] {
            assert_eq!(linear(unread), (None, None), "{unread}");
        }
        assert_eq!(
            linear("projects = [\"Website\"]").1,
            named("Website"),
            "projects alone are a scope"
        );
    }

    #[test]
    fn a_list_that_cannot_be_read_is_told_from_one_left_out() {
        for (text, unread) in [
            ("[linear]\nteams = [\"ENG\"]\n", vec![]),
            ("[linear]\nteams = \"ENG\"\n", vec![LinkTracker::Linear]),
            ("[kaneo]\nprojects = [3]\n", vec![LinkTracker::Kaneo]),
        ] {
            let cached = parsed(ProjectId::from_uuid(uuid::Uuid::nil()), "abc", text).unwrap();
            assert_eq!(cached.unread_links, unread, "{text}");
        }
    }
}
