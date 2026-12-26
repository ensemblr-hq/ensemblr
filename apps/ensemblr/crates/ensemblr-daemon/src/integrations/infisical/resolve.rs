//! A launch's live resolution (plan §2.7, Ensemblr 0.2's ADR 0051 §4):
//! every launch asks Infisical, with no freshness window and a five-second
//! fetch deadline. Launches of one scope at once share one resolution. Good values
//! are kept in the keyring as the fallback, in the background; when
//! a read fails, the fallback is used with `infisical_fallback_used`.
//! A refusal removes the fallback. Without a fallback the layer is empty with
//! `infisical_unavailable`. It never fails a launch. Only each secret's name
//! and value are read; one Infisical hides from the identity is skipped,
//! with a debug line naming it.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::future::Future;
use std::sync::{Arc, LazyLock, Mutex};

use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_infisical::Scope;
use ensemblr_protocol::{AccountMatch, Failure, IntegrationsFailure, IntegrationsNotice};
use ensemblr_secrets::{Key, Secret};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::sync::watch;

use super::{RESOLVE_DEADLINE, Trouble, account, blocking, link};
use crate::integrations::{feed, local::keys};
use crate::shared::Shared;
use crate::state::lock;

/// What waits for a running resolution.
pub(super) type Waiting = watch::Receiver<Option<Arc<Resolved>>>;

/// Fallback writes queued behind the prior write of the same key. The map
/// holds a receiver until the last queued write finishes, so enqueuing is
/// ordered even when Tokio first polls the spawned tasks in another order.
type FallbackWrites = HashMap<Key, watch::Receiver<bool>>;
static FALLBACK_WRITES: LazyLock<Mutex<FallbackWrites>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// How a resolution went.
#[derive(Debug)]
pub(super) enum Resolved {
    /// Infisical answered.
    Live(Vec<(String, Secret)>),
    /// It didn't; these were kept from `since` (ms since the epoch).
    Fallback {
        values: Vec<(String, Secret)>,
        since: i64,
    },
    /// It didn't, and nothing was kept.
    Empty,
}

/// What the fallback keeps, as JSON in the keyring.
#[derive(Serialize, Deserialize)]
struct Kept {
    fetched_at: i64,
    values: Vec<(String, String)>,
}

/// The variables Infisical gives a process of `workspace` launching now:
/// none when it has no link, or no Machine Identity resolves it.
pub(crate) async fn resolve(shared: &Shared, workspace: WorkspaceId) -> Vec<(String, Secret)> {
    resolve_found(shared, link::find(shared, workspace), Some(workspace)).await
}

/// The variables Infisical gives an automation run of `project`: the link
/// is `worktree_link`, the `[infisical]` of the checkout's verified
/// settings, trusted as a worktree's is, so a project nobody approved is
/// ignored (ADR 0175, 0251). Empty when `project` is unknown.
pub(crate) async fn resolve_for_project(
    shared: &Shared,
    project: ProjectId,
    worktree_link: Option<ensemblr_core::settings::Infisical>,
) -> Vec<(String, Secret)> {
    let root = shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone());
    let Some(root) = root else {
        return Vec::new();
    };
    resolve_found(
        shared,
        link::find_in(shared, project, &root, worktree_link, None),
        None,
    )
    .await
}

/// `found`'s variables, with notices and the names list kept for `workspace`
/// when the process is a Workspace's. The list is replaced on every launch, so
/// one that gets nothing leaves it empty.
async fn resolve_found(
    shared: &Shared,
    found: Option<link::Found>,
    workspace: Option<WorkspaceId>,
) -> Vec<(String, Secret)> {
    let values = match found {
        Some(found) => values_of(shared, found, workspace).await,
        None => Vec::new(),
    };
    if let Some(workspace) = workspace {
        let names = values.iter().map(|(name, _)| name.clone()).collect();
        lock(&shared.integrations.infisical.names).insert(workspace, names);
    }
    values
}

/// The variables `found`'s link resolves to in `shared`, with a notice to
/// `workspace` when no Machine Identity or no value answers for it.
async fn values_of(
    shared: &Shared,
    found: link::Found,
    workspace: Option<WorkspaceId>,
) -> Vec<(String, Secret)> {
    let account = match link::account_for(shared, found.project, &found.link) {
        AccountMatch::Chosen { account } | AccountMatch::Matched { account } => account,
        AccountMatch::None | AccountMatch::Ambiguous { .. } => {
            feed::notice(
                shared,
                workspace,
                IntegrationsNotice::InfisicalNoAccountForLink,
            );
            return Vec::new();
        }
    };
    let link = found.link;
    let scope = Scope {
        project_id: link.project_id,
        environment: link.environment,
        path: link.path.unwrap_or_else(|| "/".to_owned()),
        recursive: link.recursive.unwrap_or(false),
    };
    let resolved = shared_resolution(shared, account, scope).await;
    match &*resolved {
        Resolved::Live(values) => values.clone(),
        Resolved::Fallback { values, since } => {
            feed::notice(
                shared,
                workspace,
                IntegrationsNotice::InfisicalFallbackUsed { since: *since },
            );
            values.clone()
        }
        Resolved::Empty => {
            feed::notice(shared, workspace, IntegrationsNotice::InfisicalUnavailable);
            Vec::new()
        }
    }
}

/// The resolution of `scope` with `account`: the one running, or a new one
/// this call runs while the others wait for it.
async fn shared_resolution(
    shared: &Shared,
    account: InfisicalAccountId,
    scope: Scope,
) -> Arc<Resolved> {
    let key = (account, scope);
    loop {
        let (runner, mut running) = {
            let mut map = lock(&shared.integrations.infisical.running);
            if let Some(running) = map.get(&key) {
                (None, running.clone())
            } else {
                let (sender, receiver) = watch::channel(None);
                map.insert(key.clone(), receiver.clone());
                (Some(sender), receiver)
            }
        };
        if let Some(sender) = runner {
            let guard = Running {
                shared,
                key: key.clone(),
                receiver: running,
            };
            let resolved = Arc::new(run(shared, key.0, &key.1).await);
            sender.send_replace(Some(Arc::clone(&resolved)));
            drop(guard);
            return resolved;
        }
        if let Ok(done) = running.wait_for(Option::is_some).await
            && let Some(done) = done.as_ref()
        {
            return Arc::clone(done);
        }
        // The one running was dropped before it finished: run one here.
        let mut map = lock(&shared.integrations.infisical.running);
        if map
            .get(&key)
            .is_some_and(|held| held.same_channel(&running))
        {
            map.remove(&key);
        }
    }
}

/// Takes a finished, or dropped, resolution out of the running ones.
struct Running<'a> {
    shared: &'a Shared,
    key: (InfisicalAccountId, Scope),
    receiver: Waiting,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        let mut running = lock(&self.shared.integrations.infisical.running);
        if running
            .get(&self.key)
            .is_some_and(|held| held.same_channel(&self.receiver))
        {
            running.remove(&self.key);
        }
    }
}

/// Resolves `scope` with `account` within the deadline, or uses the
/// fallback on a read failure. A refusal queues the fallback's removal behind
/// any pending write for that scope, and the launch doesn't wait for it.
async fn run(shared: &Shared, account: InfisicalAccountId, scope: &Scope) -> Resolved {
    let live = tokio::time::timeout(RESOLVE_DEADLINE, fetch(shared, account, scope)).await;
    match live {
        Ok(Ok(values)) => {
            keep(shared, account, scope, &values);
            Resolved::Live(values)
        }
        Ok(Err(error)) => {
            tracing::info!(%error, %account, "Infisical couldn't be read at a launch");
            if error.refused() {
                let key = fallback_key(account, scope);
                let keyring = shared.integrations.keyring.clone();
                let cleared = enqueue_fallback_write(key.clone(), async move {
                    if let Err(error) = keyring.delete(&key).await {
                        tracing::warn!(%error, %account, "couldn't clear a refused Infisical fallback");
                    }
                });
                drop(cleared);
                Resolved::Empty
            } else {
                fallback(shared, account, scope).await
            }
        }
        Err(_) => {
            tracing::info!(%account, "Infisical didn't answer within five seconds at a launch");
            fallback(shared, account, scope).await
        }
    }
}

/// The scope's values, logging in again once when Infisical refuses the
/// token.
async fn fetch(
    shared: &Shared,
    account: InfisicalAccountId,
    scope: &Scope,
) -> Result<Vec<(String, Secret)>, Trouble> {
    let row = account::row(shared, account).map_err(|_| ensemblr_infisical::Error::Unauthorized)?;
    let client = shared
        .integrations
        .infisical
        .client(&row.site_url, RESOLVE_DEADLINE)
        .map_err(|_| ensemblr_infisical::Error::InsecureUrl)?;
    for attempt in 0..2 {
        let token = account::token(shared, &row, RESOLVE_DEADLINE).await?;
        let asked = scope.clone();
        let answer = blocking(Arc::clone(&client), move |client| {
            client.secrets(&token, &asked)
        })
        .await
        .map_err(Trouble::from);
        match answer {
            Err(trouble) if trouble.refused() && attempt == 0 => {
                account::forget_token(shared, account);
            }
            Ok(secrets) => {
                for name in &secrets.hidden {
                    tracing::debug!(
                        name = name.as_str(),
                        "Infisical hides this secret's value: skipped"
                    );
                }
                return Ok(secrets.values);
            }
            Err(error) => return Err(error),
        }
    }
    Err(ensemblr_infisical::Error::Unauthorized.into())
}

/// The fallback's key for `scope` of `account`.
fn fallback_key(account: InfisicalAccountId, scope: &Scope) -> Key {
    let mut digest = Sha256::new();
    for part in [
        scope.project_id.as_str(),
        scope.environment.as_str(),
        scope.path.as_str(),
    ] {
        digest.update(part.as_bytes());
        digest.update([0]);
    }
    digest.update(if scope.recursive { b"1" } else { b"0" });
    let hex = digest
        .finalize()
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        });
    keys::infisical_fallback(account, &hex)
}

/// Keeps `values` as the fallback for `account` and `scope`. The
/// background write commits only while the identity still exists and
/// does not hold the daemon's data and socket locks open at shutdown.
fn keep(shared: &Shared, account: InfisicalAccountId, scope: &Scope, values: &[(String, Secret)]) {
    let kept = Kept {
        fetched_at: chrono::Utc::now().timestamp_millis(),
        values: values
            .iter()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect(),
    };
    let Ok(json) = serde_json::to_vec(&kept) else {
        return;
    };
    drop(kept);
    let key = fallback_key(account, scope);
    let keyring = shared.integrations.keyring.clone();
    let state = Arc::downgrade(&shared.state);
    let queued = enqueue_fallback_write(key.clone(), async move {
        let commit = || {
            state
                .upgrade()
                .is_some_and(|state| account::exists(&state, account))
                .then_some(())
                .ok_or(Failure::Integrations(
                    IntegrationsFailure::UnknownInfisicalAccount { account },
                ))
        };
        if keyring
            .set_and_commit(&key, "Infisical fallback", &Secret::from(json), commit)
            .await
            .is_err()
        {
            tracing::debug!("Infisical's fallback couldn't be kept");
        }
    });
    drop(queued);
}

/// Runs `write` after the writes already queued for `key`, and answers a
/// signal that settles once the write has. Enqueue order, rather than task
/// polling order, decides which fallback is last.
fn enqueue_fallback_write(
    key: Key,
    write: impl Future<Output = ()> + Send + 'static,
) -> watch::Receiver<bool> {
    let (finished, receiver) = watch::channel(false);
    let previous = lock(&FALLBACK_WRITES).insert(key.clone(), receiver.clone());
    let held = receiver.clone();
    tokio::spawn(async move {
        if let Some(mut previous) = previous {
            let _closed = previous.wait_for(|done| *done).await;
        }
        write.await;
        finished.send_replace(true);
        let mut writes = lock(&FALLBACK_WRITES);
        if writes
            .get(&key)
            .is_some_and(|current| current.same_channel(&held))
        {
            writes.remove(&key);
        }
    });
    receiver
}

/// The fallback of `scope`, if one was kept.
async fn fallback(shared: &Shared, account: InfisicalAccountId, scope: &Scope) -> Resolved {
    let kept = shared
        .integrations
        .keyring
        .get(&fallback_key(account, scope))
        .await
        .ok()
        .flatten()
        .and_then(|secret| serde_json::from_slice::<Kept>(secret.as_bytes()).ok());
    match kept {
        Some(kept) => Resolved::Fallback {
            since: kept.fetched_at,
            values: kept
                .values
                .into_iter()
                .map(|(name, value)| (name, Secret::from(value)))
                .collect(),
        },
        None => Resolved::Empty,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use ensemblr_core::integrations::InfisicalAccountId;
    use ensemblr_core::paths::Places;
    use ensemblr_core::settings::Infisical;
    use ensemblr_core::{ProjectId, WorkspaceId};
    use ensemblr_infisical::Scope;
    use ensemblr_infisical::fake::{FakeInfisical, Project};
    use ensemblr_protocol::LinkOrigin;
    use ensemblr_protocol::SecretValue;
    use ensemblr_secrets::Key;
    use tokio::sync::{Barrier, Notify};
    use tokio::task::JoinSet;

    use super::{
        FALLBACK_WRITES, Resolved, enqueue_fallback_write, fallback_key, keep, resolve_found,
        shared_resolution,
    };
    use crate::config::Config;
    use crate::integrations::infisical::account;
    use crate::integrations::infisical::link::Found;
    use crate::shared::Shared;
    use crate::state::lock;

    const CLIENT_ID: &str = "concurrent-machine";
    const CLIENT_SECRET: &str = "concurrent-secret";
    const CALLERS: usize = 64;

    struct Opened {
        _temp: tempfile::TempDir,
        fake: FakeInfisical,
        shared: Arc<Shared>,
        account: InfisicalAccountId,
        scope: Scope,
    }

    async fn opened() -> Opened {
        let temp = tempfile::tempdir().unwrap();
        let fake = FakeInfisical::start().await.unwrap();
        fake.identity(CLIENT_ID, CLIENT_SECRET);
        fake.seed(
            Project {
                id: "shared-project".to_owned(),
                name: "Shared".to_owned(),
                environments: vec!["dev".to_owned()],
            },
            "dev",
            "/",
            &[("API_KEY", "shared-value")],
        );
        let shared =
            Shared::open(Config::new(Places::under(temp.path())).without_file_watching()).unwrap();
        account::add(
            &shared,
            Some("Shared".to_owned()),
            &fake.url(),
            CLIENT_ID,
            &SecretValue::new(CLIENT_SECRET.to_owned()),
        )
        .await
        .unwrap();
        let account = account::rows(&shared)[0].id;
        let scope = Scope {
            project_id: "shared-project".to_owned(),
            environment: "dev".to_owned(),
            path: "/".to_owned(),
            recursive: false,
        };
        Opened {
            _temp: temp,
            fake,
            shared,
            account,
            scope,
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_launch_no_identity_resolves_forgets_the_last_names() {
        let Opened {
            _temp,
            fake,
            shared,
            ..
        } = opened().await;
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(1));
        let found = || {
            Some(Found {
                project: ProjectId::from_uuid(uuid::Uuid::from_u128(2)),
                link: Infisical {
                    project_id: "shared-project".to_owned(),
                    environment: "dev".to_owned(),
                    path: None,
                    recursive: None,
                    site_url: Some(fake.url()),
                    project_name: None,
                },
                origin: LinkOrigin::Committed,
            })
        };
        assert_eq!(
            resolve_found(&shared, found(), Some(workspace)).await.len(),
            1
        );
        assert_eq!(shared.integrations.infisical.names(workspace), ["API_KEY"]);
        fake.identity("second-machine", "second-secret");
        account::add(
            &shared,
            Some("Second".to_owned()),
            &fake.url(),
            "second-machine",
            &SecretValue::new("second-secret".to_owned()),
        )
        .await
        .unwrap();

        let values = resolve_found(&shared, found(), Some(workspace)).await;

        assert!(values.is_empty());
        assert!(shared.integrations.infisical.names(workspace).is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 8)]
    async fn concurrent_first_resolutions_share_one_request() {
        let Opened {
            _temp,
            fake,
            shared,
            account,
            scope,
        } = opened().await;
        let barrier = Arc::new(Barrier::new(CALLERS + 1));
        let mut calls = JoinSet::new();
        for _ in 0..CALLERS {
            let barrier = Arc::clone(&barrier);
            let shared = Arc::clone(&shared);
            let scope = scope.clone();
            calls.spawn(async move {
                barrier.wait().await;
                shared_resolution(&shared, account, scope).await
            });
        }
        barrier.wait().await;

        while let Some(answer) = calls.join_next().await {
            assert!(matches!(&*answer.unwrap(), Resolved::Live(_)));
        }
        let requests = fake.requests();
        assert_eq!(
            requests
                .iter()
                .filter(|request| request.as_str() == "GET /api/v4/secrets")
                .count(),
            1,
            "{requests:?}"
        );
        shared.close();
    }

    /// A refused login empties the resolution and removes the fallback for its scope.
    #[tokio::test]
    async fn refused_identity_loses_its_fallback() {
        let Opened {
            _temp,
            fake,
            shared,
            account,
            scope,
        } = opened().await;
        let key = fallback_key(account, &scope);
        assert!(matches!(
            &*shared_resolution(&shared, account, scope.clone()).await,
            Resolved::Live(_)
        ));
        let pending = lock(&FALLBACK_WRITES).get(&key).cloned();
        if let Some(mut pending) = pending {
            drop(pending.wait_for(|done| *done).await.unwrap());
        }
        let keyring = &shared.integrations.keyring;
        assert!(keyring.get(&key).await.unwrap().is_some());

        fake.expire_tokens();
        fake.reject_login();

        assert!(matches!(
            &*shared_resolution(&shared, account, scope).await,
            Resolved::Empty
        ));
        let pending = lock(&FALLBACK_WRITES).get(&key).cloned();
        if let Some(mut pending) = pending {
            drop(pending.wait_for(|done| *done).await.unwrap());
        }
        assert!(keyring.get(&key).await.unwrap().is_none());
        shared.close();
    }

    /// Removing an identity while a fallback write is pending leaves no kept values.
    #[tokio::test]
    async fn queued_fallback_cannot_recreate_removed_identitys_values() {
        let Opened {
            _temp,
            fake: _fake,
            shared,
            account,
            scope,
        } = opened().await;
        let keyring = &shared.integrations.keyring;
        let key = fallback_key(account, &scope);
        let barrier = keyring.change_barrier().await;
        keep(
            &shared,
            account,
            &scope,
            &[("API_KEY".to_owned(), "late-value".to_owned().into())],
        );
        let mut pending = lock(&FALLBACK_WRITES).get(&key).cloned().unwrap();

        let (removed, ()) = tokio::join!(
            biased;
            account::remove(&shared, account),
            async { drop(barrier) },
        );
        removed.unwrap();
        drop(pending.wait_for(|done| *done).await.unwrap());
        assert!(keyring.get(&key).await.unwrap().is_none());
        shared.close();
    }

    #[tokio::test]
    async fn fallback_writes_finish_in_fetch_order() {
        let key = Key::new("test:ordered-fallback");
        let written = Arc::new(Mutex::new(Vec::new()));
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());

        let first_written = Arc::clone(&written);
        let first_started = Arc::clone(&started);
        let first_release = Arc::clone(&release);
        let mut first = enqueue_fallback_write(key.clone(), async move {
            first_started.notify_one();
            first_release.notified().await;
            lock(&first_written).push("older");
        });
        started.notified().await;
        let second_written = Arc::clone(&written);
        let mut second = enqueue_fallback_write(key, async move {
            lock(&second_written).push("newer");
        });

        tokio::task::yield_now().await;
        assert!(
            lock(&written).is_empty(),
            "the newer write passed the older one"
        );
        release.notify_one();
        drop(first.wait_for(|done| *done).await.unwrap());
        drop(second.wait_for(|done| *done).await.unwrap());
        assert_eq!(*lock(&written), ["older", "newer"]);
    }
}
