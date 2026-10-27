//! A launch's live resolution (plan §2.7, Ensemblr 0.2's ADR 0051 §4):
//! every launch asks Infisical, with no freshness window, five seconds end
//! to end; launches of one scope at once share one resolution. Good values
//! are kept in the keyring as the fallback, in the background; when
//! Infisical can't be read, the fallback is used with
//! `infisical_fallback_used`, else the layer is empty with
//! `infisical_unavailable`. It never fails a launch. Only each secret's name
//! and value are read; one Infisical hides from the identity is skipped,
//! with a debug line naming it.

use std::fmt::Write as _;
use std::sync::Arc;

use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_infisical::Scope;
use ensemblr_protocol::{AccountMatch, IntegrationsNotice};
use ensemblr_secrets::Secret;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use tokio::sync::watch;

use super::{RESOLVE_DEADLINE, account, blocking, link};
use crate::integrations::{feed, local::keys};
use crate::shared::Shared;
use crate::state::lock;

/// What waits for a running resolution.
pub(super) type Waiting = watch::Receiver<Option<Arc<Resolved>>>;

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
    let Some(found) = link::find(shared, workspace) else {
        return Vec::new();
    };
    let account = match link::account_for(shared, found.project, &found.link) {
        AccountMatch::Chosen { account } | AccountMatch::Matched { account } => account,
        AccountMatch::None | AccountMatch::Ambiguous { .. } => {
            feed::notice(
                shared,
                Some(workspace),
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
    let values = match &*resolved {
        Resolved::Live(values) => values.clone(),
        Resolved::Fallback { values, since } => {
            feed::notice(
                shared,
                Some(workspace),
                IntegrationsNotice::InfisicalFallbackUsed { since: *since },
            );
            values.clone()
        }
        Resolved::Empty => {
            feed::notice(
                shared,
                Some(workspace),
                IntegrationsNotice::InfisicalUnavailable,
            );
            Vec::new()
        }
    };
    let names = values.iter().map(|(name, _)| name.clone()).collect();
    lock(&shared.integrations.infisical.names).insert(workspace, names);
    values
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
        let running = lock(&shared.integrations.infisical.running)
            .get(&key)
            .cloned();
        let Some(mut running) = running else { break };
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
    let (sender, receiver) = watch::channel(None);
    lock(&shared.integrations.infisical.running).insert(key.clone(), receiver.clone());
    let guard = Running {
        shared,
        key: key.clone(),
        receiver,
    };
    let resolved = Arc::new(run(shared, key.0, &key.1).await);
    sender.send_replace(Some(Arc::clone(&resolved)));
    drop(guard);
    resolved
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

/// Resolves `scope` with `account` within the deadline, else the
/// fallback.
async fn run(shared: &Shared, account: InfisicalAccountId, scope: &Scope) -> Resolved {
    let live = tokio::time::timeout(RESOLVE_DEADLINE, fetch(shared, account, scope)).await;
    match live {
        Ok(Ok(values)) => {
            keep(shared, account, scope, &values);
            Resolved::Live(values)
        }
        Ok(Err(error)) => {
            tracing::info!(%error, %account, "Infisical couldn't be read at a launch");
            fallback(shared, account, scope).await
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
) -> Result<Vec<(String, Secret)>, ensemblr_infisical::Error> {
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
        .await;
        match answer {
            Err(ensemblr_infisical::Error::Unauthorized) if attempt == 0 => {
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
    Err(ensemblr_infisical::Error::Unauthorized)
}

/// The fallback's key for `scope` of `account`.
fn fallback_key(account: InfisicalAccountId, scope: &Scope) -> ensemblr_secrets::Key {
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

/// Keeps `values` as `scope`'s fallback, in the background: the launch
/// doesn't wait for the keyring.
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
    tokio::spawn(async move {
        let label = "Infisical fallback";
        if keyring.set(&key, label, &Secret::from(json)).await.is_err() {
            tracing::debug!("Infisical's fallback couldn't be kept");
        }
    });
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
