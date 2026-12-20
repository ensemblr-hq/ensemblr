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

use ensemblr_core::ProjectId;
use ensemblr_core::layers;
use ensemblr_core::settings::{FILE, RepoSettings};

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

/// The branches tried, in order, when neither a layer nor `<remote>/HEAD`
/// names the Base branch.
const FALLBACK_BRANCHES: [&str; 2] = ["main", "master"];

/// Why the checkout couldn't be brought to the Base branch's tip; the message
/// is what the user sees as the fetch's error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub(crate) struct CheckoutError(pub(crate) String);

/// Where a refresh left the checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refreshed {
    /// The Base branch's remote tip the checkout is at.
    pub(crate) revision: String,
}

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
/// it, has none until its next fetch.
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
    found.map_or_else(Cached::default, |(_, text)| parsed(project, &text))
}

/// The cache of `text`, a settings file at the verified revision.
///
/// # Arguments
///
/// * `project` - the Project, for the log.
/// * `text` - the settings file's text.
///
/// # Returns
///
/// The cache holding its declarations and settings.
fn parsed(project: ProjectId, text: &str) -> Cached {
    let parsed = ensemblr_core::settings::parse(text);
    for diagnostic in &parsed.diagnostics {
        tracing::info!(
            %project,
            path = %diagnostic.path,
            code = ?diagnostic.code,
            "ignoring a problem in the automation checkout's settings"
        );
    }
    Cached {
        declared: Some(std::sync::Arc::new(parsed.settings.automations.clone())),
        settings: Some(std::sync::Arc::new(parsed.settings)),
        fetch_error: None,
    }
}

/// Reads the settings file the checkout holds at `revision` as a bounded
/// regular blob, and keeps it as what the Project's declarations, run
/// environment and next Base branch come from. A symbolic link, anything
/// else that isn't a regular file, a blob over [`SMALL_FILE_MAX`] bytes and
/// text that isn't UTF-8 refuse the revision.
///
/// The caller holds the Project's gate, has just moved the checkout to
/// `revision` with [`refresh`], and caches what this returns.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `revision` - the commit the checkout is at.
///
/// # Errors
///
/// A [`CheckoutError`] naming why the settings couldn't be read.
pub(crate) async fn adopt(
    shared: &Shared,
    project: ProjectId,
    revision: &str,
) -> Result<Cached, CheckoutError> {
    let checkout = places::checkout_dir(&shared.config.places, project);
    let text = settings_at(&shared.config, &checkout, revision).await?;
    if let Err(error) = store::put_checkout(&mut shared.state.store(), project, revision, &text) {
        tracing::warn!(%project, %error, "couldn't keep the automation checkout's settings");
    }
    Ok(parsed(project, &text))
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
    git(
        config,
        checkout,
        &["cat-file", "blob", object],
        GIT_TIMEOUT,
        false,
    )
    .await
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
/// # Errors
///
/// A [`CheckoutError`] naming what failed: the Project is unknown, no Base
/// branch is known, the fetch failed or timed out, or git couldn't place the
/// checkout.
pub(crate) async fn refresh(
    shared: &Shared,
    project: ProjectId,
) -> Result<Refreshed, CheckoutError> {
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
    .map_err(|error| CheckoutError(format!("couldn't fetch {remote}/{branch}: {}", error.0)))?;
    let tip = format!("refs/remotes/{remote}/{branch}");
    let revision = cli::rev_parse(&shared.config, &clone, &tip)
        .await
        .map_err(|_| CheckoutError(format!("couldn't read {remote}/{branch}")))?
        .ok_or_else(|| CheckoutError(format!("{remote} has no branch {branch}")))?;
    place(&shared.config, &clone, &checkout, &revision).await?;
    Ok(Refreshed { revision })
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

/// Puts the checkout at `revision`: adds it as a detached worktree of `clone`
/// when it isn't one yet, else moves its `HEAD` there, discarding what a run
/// left in tracked files.
async fn place(
    config: &Config,
    clone: &Path,
    checkout: &Path,
    revision: &str,
) -> Result<(), CheckoutError> {
    let failed = |error: CheckoutError| {
        CheckoutError(format!(
            "couldn't place the automation checkout: {}",
            error.0
        ))
    };
    if checkout.join(".git").exists() {
        let moved = ["checkout", "--detach", "--force", "--quiet", revision];
        return git(config, checkout, &moved, GIT_TIMEOUT, false)
            .await
            .map(|_| ())
            .map_err(failed);
    }
    if checkout.exists() {
        std::fs::remove_dir_all(checkout)
            .map_err(|error| failed(CheckoutError(error.to_string())))?;
    }
    git(config, clone, &["worktree", "prune"], GIT_TIMEOUT, false)
        .await
        .map_err(failed)?;
    if let Some(parent) = checkout.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| failed(CheckoutError(error.to_string())))?;
    }
    let path = checkout.to_string_lossy();
    git(
        config,
        clone,
        &["worktree", "add", "--detach", "--quiet", &*path, revision],
        GIT_TIMEOUT,
        false,
    )
    .await
    .map(|_| ())
    .map_err(failed)
}

/// The remote and the Base branch the checkout follows: the same resolution
/// `SourceRequest::DefaultBranch` uses, from the layers (the committed one
/// the settings at the last verified revision, never a working tree and never
/// the user's checkout), else `<remote>/HEAD`, else `main` or `master`.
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
    let head = cli::remote_head(&shared.config, clone, &remote)
        .await
        .map_err(|_| CheckoutError(format!("couldn't read {remote}/HEAD")))?;
    if let Some(branch) = head {
        return Ok((remote, branch));
    }
    for candidate in FALLBACK_BRANCHES {
        for reference in [
            format!("refs/heads/{candidate}"),
            format!("refs/remotes/{remote}/{candidate}"),
        ] {
            let found = cli::rev_parse(&shared.config, clone, &reference)
                .await
                .map_err(|_| CheckoutError(format!("couldn't read {reference}")))?;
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

/// Runs `git args` in `dir` and returns its trimmed standard output. With
/// `quiet_prompts` it can't ask for a password or a passphrase: a key the
/// agent doesn't hold fails instead of opening a dialog.
async fn git(
    config: &Config,
    dir: &Path,
    args: &[impl AsRef<std::ffi::OsStr>],
    timeout: Duration,
    quiet_prompts: bool,
) -> Result<String, CheckoutError> {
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
        .map_err(|_| CheckoutError(format!("timed out after {} seconds", timeout.as_secs())))?
        .map_err(|error| CheckoutError(format!("couldn't start git: {error}")))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let message = stderr.trim();
    Err(CheckoutError(if message.is_empty() {
        format!("git exited with {}", output.status)
    } else {
        message.to_owned()
    }))
}
