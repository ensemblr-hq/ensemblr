//! Account installation validates the instance contract before keeping anything.
use super::{
    Arc, Failure, KaneoAccountId, Response, Shared, accounts, call, changed, implementation,
    problem, sync,
};
use ensemblr_core::fleet::sync::ItemKey;
use ensemblr_core::integrations::Person;
use ensemblr_kaneo::{Credential, Endpoints, Token, client, model, pacing::Pacer};

use crate::fleet::items::{self, Change};
use ensemblr_protocol::{
    IntegrationsResponse, KaneoAccountInfo, KaneoAccountState, KaneoCredentialKind,
    KaneoOrganization, SecretValue,
};
/// Returns what the instance at `endpoints` calls itself. A failure is logged
/// and answers `None`, as a missing name does: neither fails a connect or sync.
pub(super) async fn instance_name(endpoints: &Endpoints) -> Option<String> {
    client::instance_name(endpoints)
        .await
        .unwrap_or_else(|error| {
            tracing::debug!(%error, "couldn't read the Kaneo instance's name");
            None
        })
}

/// What an instance said about a key, before anything of it is kept.
struct Proven {
    endpoints: Endpoints,
    user: model::User,
    organizations: Vec<model::Organization>,
    name: Option<String>,
}

/// Returns `listed` as an account records it, sorted by id, so that an answer
/// in another order is no change.
pub(super) fn organizations(listed: Vec<model::Organization>) -> Vec<KaneoOrganization> {
    let mut organizations: Vec<_> = listed
        .into_iter()
        .map(|o| KaneoOrganization {
            id: o.id,
            name: o.name,
            slug: o.slug,
        })
        .collect();
    organizations.sort_by(|a, b| a.id.cmp(&b.id));
    organizations
}

/// Validates `address`, `api_address` and `key`, keeping identity and kind/expiry in `shared`.
/// # Errors
/// Returns address, spec, credential, service or keyring failures; failed validation installs nothing.
pub(super) async fn connect(
    shared: &Arc<Shared>,
    address: &str,
    api_address: Option<&str>,
    key: SecretValue,
    kind: KaneoCredentialKind,
    expires_at: Option<i64>,
) -> Result<Response, Failure> {
    let endpoints = if address.is_empty() && api_address.is_none() {
        shared.config.integrations.kaneo.clone()
    } else {
        Endpoints::new(address, api_address).map_err(|error| problem::failure(&error))?
    };
    if matches!(kind, KaneoCredentialKind::Session)
        && expires_at.is_none_or(|at| at <= chrono::Utc::now().timestamp_millis())
    {
        return Err(problem::failure(&ensemblr_kaneo::KaneoError::Unauthorized));
    }
    let proven = prove(shared, endpoints, &key).await?;
    let info = install(shared, proven, &key, kind, expires_at).await?;
    changed(shared);
    Ok(Response::Integrations(
        IntegrationsResponse::KaneoSignedIn { account: info },
    ))
}

/// Asks the instance at `endpoints` who `key` is and what it reaches, telling
/// `shared`'s clients when its release lacks an operation.
/// # Errors
/// Returns spec, credential or service failures.
async fn prove(
    shared: &Arc<Shared>,
    endpoints: Endpoints,
    key: &SecretValue,
) -> Result<Proven, Failure> {
    let credential = Credential::ApiKey(Token::new(key.expose().to_owned()));
    let spec = client::get::<serde_json::Value>(&endpoints, &credential, "/openapi", None)
        .await
        .map_err(|error| problem::failure(&error))?;
    if let Err(error) = ensemblr_kaneo::spec::check(&spec.data) {
        if let ensemblr_kaneo::KaneoError::SpecMismatch { missing, floor } = &error {
            super::super::feed::notice(
                shared,
                None,
                ensemblr_protocol::IntegrationsNotice::KaneoSpecRefused {
                    missing: missing.clone(),
                    floor: (*floor).into(),
                },
            );
        }
        return Err(problem::failure(&error));
    }
    let user = client::get::<model::User>(&endpoints, &credential, "/user/me", None)
        .await
        .map_err(|error| problem::failure(&error))?
        .data;
    let organizations =
        client::get::<Vec<model::Organization>>(&endpoints, &credential, "/workspace", None)
            .await
            .map_err(|error| problem::failure(&error))?
            .data;
    let name = instance_name(&endpoints).await;
    Ok(Proven {
        endpoints,
        user,
        organizations,
        name,
    })
}

/// The account a connect installs over, with the locks that keep it so.
pub(crate) struct Claim<'a> {
    pub(crate) id: KaneoAccountId,
    /// What is on record, or `None` for an account yet to be made.
    known: Option<KaneoAccountInfo>,
    pub(crate) progress: tokio::sync::OwnedMutexGuard<sync::Progress>,
    _connecting: tokio::sync::MutexGuard<'a, ()>,
}

/// The item the Fleet shares for the account `info`.
pub(super) fn item(info: &KaneoAccountInfo) -> ItemKey {
    ItemKey::Kaneo {
        address: info.address.clone(),
        user: info.user.id.clone(),
    }
}

/// Returns the account of the person `user` at the web address `address` in
/// `shared`, or `None` when they have none there.
fn account_of(shared: &Shared, address: &str, user: &str) -> Option<KaneoAccountInfo> {
    accounts::all(shared)
        .into_iter()
        .find(|a| a.address == address && a.user.id == user)
}

/// Claims the account of `user` at `address` in `shared`, under a new id when
/// they have none: takes its sync lane, then `connecting`, and looks it up
/// again, starting over when the answer changed during the wait for the lane.
/// So `connecting`, which every sign-in and sign-out takes, is never held
/// while a sync is awaited.
pub(crate) async fn claim<'a>(shared: &'a Shared, address: &str, user: &str) -> Claim<'a> {
    loop {
        let candidate = account_of(shared, address, user).map(|a| a.id);
        let id = candidate.unwrap_or_else(|| KaneoAccountId::from_uuid(uuid::Uuid::now_v7()));
        let progress = sync::lane(shared, id).lock_owned().await;
        let connecting = shared.integrations.kaneo.connecting.lock().await;
        let known = account_of(shared, address, user);
        if known.as_ref().map(|a| a.id) == candidate {
            return Claim {
                id,
                known,
                progress,
                _connecting: connecting,
            };
        }
    }
}

/// [`claim`] without waiting: `None` when the account's sync lane or
/// `connecting` is taken, or the account of `user` at `address` in `shared`
/// changed meanwhile.
pub(crate) fn try_claim<'a>(shared: &'a Shared, address: &str, user: &str) -> Option<Claim<'a>> {
    let candidate = account_of(shared, address, user).map(|a| a.id);
    let id = candidate.unwrap_or_else(|| KaneoAccountId::from_uuid(uuid::Uuid::now_v7()));
    let progress = sync::lane(shared, id).try_lock_owned().ok()?;
    let connecting = shared.integrations.kaneo.connecting.try_lock().ok()?;
    let known = account_of(shared, address, user);
    (known.as_ref().map(|a| a.id) == candidate).then_some(Claim {
        id,
        known,
        progress,
        _connecting: connecting,
    })
}

/// Keeps `proven`'s account and its `key` of `kind`, expiring at `expires_at`,
/// in `shared`, over the same person's account at the same address. That
/// account starts again with a fresh call budget, which the next answer's
/// headers correct, and no pending sync, so its next refresh is a full one.
/// Returns the account as kept. Takes its sync lane, `connecting` and its
/// call lane, in that order.
/// # Errors
/// Returns keyring or storage failures, leaving the account as it was.
async fn install(
    shared: &Arc<Shared>,
    proven: Proven,
    key: &SecretValue,
    kind: KaneoCredentialKind,
    expires_at: Option<i64>,
) -> Result<KaneoAccountInfo, Failure> {
    let mut claim = claim(shared, &proven.endpoints.web, &proven.user.id).await;
    let id = claim.id;
    let calls = call::lane(shared, id);
    let mut budget = calls.lock().await;
    let turn = shared.fleet.items.lock().await;
    let info = KaneoAccountInfo {
        id,
        address: proven.endpoints.web,
        api_address: proven.endpoints.api,
        user: Person {
            id: proven.user.id,
            name: proven.user.name,
        },
        organizations: organizations(proven.organizations),
        state: KaneoAccountState::Connected,
        expires_at,
        capabilities: implementation::capabilities(),
        instance_name: proven
            .name
            .or_else(|| claim.known.and_then(|a| a.instance_name)),
    };
    let change = Change {
        key: item(&info),
        me: items::me(shared),
        deleted: false,
        existing: accounts::all(shared).iter().any(|account| account.id == id),
        fresh: items::kaneo_fresh(expires_at),
    };
    shared
        .integrations
        .keyring
        .set_and_commit(
            &super::super::keyring::kaneo_key(id, &info.api_address),
            "Kaneo",
            &ensemblr_secrets::Secret::from(key.expose().to_owned()),
            || {
                accounts::save(shared, &info, kind, |sql| {
                    change.record(sql, Some(&id.to_string()))
                })
            },
        )
        .await?;
    drop(turn);
    crate::fleet::share_soon(shared);
    *claim.progress = sync::Progress::default();
    *budget = Pacer::new();
    forget_other_endpoints(shared, &info).await;
    Ok(info)
}

/// Removes from `shared`'s keyring the credentials `info`'s account has for
/// other endpoints than its own, logging a failure.
async fn forget_other_endpoints(shared: &Arc<Shared>, info: &KaneoAccountInfo) {
    if let Err(error) = shared
        .integrations
        .keyring
        .delete_prefix_except(
            &ensemblr_secrets::Key::new(format!("kaneo:{}:credential", info.id)),
            &super::super::keyring::kaneo_key(info.id, &info.api_address),
        )
        .await
    {
        tracing::warn!(%error, "couldn't remove obsolete Kaneo endpoint credentials");
    }
}
