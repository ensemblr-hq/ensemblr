//! Ensemblr's Linear client (phase 14, Builder B), written against
//! Linear's public API (ADR 0103): OAuth 2.0 with PKCE and its loopback
//! callback, token refresh and revocation, the GraphQL documents the
//! daemon sends, and the uploads Linear's images live on. A mechanism only
//! (ADR 0104): accounts, the cache, merging and every rule are the
//! daemon's. Tokens never reach an error, a `Debug` or a log line.
//!
//! [`Endpoints`] says where Linear is: [`Endpoints::production`] in the
//! daemon's `main.rs` alone, the fake's (feature `fake`) in tests.

#[cfg(feature = "fake")]
pub mod fake;

// Builder B's modules, beside the lead's `Endpoints`.
pub mod assets;
pub mod client;
mod error;
mod http;
pub mod model;
pub mod oauth;
pub mod queries;

pub use ensemblr_oauth::{callback, pkce};
pub use error::LinearError;
pub use ensemblr_oauth::token::Token;

/// Where Linear answers, and how this build signs in to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    /// The page the browser opens to authorize.
    pub authorize: String,
    /// Where a code or a refresh token becomes tokens.
    pub token: String,
    /// Where a token is revoked.
    pub revoke: String,
    /// The GraphQL endpoint.
    pub graphql: String,
    /// The one host images are fetched from with an account's token;
    /// any other is refused.
    pub uploads_host: String,
    /// The loopback ports the callback tries, in order: Linear matches a
    /// redirect URI exactly, so production's are the five registered
    /// with the OAuth app; tests pass `[0]`.
    pub callback_ports: Vec<u16>,
    /// The OAuth app's client id this build carries, if any; config.json's
    /// `app.linear.clientId` overrides the production app shared with
    /// Ensemblr 0.2. Local endpoints may leave it unset.
    pub client_id: Option<String>,
}

/// The ports production's redirect URIs name, `http://127.0.0.1:<port>/callback`.
pub const CALLBACK_PORTS: [u16; 5] = [41_783, 41_784, 41_785, 41_786, 41_787];

impl Endpoints {
    /// Linear itself.
    #[must_use]
    pub fn production() -> Self {
        Self {
            authorize: "https://linear.app/oauth/authorize".to_owned(),
            token: "https://api.linear.app/oauth/token".to_owned(),
            revoke: "https://api.linear.app/oauth/revoke".to_owned(),
            graphql: "https://api.linear.app/graphql".to_owned(),
            uploads_host: "uploads.linear.app".to_owned(),
            callback_ports: CALLBACK_PORTS.to_vec(),
            // Ensemblr 0.2's public PKCE app, shared: the user added this
            // app's five callback URLs to it on 2026-10-26.
            client_id: Some("0206138b2824f086f7e5ec80288a7501".to_owned()),
        }
    }

    /// A Linear at `base` (`http://127.0.0.1:<port>`, the fake's), whose
    /// uploads are served from the same host, with the callback on any
    /// free port.
    #[must_use]
    pub fn local(base: &str, client_id: &str) -> Self {
        let base = base.trim_end_matches('/');
        let host = base
            .split_once("://")
            .map_or(base, |(_, rest)| rest)
            .to_owned();
        Self {
            authorize: format!("{base}/oauth/authorize"),
            token: format!("{base}/oauth/token"),
            revoke: format!("{base}/oauth/revoke"),
            graphql: format!("{base}/graphql"),
            uploads_host: host,
            callback_ports: vec![0],
            client_id: Some(client_id.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Endpoints;

    #[test]
    fn a_local_linear_is_all_loopback_and_takes_any_port() {
        let local = Endpoints::local("http://127.0.0.1:4000/", "fake-client");
        for url in [
            &local.authorize,
            &local.token,
            &local.revoke,
            &local.graphql,
        ] {
            assert!(url.starts_with("http://127.0.0.1:4000/"), "{url}");
        }
        assert_eq!(local.uploads_host, "127.0.0.1:4000");
        assert_eq!(local.callback_ports, [0]);
    }

    #[test]
    fn production_signs_in_with_the_app_shared_with_ensemblr_0_2() {
        assert_eq!(
            Endpoints::production().client_id.as_deref(),
            Some("0206138b2824f086f7e5ec80288a7501")
        );
    }
}
