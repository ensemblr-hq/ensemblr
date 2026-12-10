//! The one HTTP agent every call to Linear goes through: `ureq` on a
//! blocking thread, every answer read (refusals included), no redirect
//! followed, and a deadline that covers the body too, so a stalled answer
//! can't hold a call past it.

use std::sync::OnceLock;
use std::time::Duration;

use crate::{LinearError, Token};

/// How long one call may take, answer included.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(15);

/// The most a JSON answer may hold.
pub(crate) const MAX_JSON: u64 = 8 * 1024 * 1024;

/// What Linear answered.
pub(crate) struct Answer {
    /// The status.
    pub(crate) status: u16,
    /// `X-RateLimit-Requests-Reset`, ms since the epoch.
    pub(crate) reset_at_ms: Option<i64>,
    /// The whole body.
    pub(crate) body: Vec<u8>,
}

/// A request's body.
pub(crate) enum Body {
    /// `application/x-www-form-urlencoded`.
    Form(String),
    /// `application/json`.
    Json(Vec<u8>),
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .max_redirects(0)
            .user_agent(concat!("ensemblr/", env!("CARGO_PKG_VERSION")))
            .build()
            .into()
    })
}

/// POSTs `body` to `url`, with `token` as the bearer if one.
pub(crate) async fn post(
    url: String,
    token: Option<Token>,
    body: Body,
    limit: u64,
) -> Result<Answer, LinearError> {
    blocking(move || {
        let mut request = agent().post(&url).header("Accept", "application/json");
        if let Some(token) = &token {
            request = request.header("Authorization", &format!("Bearer {}", token.expose()));
        }
        let answer = match body {
            Body::Form(form) => request
                .header("Content-Type", "application/x-www-form-urlencoded")
                .send(form),
            Body::Json(json) => request
                .header("Content-Type", "application/json")
                .send(json),
        };
        read(answer, limit)
    })
    .await
}

/// GETs `url` with `token` as the bearer.
pub(crate) async fn get(url: String, token: Token, limit: u64) -> Result<Answer, LinearError> {
    blocking(move || {
        let answer = agent()
            .get(&url)
            .header("Authorization", &format!("Bearer {}", token.expose()))
            .call();
        read(answer, limit)
    })
    .await
}

async fn blocking(
    call: impl FnOnce() -> Result<Answer, LinearError> + Send + 'static,
) -> Result<Answer, LinearError> {
    tokio::task::spawn_blocking(call)
        .await
        .unwrap_or(Err(LinearError::Unreachable))
}

/// Reads an HTTP response up to `limit` bytes, including its rate limit reset.
fn read(
    answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    limit: u64,
) -> Result<Answer, LinearError> {
    let mut answer = answer.map_err(|error| {
        tracing::debug!(kind = %error_kind(&error), "a call to Linear failed");
        LinearError::Unreachable
    })?;
    let status = answer.status().as_u16();
    let reset_at_ms = reset_at(answer.headers());
    let body = answer
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|error| match error {
            ureq::Error::BodyExceedsLimit(_) => LinearError::Malformed,
            _ => LinearError::Unreachable,
        })?;
    Ok(Answer {
        status,
        reset_at_ms,
        body,
    })
}

/// Returns the latest reset in `headers` for exhausted rate-limit buckets.
/// When neither bucket reports zero remaining, considers both resets.
fn reset_at(headers: &ureq::http::HeaderMap) -> Option<i64> {
    let buckets = [
        (
            "X-RateLimit-Requests-Remaining",
            "X-RateLimit-Requests-Reset",
        ),
        (
            "X-RateLimit-Complexity-Remaining",
            "X-RateLimit-Complexity-Reset",
        ),
    ];
    let exhausted = |name| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.trim() == "0")
    };
    let known = buckets.iter().any(|(remaining, _)| exhausted(*remaining));
    buckets
        .into_iter()
        .filter(|(remaining, _)| !known || exhausted(*remaining))
        .filter_map(|(_, reset)| headers.get(reset)?.to_str().ok()?.trim().parse().ok())
        .max()
}

/// What kind of failure `error` was, for a debug line: never its text,
/// which may name the address.
const fn error_kind(error: &ureq::Error) -> &'static str {
    match error {
        ureq::Error::Timeout(_) => "timeout",
        ureq::Error::Io(_) => "io",
        ureq::Error::HostNotFound => "host not found",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    /// The complexity limit can last longer than the request limit.
    #[test]
    fn uses_the_later_rate_limit_reset() {
        let mut headers = ureq::http::HeaderMap::new();
        headers.insert("x-ratelimit-requests-reset", "100".parse().unwrap());
        headers.insert("x-ratelimit-complexity-reset", "200".parse().unwrap());

        assert_eq!(super::reset_at(&headers), Some(200));
    }
}
