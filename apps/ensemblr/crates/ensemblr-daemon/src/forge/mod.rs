//! Which forge a Project is on and how the daemon reaches it (phase 27; ADR
//! 0239): the forge CLIs' calls and their answers, and the decision itself,
//! made from the Project's `origin`, the hosts `glab` is signed in to and
//! the `git.forge` setting. The daemon sends no request to an unknown host
//! to find out what it runs.

pub(crate) mod api;

use std::path::Path;
use std::sync::{PoisonError, RwLock};

use ensemblr_core::forge::{self, ForgeRepo, ForgeSetting};
use ensemblr_core::{ProjectId, layers, project_key};
use ensemblr_protocol::{Failure, GitCommand};

use crate::glab::GlabHost;
use crate::settings::LayerData;
use crate::shared::Shared;
use crate::state::ProjectEntry;

/// A gh target verified against a remote, invalidated when git's config changes.
#[derive(Debug)]
struct Verified {
    url: String,
    config: Option<std::time::SystemTime>,
    repository: Option<ForgeRepo>,
}

/// The accounts `glab` is signed in to, as of the last read: which hosts are
/// GitLab besides gitlab.com.
#[derive(Debug, Default)]
pub(crate) struct Hosts {
    accounts: RwLock<Vec<GlabHost>>,
    verified: tokio::sync::Mutex<std::collections::HashMap<std::path::PathBuf, Verified>>,
    /// Serializes environment adoption so concurrent rechecks await completion.
    environment_refresh: tokio::sync::Mutex<()>,
}

impl Hosts {
    /// The hosts `glab` is signed in to, lowercased.
    pub(crate) fn gitlab(&self) -> Vec<String> {
        self.accounts
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|account| account.host.to_ascii_lowercase())
            .collect()
    }

    /// Returns the last host/account read for diagnostics and per-host setup.
    /// No credentials are kept in these entries.
    pub(crate) fn accounts(&self) -> Vec<GlabHost> {
        self.accounts
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Replaces the accounts with `accounts`.
    pub(crate) fn set(&self, accounts: Vec<GlabHost>) {
        *self
            .accounts
            .write()
            .unwrap_or_else(PoisonError::into_inner) = accounts;
    }
}

/// Reads the hosts `glab` is signed in to (`glab auth status --all --output
/// json`, and `GITLAB_HOST`) and keeps them. Called at start, after Setup's
/// Check again and after a sign-in ends; a `glab` that can't be started
/// leaves GitLab as gitlab.com only.
pub(crate) async fn refresh_hosts(shared: &Shared) {
    let before = shared.review.hosts.gitlab();
    let accounts = crate::glab::auth_status_hosts(&shared.config).await;
    tracing::debug!(hosts = accounts.len(), "read glab's signed-in hosts");
    shared.review.hosts.set(accounts);
    if shared.review.hosts.gitlab() != before {
        crate::projects::publish_all(shared);
    }
}

/// Reads the login shell's forge variables again (at most once in
/// [`crate::config::LOGIN_REREAD`]) and then the signed-in hosts: what a
/// Setup Check again or the end of a sign-in does, since either may have
/// changed both.
pub(crate) async fn refresh_environment(shared: &Shared) {
    let _refresh = shared.review.hosts.environment_refresh.lock().await;
    crate::spawn::refresh_login_environment(&shared.config).await;
    refresh_hosts(shared).await;
}

/// The forge `url`, a remote's address, is on under `setting`: `None` for
/// a local path, an address with a query, a host that has no forge, and a
/// path that isn't a repository's. The host of an `https://` address keeps
/// its port, since that is where a self-managed forge's API answers and how
/// `glab` names the host.
pub(crate) fn classify_url(shared: &Shared, url: &str, setting: ForgeSetting) -> Option<ForgeRepo> {
    let (host, path) = project_key::authority_and_path(url)?;
    let (forge, host, path) = forge::classify(
        &format!("{host}/{path}"),
        setting,
        &shared.review.hosts.gitlab(),
    )?;
    Some(ForgeRepo::new(forge, &host, &path))
}

/// `project`'s `git.forge` setting: the checkout's committed
/// `.ensemblr/settings.toml`, the user's personal override, else `auto`.
pub(crate) fn setting_of(shared: &Shared, project: ProjectId) -> ForgeSetting {
    let entry = shared.state.records().projects.get(&project).cloned();
    entry.map_or(ForgeSetting::Auto, |entry| setting_of_entry(shared, &entry))
}

/// The `git.forge` setting of the Project `entry` holds, which the caller
/// has already taken out of the records: reading it needs no lock.
pub(crate) fn setting_of_entry(shared: &Shared, entry: &ProjectEntry) -> ForgeSetting {
    let data = LayerData {
        committed: crate::settings::read(&entry.place.path).settings,
        personal: entry.personal.clone(),
        config: shared.state.user_config(),
        project_path: entry.place.path.clone(),
    };
    layers::forge(&data.layers()).0
}

/// `project`'s checkout.
fn project_root(shared: &Shared, project: ProjectId) -> Option<std::path::PathBuf> {
    shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())
}

/// `project`'s forge, decided from the checkout's `origin`; `None` when it
/// has no `origin` or the host has no forge.
pub(crate) fn resolve(shared: &Shared, project: ProjectId) -> Option<ForgeRepo> {
    let repo = crate::git::read::open(&project_root(shared, project)?).ok()?;
    let urls = crate::git::read::remote_urls(&repo, layers::DEFAULT_REMOTE).ok()?;
    classify_remote(shared, &urls, setting_of(shared, project))
}

/// The forge repository of the first of `urls` that [`classify_url`] names
/// under `setting`; `urls` are a remote's addresses, the configured one first.
pub(crate) fn classify_remote(
    shared: &Shared,
    urls: &[String],
    setting: ForgeSetting,
) -> Option<ForgeRepo> {
    urls.iter()
        .find_map(|url| classify_url(shared, url, setting))
}

/// The addresses of `remote` in the checkout at `root`, as
/// [`crate::git::read::remote_urls`] gives them, read off the runtime worker.
///
/// # Errors
///
/// `GitFailed` when the checkout or the remote's section can't be read.
pub(crate) async fn remote_urls(root: &Path, remote: &str) -> Result<Vec<String>, Failure> {
    let unread = || Failure::GitFailed {
        command: GitCommand::Read,
        status: None,
    };
    let (root, remote) = (root.to_path_buf(), remote.to_owned());
    tokio::task::spawn_blocking(move || {
        crate::git::read::open(&root).and_then(|repo| crate::git::read::remote_urls(&repo, &remote))
    })
    .await
    .map_err(|_| unread())?
    .map_err(|error| {
        tracing::warn!(%error, "couldn't read the remote");
        unread()
    })
}

/// Identifies the repository at `root` whose remote has the addresses `urls`
/// under `setting`. Unknown hosts use gh only when its answer has exactly the
/// path of the address git fetches from, the last of `urls`.
/// Successful answers are kept for the same URL; failed reads confer no target.
pub(crate) async fn own_repository(
    shared: &Shared,
    root: &Path,
    urls: &[String],
    setting: ForgeSetting,
) -> Option<ForgeRepo> {
    if setting == ForgeSetting::None {
        return None;
    }
    if let Some(repo) = classify_remote(shared, urls, setting) {
        return Some(repo);
    }
    let url = urls.last()?;
    let (_, path) = project_key::authority_and_path(url)?;
    let read_root = root.to_path_buf();
    let config = tokio::task::spawn_blocking(move || {
        let repo = crate::git::read::open(&read_root).ok()?;
        std::fs::metadata(repo.common_dir().join("config"))
            .ok()?
            .modified()
            .ok()
    })
    .await
    .ok()
    .flatten();
    let mut verified = shared.review.hosts.verified.lock().await;
    if let Some(known) = verified.get(root)
        && known.url == *url
        && known.config == config
    {
        return known.repository.clone();
    }
    let repository = crate::gh::repository_at(&shared.config, root)
        .await
        .ok()
        .filter(|repo| repo.path.eq_ignore_ascii_case(&path));
    verified.insert(
        root.to_path_buf(),
        Verified {
            url: url.clone(),
            config,
            repository: repository.clone(),
        },
    );
    repository
}
