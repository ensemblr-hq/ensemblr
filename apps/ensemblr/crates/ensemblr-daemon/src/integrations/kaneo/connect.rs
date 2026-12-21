//! Account installation validates the instance contract before keeping anything.
use super::{
    Arc, Failure, KaneoAccountId, Response, Shared, accounts, call, changed, implementation,
    problem,
};
use ensemblr_core::integrations::Person;
use ensemblr_kaneo::{Credential, Endpoints, Token, client, model};
use ensemblr_protocol::{
    IntegrationsResponse, KaneoAccountInfo, KaneoAccountState, KaneoCredentialKind,
    KaneoOrganization, SecretValue,
};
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
    let _guard = shared.integrations.kaneo.connecting.lock().await;
    let id = accounts::all(shared)
        .into_iter()
        .find(|a| a.address == endpoints.web && a.user.id == user.id)
        .map_or_else(|| KaneoAccountId::from_uuid(uuid::Uuid::now_v7()), |a| a.id);
    let lane = call::lane(shared, id);
    let _account_guard = lane.lock().await;
    let info = KaneoAccountInfo {
        id,
        address: endpoints.web,
        api_address: endpoints.api,
        user: Person {
            id: user.id,
            name: user.name,
        },
        organizations: organizations
            .into_iter()
            .map(|o| KaneoOrganization {
                id: o.id,
                name: o.name,
                slug: o.slug,
            })
            .collect(),
        state: KaneoAccountState::Connected,
        expires_at,
        capabilities: implementation::capabilities(),
    };
    shared
        .integrations
        .keyring
        .set_and_commit(
            &super::super::keyring::kaneo_key(id, &info.api_address),
            "Kaneo",
            &ensemblr_secrets::Secret::from(key.expose().to_owned()),
            || accounts::save(shared, &info, kind),
        )
        .await?;
    if let Err(error) = shared
        .integrations
        .keyring
        .delete_prefix_except(
            &ensemblr_secrets::Key::new(format!("kaneo:{id}:credential")),
            &super::super::keyring::kaneo_key(id, &info.api_address),
        )
        .await
    {
        tracing::warn!(%error, "couldn't remove obsolete Kaneo endpoint credentials");
    }
    changed(shared);
    Ok(Response::Integrations(
        IntegrationsResponse::KaneoSignedIn { account: info },
    ))
}
