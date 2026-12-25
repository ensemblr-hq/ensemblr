//! Which forge a Project is on and how the daemon reaches it (phase 27; ADR
//! 0239): the forge CLIs' calls and their answers, and the decision itself,
//! made from the Project's `origin`, the hosts `glab` is signed in to and
//! the `git.forge` setting. The daemon sends no request to an unknown host
//! to find out what it runs.

pub(crate) mod api;
pub(crate) mod lookup;

use std::path::Path;
use std::sync::{PoisonError, RwLock};

use ensemblr_core::forge::{self, ForgeRepo, ForgeSetting};
use ensemblr_core::{ProjectId, layers, project_key};
use ensemblr_protocol::{Failure, GitCommand};

use crate::git::read;
use crate::git::remote::RemoteKey;
use crate::glab::GlabHost;
use crate::settings::LayerData;
use crate::shared::Shared;
use crate::state::ProjectEntry;

/// The accounts `glab` is signed in to, as of the last read: which hosts are
/// GitLab besides gitlab.com.
#[derive(Debug, Default)]
pub(crate) struct Hosts {
    accounts: RwLock<Vec<GlabHost>>,
    /// What `gh` said of the checkouts whose remote names no forge.
    pub(crate) lookups: lookup::Lookups,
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
    shared.review.hosts.lookups.forget_unnamed();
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
    let repo = read::open(&project_root(shared, project)?).ok()?;
    let urls = read::remote_urls(&repo, layers::DEFAULT_REMOTE).ok()?;
    classify_remote(shared, &urls, setting_of(shared, project))
}

/// The forge repository of the first of `urls` that [`classify_url`] names
/// under `setting`; `urls` are a remote's addresses, the configured one first.
fn classify_remote(shared: &Shared, urls: &[String], setting: ForgeSetting) -> Option<ForgeRepo> {
    urls.iter()
        .find_map(|url| classify_url(shared, url, setting))
}

/// A checkout's remote, as one local read of its git configuration found it.
#[derive(Debug, Clone)]
pub(crate) struct Remote {
    /// Its name.
    pub(crate) name: String,
    /// Its addresses, as [`read::remote_urls`] gives them.
    pub(crate) urls: Vec<String>,
    /// What the configuration says of it.
    pub(crate) key: RemoteKey,
    /// The repository its addresses name by themselves.
    pub(crate) forge: Option<ForgeRepo>,
}

impl Remote {
    /// Reads `name` in the checkout at `root` under `setting`, off the runtime
    /// worker and without asking a forge.
    ///
    /// # Errors
    ///
    /// `GitFailed` when the checkout or the remote's section can't be read.
    pub(crate) async fn read(
        shared: &Shared,
        root: &Path,
        name: &str,
        setting: ForgeSetting,
    ) -> Result<Self, Failure> {
        let unread = || Failure::GitFailed {
            command: GitCommand::Read,
            status: None,
        };
        let (at, asked) = (root.to_path_buf(), name.to_owned());
        let (key, urls) = tokio::task::spawn_blocking(move || {
            read::open(&at).and_then(|repo| RemoteKey::read(&repo, &asked, setting))
        })
        .await
        .map_err(|_| unread())?
        .map_err(|error| {
            tracing::warn!(%error, "couldn't read the remote");
            unread()
        })?;
        Ok(Self {
            name: name.to_owned(),
            forge: classify_remote(shared, &urls, setting),
            urls,
            key,
        })
    }

    /// Whether it has an address.
    pub(crate) fn is_set(&self) -> bool {
        !self.urls.is_empty()
    }

    /// Whether no repository can ever be named for it as it is: the forge is
    /// turned off, or no address names one on any host.
    pub(crate) fn is_nowhere(&self) -> bool {
        let named = |url: &String| project_key::authority_and_path(url).is_some();
        self.key.setting() == ForgeSetting::None || !self.urls.iter().any(named)
    }

    /// What a repository verified for it now stands on.
    pub(crate) fn evidence(&self) -> RemoteKey {
        self.key.evidence(self.forge.is_none())
    }
}

/// Identifies the repository of the checkout at `root` by its `remote`, the one
/// rule for a forge call's target (ADR 0272): the first address that names one,
/// the configured before the rewritten. When neither does, `gh` is asked, and
/// believed only when it answers with the path git fetches from. `None` when
/// the forge is turned off or nothing names the repository.
///
/// # Errors
///
/// What `gh` failed with, which says nothing about the repository.
pub(crate) async fn own_repository(
    shared: &Shared,
    root: &Path,
    remote: &Remote,
) -> Result<Option<ForgeRepo>, Failure> {
    if remote.forge.is_some() || remote.is_nowhere() {
        return Ok(remote.forge.clone());
    }
    let lookups = &shared.review.hosts.lookups;
    lookups.repository(&shared.config, root, remote).await
}
