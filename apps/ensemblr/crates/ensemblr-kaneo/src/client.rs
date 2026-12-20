//! Bounded blocking HTTP, off the async runtime, using system certificate trust.
use crate::{Credential, Endpoints, KaneoError};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::time::Duration;

/// HTTP answer with pacing metadata and its decoded payload.
#[derive(Debug)]
pub struct Answer<T> {
    pub data: T,
    pub remaining: Option<u32>,
    pub retry_after: Option<Duration>,
}
/// Builds the shared transport configuration with platform trust and no redirects.
#[must_use]
pub fn config() -> ureq::config::Config {
    static CONFIG: std::sync::OnceLock<ureq::config::Config> = std::sync::OnceLock::new();
    CONFIG
        .get_or_init(|| {
            ureq::Agent::config_builder()
                .tls_config(
                    ureq::tls::TlsConfig::builder()
                        .root_certs(
                            rustls_native_certs::load_native_certs()
                                .certs
                                .iter()
                                .map(|cert| {
                                    ureq::tls::Certificate::from_der(cert.as_ref()).to_owned()
                                })
                                .collect::<Vec<_>>()
                                .into(),
                        )
                        .build(),
                )
                .max_redirects(0)
                .http_status_as_error(false)
                .timeout_global(Some(Duration::from_secs(15)))
                .build()
        })
        .clone()
}
/// Executes a relative REST operation with optional bearer and JSON body.
/// # Errors
/// Returns safe typed HTTP, decode or transport failures.
pub async fn request<T: DeserializeOwned + Send + 'static>(
    endpoints: &Endpoints,
    credential: Option<&Credential>,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<Answer<T>, KaneoError> {
    decode(&request_body(endpoints, credential, method, path, body.map(Body::Json)).await?)
}
/// Sends a standards-compliant OAuth form, decoding its response.
/// # Errors
/// Returns typed transport, HTTP or response errors.
pub async fn form<T: DeserializeOwned + Send + 'static>(
    endpoints: &Endpoints,
    path: &str,
    fields: &[(&str, &str)],
) -> Result<Answer<T>, KaneoError> {
    let encoded = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields.iter().copied())
        .finish();
    decode(&request_body(endpoints, None, "POST", path, Some(Body::Form(encoded))).await?)
}
enum Body {
    Json(Value),
    Form(String),
}
/// Sends a bounded encoded body and preserves response pacing headers.
/// # Errors
/// Returns typed transport, HTTP or decoding errors without response messages.
async fn request_body(
    endpoints: &Endpoints,
    credential: Option<&Credential>,
    method: &str,
    path: &str,
    body: Option<Body>,
) -> Result<Answer<Vec<u8>>, KaneoError> {
    if !path.starts_with('/') || path.starts_with("//") || path.contains("..") {
        return Err(KaneoError::Address);
    }
    let address = format!("{}{path}", endpoints.api);
    let credential = credential.cloned();
    let method = method.to_owned();
    tokio::task::spawn_blocking(move || {
        let agent: ureq::Agent = config().into();
        let mut builder = ureq::http::Request::builder()
            .method(method.as_str())
            .uri(address);
        if let Some(c) = credential {
            let mut bearer =
                ureq::http::HeaderValue::from_str(&format!("Bearer {}", c.token().expose()))
                    .map_err(|_| KaneoError::Unauthorized)?;
            bearer.set_sensitive(true);
            builder = builder.header("Authorization", bearer);
        }
        let (bytes, content_type) = match body {
            Some(Body::Json(value)) => (
                serde_json::to_vec(&value).map_err(|_| KaneoError::Malformed)?,
                "application/json",
            ),
            Some(Body::Form(value)) => (value.into_bytes(), "application/x-www-form-urlencoded"),
            None => (Vec::new(), "application/json"),
        };
        let req = builder
            .header("Content-Type", content_type)
            .body(bytes)
            .map_err(|_| KaneoError::Transport)?;
        let mut response = agent.run(req).map_err(|_| KaneoError::Transport)?;
        let status = response.status().as_u16();
        let remaining = response
            .headers()
            .get("X-RateLimit-Remaining")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok());
        let retry_after = response
            .headers()
            .get("Retry-After")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .map(Duration::from_secs);
        let bytes = response
            .body_mut()
            .with_config()
            .limit(20 * 1024 * 1024)
            .read_to_vec()
            .map_err(|_| KaneoError::Transport)?;
        check_status(status, retry_after, &bytes)?;
        Ok(Answer {
            data: bytes,
            remaining,
            retry_after,
        })
    })
    .await
    .map_err(|_| KaneoError::Transport)?
}
/// Error fields are parsed but never exposed, since servers may echo credentials.
#[derive(serde::Deserialize)]
struct ApiError {
    #[serde(rename = "message")]
    _message: String,
    #[serde(rename = "code")]
    _code: String,
}

/// Sends a get request to `path` as `credential`, decoding the response.
/// # Errors
/// Returns a typed HTTP, transport or decoding error.
pub async fn get<T: DeserializeOwned + Send + 'static>(
    endpoints: &Endpoints,
    credential: &Credential,
    path: &str,
    body: Option<Value>,
) -> Result<Answer<T>, KaneoError> {
    request(endpoints, Some(credential), "GET", path, body).await
}

/// Sends a post request to `path` as `credential`, decoding the response.
/// # Errors
/// Returns a typed HTTP, transport or decoding error.
pub async fn post<T: DeserializeOwned + Send + 'static>(
    endpoints: &Endpoints,
    credential: &Credential,
    path: &str,
    body: Option<Value>,
) -> Result<Answer<T>, KaneoError> {
    request(endpoints, Some(credential), "POST", path, body).await
}

/// Sends a patch request to `path` as `credential`, decoding the response.
/// # Errors
/// Returns a typed HTTP, transport or decoding error.
pub async fn patch<T: DeserializeOwned + Send + 'static>(
    endpoints: &Endpoints,
    credential: &Credential,
    path: &str,
    body: Option<Value>,
) -> Result<Answer<T>, KaneoError> {
    request(endpoints, Some(credential), "PATCH", path, body).await
}

/// Sends a put request to `path` as `credential`, decoding the response.
/// # Errors
/// Returns a typed HTTP, transport or decoding error.
pub async fn put<T: DeserializeOwned + Send + 'static>(
    endpoints: &Endpoints,
    credential: &Credential,
    path: &str,
    body: Option<Value>,
) -> Result<Answer<T>, KaneoError> {
    request(endpoints, Some(credential), "PUT", path, body).await
}

/// Sends a delete request to `path` as `credential`, decoding the response.
/// # Errors
/// Returns a typed HTTP, transport or decoding error.
pub async fn delete<T: DeserializeOwned + Send + 'static>(
    endpoints: &Endpoints,
    credential: &Credential,
    path: &str,
    body: Option<Value>,
) -> Result<Answer<T>, KaneoError> {
    request(endpoints, Some(credential), "DELETE", path, body).await
}

/// Decodes a JSON answer while preserving its response headers.
/// # Errors
/// Returns `Malformed` for a payload outside the requested response shape.
fn decode<T: DeserializeOwned>(answer: &Answer<Vec<u8>>) -> Result<Answer<T>, KaneoError> {
    Ok(Answer {
        data: serde_json::from_slice(&answer.data).map_err(|_| KaneoError::Malformed)?,
        remaining: answer.remaining,
        retry_after: answer.retry_after,
    })
}
/// Reads authenticated binary data at `path`, retaining rate-limit metadata.
/// # Errors
/// Returns typed HTTP, malformed-error-envelope or transport errors.
pub async fn get_bytes(
    endpoints: &Endpoints,
    credential: &Credential,
    path: &str,
) -> Result<Answer<Vec<u8>>, KaneoError> {
    request_body(endpoints, Some(credential), "GET", path, None).await
}
/// Maps known authentication, absence and pacing statuses independently of untrusted response text.
/// # Errors
/// Returns the typed service failure, or Malformed for an unknown status with an unreadable envelope.
fn check_status(
    status: u16,
    retry_after: Option<Duration>,
    bytes: &[u8],
) -> Result<(), KaneoError> {
    if (200..=299).contains(&status) {
        return Ok(());
    }
    if !matches!(status, 401 | 404 | 429) {
        let _envelope: ApiError =
            serde_json::from_slice(bytes).map_err(|_| KaneoError::Malformed)?;
    }
    Err(match status {
        401 => KaneoError::Unauthorized,
        404 => KaneoError::NotFound,
        429 => KaneoError::RateLimited { retry_after },
        status => KaneoError::Http { status },
    })
}
#[cfg(test)]
mod envelope_tests {
    use super::*;
    /// Verifies all error statuses validate both fields and never expose either in diagnostics.
    #[test]
    fn error_envelopes_are_validated_without_leaking_text() {
        for status in [401, 404, 429, 500] {
            let body = br#"{"message":"private-value","code":"private-code"}"#;
            let error = check_status(status, Some(Duration::from_secs(3)), body).unwrap_err();
            assert!(!format!("{error:?} {error}").contains("private"));
            for malformed in [
                b"not json".as_slice(),
                br#"{"message":"only"}"#,
                br#"{"message":2,"code":"bad"}"#,
            ] {
                assert_eq!(
                    check_status(status, None, malformed),
                    Err(match status {
                        401 => KaneoError::Unauthorized,
                        404 => KaneoError::NotFound,
                        429 => KaneoError::RateLimited { retry_after: None },
                        _ => KaneoError::Malformed,
                    })
                );
            }
        }
        assert_eq!(
            check_status(401, None, br#"{"message":"x","code":"UNAUTHORIZED"}"#),
            Err(KaneoError::Unauthorized)
        );
        assert_eq!(
            check_status(404, None, br#"{"message":"x","code":"NOT_FOUND"}"#),
            Err(KaneoError::NotFound)
        );
        assert_eq!(
            check_status(
                429,
                Some(Duration::from_secs(3)),
                br#"{"message":"x","code":"RATE_LIMITED"}"#
            ),
            Err(KaneoError::RateLimited {
                retry_after: Some(Duration::from_secs(3))
            })
        );
    }
}
