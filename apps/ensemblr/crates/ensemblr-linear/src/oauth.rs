//! OAuth 2.0 with PKCE against Linear (its public docs): the authorize URL
//! the browser opens, the code's exchange, the refresh (which rotates the
//! refresh token), and revocation. No `client_secret` ships: PKCE makes it
//! optional. A failed answer is read only for its `error` field.

use serde::Deserialize;

use crate::http::{self, Body, MAX_JSON};
use crate::{Endpoints, LinearError, Token};

/// The scopes Ensemblr asks for.
pub const SCOPES: &str = "read,write";

/// What a successful exchange or refresh gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tokens {
    /// The access token.
    pub access: Token,
    /// The new refresh token, if Linear sent one.
    pub refresh: Option<Token>,
    /// How many seconds the access token lives.
    pub expires_in: u64,
}

/// The page the browser opens: `client_id`, the redirect, PKCE's S256
/// challenge, `state`, the scopes and `prompt=consent`, so a second
/// organization can be picked.
#[must_use]
pub fn authorize_url(
    endpoints: &Endpoints,
    client_id: &str,
    redirect_uri: &str,
    challenge: &str,
    state: &str,
) -> String {
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPES)
        .append_pair("state", state)
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "consent")
        .finish();
    format!("{}?{query}", endpoints.authorize)
}

/// Exchanges a callback's `code` for tokens.
///
/// # Errors
///
/// `InvalidGrant` for a refused code, `Denied`, `Unreachable` and the rest.
pub async fn exchange(
    endpoints: &Endpoints,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Tokens, LinearError> {
    let form = form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "authorization_code")
        .append_pair("code", code)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("client_id", client_id)
        .append_pair("code_verifier", verifier)
        .finish();
    tokens(endpoints, form).await
}

/// Refreshes with `refresh`; Linear answers a new refresh token, which
/// must be kept before the new access token is used.
///
/// # Errors
///
/// `InvalidGrant` when Linear refuses the refresh token: connect again.
pub async fn refresh(
    endpoints: &Endpoints,
    client_id: &str,
    refresh: &Token,
) -> Result<Tokens, LinearError> {
    let form = form_urlencoded::Serializer::new(String::new())
        .append_pair("grant_type", "refresh_token")
        .append_pair("refresh_token", refresh.expose())
        .append_pair("client_id", client_id)
        .finish();
    tokens(endpoints, form).await
}

/// Revokes `token` with Linear.
///
/// # Errors
///
/// When Linear doesn't confirm it.
pub async fn revoke(endpoints: &Endpoints, token: &Token) -> Result<(), LinearError> {
    let form = form_urlencoded::Serializer::new(String::new())
        .append_pair("token", token.expose())
        .append_pair("token_type_hint", "access_token")
        .finish();
    let answer = http::post(endpoints.revoke.clone(), None, Body::Form(form), MAX_JSON).await?;
    match answer.status {
        200..=299 => Ok(()),
        status => Err(LinearError::Http { status }),
    }
}

#[derive(Deserialize)]
struct Granted {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct Refused {
    error: Option<String>,
}

async fn tokens(endpoints: &Endpoints, form: String) -> Result<Tokens, LinearError> {
    let answer = http::post(endpoints.token.clone(), None, Body::Form(form), MAX_JSON).await?;
    granted(answer.status, answer.reset_at_ms, &answer.body)
}

/// What a token endpoint's answer means.
fn granted(status: u16, reset_at_ms: Option<i64>, body: &[u8]) -> Result<Tokens, LinearError> {
    match status {
        200..=299 => {
            let granted: Granted =
                serde_json::from_slice(body).map_err(|_| LinearError::Malformed)?;
            Ok(Tokens {
                access: Token::new(granted.access_token),
                refresh: granted.refresh_token.map(Token::new),
                // Linear's access tokens live a day.
                expires_in: granted.expires_in.unwrap_or(86_400),
            })
        }
        429 => Err(LinearError::RateLimited { reset_at_ms }),
        400..=499 => Err(serde_json::from_slice::<Refused>(body)
            .ok()
            .and_then(|refused| refused.error)
            .map_or(LinearError::Denied, |error| {
                LinearError::of_oauth_error(&error)
            })),
        status => Err(LinearError::Http { status }),
    }
}

#[cfg(test)]
mod tests {
    use super::{authorize_url, granted};
    use crate::{Endpoints, LinearError};

    #[test]
    fn the_authorize_url_carries_pkce_state_scopes_and_consent() {
        let endpoints = Endpoints::local("http://127.0.0.1:9", "client");
        let url = authorize_url(
            &endpoints,
            "client",
            "http://127.0.0.1:41783/callback",
            "challenge",
            "st&te",
        );
        let parsed = url::Url::parse(&url).unwrap();
        let pairs: Vec<(String, String)> = parsed.query_pairs().into_owned().collect();
        let get = |key: &str| {
            pairs
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert!(url.starts_with("http://127.0.0.1:9/oauth/authorize?"));
        assert_eq!(get("client_id"), Some("client"));
        assert_eq!(get("redirect_uri"), Some("http://127.0.0.1:41783/callback"));
        assert_eq!(get("response_type"), Some("code"));
        assert_eq!(get("scope"), Some("read,write"));
        assert_eq!(get("state"), Some("st&te"));
        assert_eq!(get("code_challenge"), Some("challenge"));
        assert_eq!(get("code_challenge_method"), Some("S256"));
        assert_eq!(get("prompt"), Some("consent"));
    }

    #[test]
    fn a_refusal_is_its_error_field_and_never_its_text() {
        let body =
            br#"{"error":"invalid_grant","error_description":"token lin_secret_123 reused"}"#;
        let error = granted(400, None, body).unwrap_err();
        assert_eq!(error, LinearError::InvalidGrant);
        assert!(!error.to_string().contains("lin_secret_123"));
        assert_eq!(
            granted(400, None, br#"{"error":"something new"}"#).unwrap_err(),
            LinearError::Malformed
        );
        assert_eq!(
            granted(429, Some(5), b"").unwrap_err(),
            LinearError::RateLimited {
                reset_at_ms: Some(5)
            }
        );
        let ok = granted(
            200,
            None,
            br#"{"access_token":"a","refresh_token":"r","expires_in":60}"#,
        )
        .unwrap();
        assert_eq!(ok.access.expose(), "a");
        assert_eq!(ok.expires_in, 60);
        assert!(!format!("{ok:?}").contains("\"a\""));
    }
}
