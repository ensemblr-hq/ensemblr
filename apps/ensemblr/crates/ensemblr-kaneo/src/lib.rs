//! Kaneo REST mechanisms; account policy and persistence belong to the daemon.
pub mod client;
#[cfg(feature = "fake")]
pub mod fake;
pub mod model;
pub mod oauth;
pub mod pacing;
pub mod spec;
pub use ensemblr_oauth::token::Token;
pub use ensemblr_oauth::{callback, pkce};

/// Validated browser and REST base addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    pub web: String,
    pub api: String,
}
impl Endpoints {
    /// Validates browser and optional API addresses, preserving path prefixes.
    /// # Errors
    /// Returns `Address` for unsafe or malformed addresses.
    pub fn new(address: &str, api_address: Option<&str>) -> Result<Self, KaneoError> {
        let web = normalize(address)?;
        let api = format!("{}/api", normalize(api_address.unwrap_or(&web))?);
        Ok(Self { web, api })
    }
    /// Returns Kaneo's cloud addresses.
    #[must_use]
    pub fn cloud() -> Self {
        Self {
            web: "https://cloud.kaneo.app".into(),
            api: "https://cloud.kaneo.app/api".into(),
        }
    }
    /// Validates a fake server's loopback base address.
    /// # Errors
    /// Returns `Address` for an invalid base.
    pub fn local(base: &str) -> Result<Self, KaneoError> {
        Self::new(base, None)
    }
}
/// Validates an address and removes its trailing API suffix.
/// # Errors
/// Rejects credentials, queries, fragments and insecure remote hosts.
fn normalize(address: &str) -> Result<String, KaneoError> {
    let mut url = url::Url::parse(address).map_err(|_| KaneoError::Address)?;
    let local = url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    });
    if !(url.scheme() == "https" || url.scheme() == "http" && local)
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(KaneoError::Address);
    }
    let path = url
        .path()
        .trim_end_matches('/')
        .trim_end_matches("/api")
        .to_owned();
    url.set_path(&path);
    Ok(url.as_str().trim_end_matches('/').to_owned())
}
/// Bearer credentials; neither variant exposes secrets through Debug.
#[derive(Debug, Clone)]
pub enum Credential {
    ApiKey(Token),
    Session(Token),
}
impl Credential {
    /// Returns the bearer value for HTTP or keyring use only.
    #[must_use]
    pub fn token(&self) -> &Token {
        match self {
            Self::ApiKey(t) | Self::Session(t) => t,
        }
    }
}
/// Safe, typed transport and service failures, without server-supplied secrets.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KaneoError {
    #[error("invalid Kaneo address")]
    Address,
    #[error("Kaneo refused the credential")]
    Unauthorized,
    #[error("Kaneo rate limited the request")]
    RateLimited {
        retry_after: Option<std::time::Duration>,
    },
    #[error("Kaneo resource not found")]
    NotFound,
    #[error("Kaneo requires {floor}; missing {missing:?}")]
    SpecMismatch {
        missing: Vec<String>,
        floor: &'static str,
    },
    #[error("Kaneo transport failed")]
    Transport,
    #[error("Kaneo returned invalid data")]
    Malformed,
    #[error("Kaneo HTTP {status}")]
    Http { status: u16 },
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Verifies address validation and credential redaction.
    #[test]
    fn addresses_and_secrets() {
        for address in [
            "example.com",
            "http://example.com",
            "https://user:pass@host",
        ] {
            assert!(Endpoints::new(address, None).is_err());
        }
        for address in ["http://localhost", "http://127.0.0.1", "http://[::1]"] {
            assert!(Endpoints::new(address, None).is_ok());
        }
        let e = Endpoints::new("https://host/prefix/api/", None).unwrap();
        assert_eq!(e.web, "https://host/prefix");
        assert_eq!(e.api, "https://host/prefix/api");
        assert_eq!(Endpoints::cloud().web, "https://cloud.kaneo.app");
        let named_api = Endpoints::new("https://api", None).unwrap();
        assert_eq!(named_api.web, "https://api");
        assert_eq!(named_api.api, "https://api/api");
        for c in [
            Credential::ApiKey(Token::new("secret-value".into())),
            Credential::Session(Token::new("secret-value".into())),
        ] {
            assert!(!format!("{c:?}").contains("secret-value"));
        }
    }
}
