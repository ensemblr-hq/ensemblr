//! Which repository `gh` says a checkout is, for a remote whose host names no
//! forge. An answer with the remote's own path is kept while the address and
//! the git configuration stand; a failed or different one only for
//! [`ASK_AGAIN`], so that reads nobody asked for don't run `gh` each time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use ensemblr_core::forge::ForgeRepo;
use ensemblr_core::project_key;
use ensemblr_protocol::Failure;
use tokio::time::Instant;

use crate::config::Config;
use crate::state::lock;

/// How long a failed or different answer stands for a passive read.
pub(crate) const ASK_AGAIN: Duration = Duration::from_secs(60);

/// One daemon's lookups, one per checkout and remote name.
#[derive(Debug, Default)]
pub(crate) struct Lookups(Mutex<HashMap<(PathBuf, String), Arc<Lookup>>>);

/// One remote's lookup for one address and git configuration. Its readers
/// share the `gh` call that holds `answer`.
#[derive(Debug)]
struct Lookup {
    url: String,
    config: Option<SystemTime>,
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
    /// that of `url`, the address git fetches `remote` from; `None` when it
    /// names another or none, or `url` names none.
    ///
    /// # Errors
    ///
    /// What `gh` failed with, also answered for [`ASK_AGAIN`].
    pub(crate) async fn repository(
        &self,
        config: &Config,
        root: &Path,
        (remote, url): (&str, &str),
    ) -> Result<Option<ForgeRepo>, Failure> {
        let Some((_, path)) = project_key::authority_and_path(url) else {
            return Ok(None);
        };
        let lookup = self.entry((root, remote), url, config_stamp(root).await);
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

    /// The lookup of `remote` in `root` for `url` and `config`, a new one when
    /// either changed or the configuration has no stamp. A call still running
    /// for the old one answers only its own readers.
    fn entry(
        &self,
        (root, remote): (&Path, &str),
        url: &str,
        config: Option<SystemTime>,
    ) -> Arc<Lookup> {
        let key = (root.to_path_buf(), remote.to_owned());
        let mut lookups = lock(&self.0);
        if let Some(known) = lookups
            .get(&key)
            .filter(|known| config.is_some() && known.config == config && known.url == url)
        {
            return Arc::clone(known);
        }
        let new = Arc::new(Lookup {
            url: url.to_owned(),
            config,
            answer: tokio::sync::Mutex::default(),
        });
        lookups.insert(key, Arc::clone(&new));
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

/// When the git configuration of the checkout at `root` was last written;
/// `None` when that can't be read.
async fn config_stamp(root: &Path) -> Option<SystemTime> {
    let root = root.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let repo = crate::git::read::open(&root).ok()?;
        std::fs::metadata(repo.common_dir().join("config"))
            .ok()?
            .modified()
            .ok()
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A configuration that can't be stamped is never taken to be unchanged.
    #[test]
    fn only_a_stamped_configuration_keeps_a_lookup() {
        let lookups = Lookups::default();
        let entry = |config| lookups.entry((Path::new("/checkout"), "origin"), "gh:me/app", config);
        let stamp = Some(SystemTime::UNIX_EPOCH);
        assert!(!Arc::ptr_eq(&entry(None), &entry(None)));
        assert!(Arc::ptr_eq(&entry(stamp), &entry(stamp)));
    }
}
