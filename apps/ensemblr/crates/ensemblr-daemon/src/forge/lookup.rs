//! Which repository `gh` says a checkout is, for a remote whose host names no
//! forge. An answer with the remote's own path is kept while the address and
//! the git configuration stand; a failed or different one only for
//! [`ASK_AGAIN`], so that reads nobody asked for don't run `gh` each time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ensemblr_core::forge::ForgeRepo;
use ensemblr_core::project_key;
use ensemblr_protocol::Failure;
use tokio::time::Instant;

use super::Remote;
use crate::config::Config;
use crate::git::remote::RemoteKey;
use crate::state::lock;

/// How long a failed or different answer stands for a passive read.
pub(crate) const ASK_AGAIN: Duration = Duration::from_secs(60);

/// One daemon's lookups, one per checkout and remote name.
#[derive(Debug, Default)]
pub(crate) struct Lookups(Mutex<HashMap<(PathBuf, String), Arc<Lookup>>>);

/// One remote's lookup under one git configuration. Its readers share the `gh`
/// call that holds `answer`.
#[derive(Debug)]
struct Lookup {
    key: RemoteKey,
    answer: tokio::sync::Mutex<Option<Answer>>,
}

/// What `gh` answered, and when.
type Answer = (Instant, Result<Option<ForgeRepo>, Failure>);

impl Lookup {
    /// Whether it named the remote's repository; `None` while `gh` runs.
    fn named(&self) -> Option<bool> {
        let answer = self.answer.try_lock().ok()?;
        Some(matches!(*answer, Some((_, Ok(Some(_))))))
    }
}

impl Lookups {
    /// The repository `gh` names in the checkout at `root`, when its path is
    /// that of the address git fetches `remote` from; `None` when it names
    /// another or none, or that address names none.
    ///
    /// # Errors
    ///
    /// What `gh` failed with, also answered for [`ASK_AGAIN`].
    pub(crate) async fn repository(
        &self,
        config: &Config,
        root: &Path,
        remote: &Remote,
    ) -> Result<Option<ForgeRepo>, Failure> {
        let fetched_from = remote.urls.last();
        let Some((_, path)) = fetched_from.and_then(|url| project_key::authority_and_path(url))
        else {
            return Ok(None);
        };
        let lookup = self.entry(root, remote);
        let mut answer = lookup.answer.lock().await;
        if let Some((at, known)) = &*answer
            && (matches!(known, Ok(Some(_))) || at.elapsed() < ASK_AGAIN)
        {
            return known.clone();
        }
        let found = crate::gh::repository_at(config, root)
            .await
            .map(|repo| repo.filter(|repo| repo.path.eq_ignore_ascii_case(&path)));
        *answer = Some((Instant::now(), found.clone()));
        found
    }

    /// The lookup of `remote` in `root`, whatever the `git.forge` setting, a new
    /// one when the git configuration says something else. A call still running
    /// for the old one answers only its own readers.
    fn entry(&self, root: &Path, remote: &Remote) -> Arc<Lookup> {
        let at = (root.to_path_buf(), remote.name.clone());
        let mut lookups = lock(&self.0);
        if let Some(known) = lookups
            .get(&at)
            .filter(|known| known.key.same_remote(&remote.key))
        {
            return Arc::clone(known);
        }
        let new = Arc::new(Lookup {
            key: remote.key.clone(),
            answer: tokio::sync::Mutex::default(),
        });
        lookups.insert(at, Arc::clone(&new));
        new
    }

    /// For a read the user asked for: has the next one of each remote of `root`
    /// run `gh` unless it already named the repository. A call still running is
    /// shared.
    pub(crate) fn retry(&self, root: &Path) {
        lock(&self.0).retain(|(at, _), lookup| at != root || lookup.named() != Some(false));
    }

    /// Drops every lookup that hasn't named its repository, the running ones
    /// too: the sign-in they ran under may be gone.
    pub(crate) fn forget_unnamed(&self) {
        lock(&self.0).retain(|_, lookup| lookup.named() == Some(true));
    }
}
