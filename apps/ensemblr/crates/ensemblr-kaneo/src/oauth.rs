//! Public-client dynamic registration and PKCE exchange; tokens never refresh.
use crate::{Endpoints, KaneoError, Token, client};
pub use ensemblr_oauth::{callback, pkce};
use serde::{Deserialize, Serialize};
use serde_json::json;
/// Dynamically registered public client.
#[derive(Debug, Deserialize, Serialize)]
pub struct Registration {
    pub client_id: String,
}
/// Granted bearer token and its remaining lifetime in seconds.
#[derive(Debug)]
pub struct Session {
    pub access: Token,
    pub expires_in: u64,
}
/// Registers a public client for `redirect_uri` on `endpoints`.
/// # Errors
/// Returns transport, HTTP or malformed-response errors.
pub async fn register(
    endpoints: &Endpoints,
    redirect_uri: &str,
) -> Result<Registration, KaneoError> {
    Ok(client::request(endpoints,None,"POST","/mcp/register",Some(json!({"client_name":"Ensemblr","redirect_uris":[redirect_uri],"token_endpoint_auth_method":"none","grant_types":["authorization_code"],"response_types":["code"]}))).await?.data)
}
/// Builds the browser URL from the registered client, redirect, S256 challenge and state.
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
        .append_pair("state", state)
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .finish();
    format!("{}/mcp/authorize?{query}", endpoints.api)
}
/// Exchanges the callback code using the original verifier and redirect.
/// # Errors
/// Returns typed HTTP, transport or decode failures.
pub async fn exchange(
    endpoints: &Endpoints,
    client_id: &str,
    code: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<Session, KaneoError> {
    let granted: client::Answer<Granted> = client::form(
        endpoints,
        "/mcp/token",
        &[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", verifier),
        ],
    )
    .await?;
    Ok(Session {
        access: Token::new(granted.data.access_token),
        expires_in: granted.data.expires_in,
    })
}
#[derive(Deserialize)]
struct Granted {
    access_token: String,
    expires_in: u64,
}

/// Binds any loopback port using Kaneo's browser result pages.
/// # Errors
/// Returns `PortsBusy` when no loopback listener can be created.
pub fn callback(
    state: String,
    timeout: std::time::Duration,
) -> Result<callback::Callback, callback::CallbackError> {
    callback::Callback::bind_with_pages(
        &[0],
        state,
        timeout,
        "<!doctype html><title>Ensemblr</title><p>Ensemblr is connected to Kaneo. You can close this tab.</p>",
        "<!doctype html><title>Ensemblr</title><p>Kaneo didn't connect. Close this tab and try again from Ensemblr.</p>",
    )
}
