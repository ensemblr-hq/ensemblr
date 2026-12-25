//! What a checkout's git configuration says of a remote, as evidence that a
//! repository verified for it is still the one it names (ADR 0272).

use std::path::Path;

use ensemblr_core::forge::ForgeSetting;
use ensemblr_core::project_key;
use gix::Repository;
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
        let bare = urls.iter().map(|url| {
            project_key::authority_and_path(url)
                .map_or_else(|| url.clone(), |(host, path)| format!("{host}/{path}"))
        });
        let key = Self {
            setting,
            addresses: digest(std::iter::once(remote.to_owned()).chain(bare)),
            default: Some(remotes_digest(repo)),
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

/// A digest of everything in effect in `repo` that decides which remote, at
/// which address, a tool takes for its default: the `remote` and `url` sections
/// of its own configuration, the user's, and every file they include.
fn remotes_digest(repo: &Repository) -> String {
    let config = repo.config_snapshot();
    let deciding = config.plumbing().sections().filter(|section| {
        let name = section.header().name();
        name.eq_ignore_ascii_case(b"remote") || name.eq_ignore_ascii_case(b"url")
    });
    digest(deciding.map(|section| section.to_bstring()))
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
