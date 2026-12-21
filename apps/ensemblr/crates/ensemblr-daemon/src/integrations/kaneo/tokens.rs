//! Nonrotating credentials are read from the keyring at each operation.
use super::{Arc, Failure, KaneoAccountId, Shared, accounts, changed, problem};
use ensemblr_kaneo::{Credential, Token};
use ensemblr_protocol::{KaneoAccountState, KaneoCredentialKind};
/// Reads `id`'s credential from `shared`, rejecting expired sessions without a request.
/// # Errors
/// Returns keyring or Unauthorized failures; expiry marks Reconnect required
/// and announces it once.
pub(crate) async fn get(shared: &Arc<Shared>, id: KaneoAccountId) -> Result<Credential, Failure> {
    let row = accounts::get(shared, id)?;
    if row.state == KaneoAccountState::ReconnectRequired {
        return Err(problem::failure(&ensemblr_kaneo::KaneoError::Unauthorized));
    }
    if row
        .expires_at
        .is_some_and(|at| at <= chrono::Utc::now().timestamp_millis())
    {
        accounts::state(shared, id, KaneoAccountState::ReconnectRequired)?;
        changed(shared);
        return Err(problem::failure(&ensemblr_kaneo::KaneoError::Unauthorized));
    }
    let secret = shared
        .integrations
        .keyring
        .get(&super::super::keyring::kaneo_key(id, &row.api_address))
        .await?
        .ok_or(problem::failure(&ensemblr_kaneo::KaneoError::Unauthorized))?;
    let token = Token::new(secret.as_str().ok_or(Failure::Internal)?.to_owned());
    Ok(match accounts::kind(shared, id)? {
        KaneoCredentialKind::Session => Credential::Session(token),
        KaneoCredentialKind::ApiKey => Credential::ApiKey(token),
    })
}
