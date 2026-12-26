//! What a checkout's git configuration says of a remote, as evidence that a
//! repository verified for it is still the one it names (ADR 0272).

use std::path::Path;

use ensemblr_core::forge::ForgeSetting;
use ensemblr_core::project_key;
use gix::Repository;
use gix::bstr::BStr;
use gix::remote::Direction;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use super::read;

/// What a checkout's git configuration said of its remote, kept as digests so
/// that no address is stored: the evidence a verified repository stands on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RemoteKey {
    /// The `git.forge` setting.
    setting: ForgeSetting,
    /// The remote's name and addresses, without their credentials.
    addresses: String,
    /// What decides the repository `gh` takes the checkout for; `None` as
    /// evidence for a repository an address named, where `gh` had no say.
    default: Option<String>,
}

impl RemoteKey {
    /// Reads what `repo` says of `remote` under `setting`, and its addresses as
    /// [`read::remote_urls`] gives them.
    ///
    /// # Errors
    ///
    /// gix's error when the remote's section can't be read.
    pub(crate) fn read(
        repo: &Repository,
        remote: &str,
        setting: ForgeSetting,
    ) -> gix::Result<(Self, Vec<String>)> {
        let urls = read::remote_urls(repo, remote)?;
        let bare = urls.iter().map(|url| bare(url));
        let key = Self {
            setting,
            addresses: digest(std::iter::once(remote.to_owned()).chain(bare)),
            default: Some(default_digest(repo)),
        };
        Ok((key, urls))
    }

    /// The `git.forge` setting it was read under.
    pub(crate) fn setting(&self) -> ForgeSetting {
        self.setting
    }

    /// This as evidence for a repository verified now: with what decides `gh`'s
    /// default only when `gh` was `asked`.
    pub(crate) fn evidence(&self, asked: bool) -> Self {
        Self {
            default: self.default.clone().filter(|_| asked),
            ..self.clone()
        }
    }

    /// Whether what this is evidence of still stands when the checkout says
    /// `now`.
    pub(crate) fn holds(&self, now: &Self) -> bool {
        self.setting == now.setting && self.same_remote(now)
    }

    /// [`Self::holds`] whatever the setting is, which `gh` doesn't know of.
    pub(crate) fn same_remote(&self, now: &Self) -> bool {
        self.addresses == now.addresses && (self.default.is_none() || self.default == now.default)
    }

    /// Whether it holds for `remote` in the checkout whose git directory is
    /// `root`, read now; not when that can't be read.
    pub(crate) fn holds_in(&self, root: &Path, remote: &str) -> bool {
        read::open(root)
            .and_then(|repo| Self::read(&repo, remote, self.setting))
            .is_ok_and(|(now, _)| self.holds(&now))
    }
}

/// A digest of what `gh` picks its default from in `repo`: each remote's name,
/// its `gh-resolved` mark and where it fetches from and pushes to, in the order
/// of the names. The addresses are those in effect, so included files and
/// rewrites count by what they change.
fn default_digest(repo: &Repository) -> String {
    let config = repo.config_snapshot();
    digest(repo.remote_names().into_iter().map(|name| {
        let resolved = config.string(&format!("remote.{name}.gh-resolved"));
        let marked = [name.to_string(), resolved.unwrap_or_default().to_string()];
        digest(marked.into_iter().chain(addresses(repo, name.as_ref())))
    }))
}

/// Where the remote `name` of `repo` fetches from, empty when nowhere, then
/// where it pushes to, without credentials. Nothing at all when gix can't read
/// the remote.
fn addresses(repo: &Repository, name: &BStr) -> Vec<String> {
    let Ok(remote) = repo.find_remote(name) else {
        return Vec::new();
    };
    let address = |url: &gix::Url| bare(&url.to_bstring().to_string());
    let fetched = remote.url(Direction::Fetch).map(address);
    let pushed = remote.urls(Direction::Push).map(address);
    std::iter::once(fetched.unwrap_or_default())
        .chain(pushed)
        .collect()
}

/// `url` without its credentials: its host and path, or all of it when it names
/// no repository on a host.
fn bare(url: &str) -> String {
    project_key::authority_and_path(url)
        .map_or_else(|| url.to_owned(), |(host, path)| format!("{host}/{path}"))
}

/// The SHA-256 of `parts` in hex, each framed by its length so that no other
/// list of parts has the same one.
fn digest<T: AsRef<[u8]>>(parts: impl IntoIterator<Item = T>) -> String {
    let framed = parts.into_iter().fold(Sha256::new(), |hasher, part| {
        let part = part.as_ref();
        hasher
            .chain_update(part.len().to_le_bytes())
            .chain_update(part)
    });
    format!("{:x}", framed.finalize())
}
