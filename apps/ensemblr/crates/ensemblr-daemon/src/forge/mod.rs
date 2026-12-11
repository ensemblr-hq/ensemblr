//! Which forge a Project is on and how the daemon reaches it (phase 27; ADR
//! 0239): the forge CLIs' calls and their answers, and the decision itself,
//! made from the Project's `origin`, the hosts `glab` is signed in to and
//! the `git.forge` setting. The daemon sends no request to an unknown host
//! to find out what it runs.

pub(crate) mod api;
pub(crate) mod cli;

use std::path::Path;
use std::sync::{PoisonError, RwLock};

use ensemblr_core::forge::{self, ForgeRepo, ForgeSetting};
use ensemblr_core::{ProjectId, layers, project_key};

use crate::glab::GlabHost;
use crate::shared::Shared;

/// The accounts `glab` is signed in to, as of the last read: which hosts are
/// GitLab besides gitlab.com.
#[derive(Debug, Default)]
pub(crate) struct Hosts {
    accounts: RwLock<Vec<GlabHost>>,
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

    /// The accounts `glab` is signed in to.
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
    let accounts = crate::glab::auth_status_hosts(&shared.config).await;
    tracing::debug!(hosts = accounts.len(), "read glab's signed-in hosts");
    shared.review.hosts.set(accounts);
}

/// The forge `url`, a remote's address, is on under `setting`: `None` for
/// a local path, an address with a query, a host that has no forge, and a
/// path that isn't a repository's.
pub(crate) fn classify_url(shared: &Shared, url: &str, setting: ForgeSetting) -> Option<ForgeRepo> {
    let (host, path) = project_key::host_and_path(url)?;
    let (forge, host, path) =
        forge::classify(&format!("{host}/{path}"), setting, &shared.review.hosts.gitlab())?;
    Some(ForgeRepo::new(forge, &host, &path))
}

/// `project`'s `git.forge` setting: the checkout's committed
/// `.ensemblr/settings.toml`, the user's personal override, else `auto`.
pub(crate) fn setting_of(shared: &Shared, project: ProjectId) -> ForgeSetting {
    let Some(root) = project_root(shared, project) else {
        return ForgeSetting::Auto;
    };
    let committed = crate::settings::read(&root).settings;
    crate::settings::layer_data(shared, project, committed)
        .map_or(ForgeSetting::Auto, |data| layers::forge(&data.layers()).0)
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
    let root = project_root(shared, project)?;
    resolve_at(shared, project, &root)
}

/// `project`'s forge, from the `origin` of the checkout at `root`.
fn resolve_at(shared: &Shared, project: ProjectId, root: &Path) -> Option<ForgeRepo> {
    let url = crate::projects::origin_url_of(root)?;
    classify_url(shared, &url, setting_of(shared, project))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::forge::{Forge, ForgeSetting};

    use crate::glab::GlabHost;
    use crate::review::testing_shared;

    fn host(name: &str) -> GlabHost {
        GlabHost {
            host: name.to_owned(),
            user: None,
            source: ensemblr_core::setup::TokenSource::Stored,
        }
    }

    #[test]
    fn a_signed_in_host_makes_its_origin_gitlab_and_a_stranger_has_none() {
        let shared = testing_shared();
        let url = "git@git.example.test:team/app/api.git";
        assert_eq!(
            super::classify_url(&shared, url, ForgeSetting::Auto),
            None
        );

        shared.review.hosts.set(vec![host("Git.Example.Test")]);
        let repo = super::classify_url(&shared, url, ForgeSetting::Auto).unwrap();
        assert_eq!(repo.forge, Forge::Gitlab);
        assert_eq!(repo.path, "team/app/api");
        assert_eq!(repo.web_url, "https://git.example.test/team/app/api");

        assert_eq!(
            super::classify_url(&shared, url, ForgeSetting::None),
            None
        );
        assert_eq!(
            super::classify_url(
                &shared,
                "https://github.com.evil.example/o/r.git",
                ForgeSetting::Auto
            ),
            None
        );
    }
}
