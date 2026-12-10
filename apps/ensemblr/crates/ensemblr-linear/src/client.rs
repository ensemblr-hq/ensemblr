//! GraphQL over HTTP: `POST /graphql` with the account's bearer token,
//! one blocking call on a thread of its own, 15 s for the whole answer.
//! A failure is read from the status and `errors[0].extensions.code`
//! only; nothing of an error's message reaches a `LinearError`.

use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::http::{self, Body, MAX_JSON};
use crate::queries::{ISSUES_DELTA, Operation};
use crate::{Endpoints, LinearError, Token};

/// Runs `operation` with `variables` as `token`'s account: its `data`.
///
/// # Errors
///
/// `Authentication` (refresh and retry once), `RateLimited`, `Forbidden`,
/// `Invalid`, `NotFound`, `Unreachable`, `Http`, `Malformed`.
pub async fn run<T: DeserializeOwned>(
    endpoints: &Endpoints,
    token: &Token,
    operation: Operation,
    variables: Value,
) -> Result<T, LinearError> {
    let body = json!({
        "query": operation.document,
        "operationName": operation.name,
        "variables": variables,
    });
    let body = serde_json::to_vec(&body).map_err(|_| LinearError::Malformed)?;
    let answer = http::post(
        endpoints.graphql.clone(),
        Some(token.clone()),
        Body::Json(body),
        MAX_JSON,
    )
    .await?;
    let data = data(
        answer.status,
        answer.reset_at_ms,
        &answer.body,
        operation == ISSUES_DELTA,
    )?;
    serde_json::from_value(data).map_err(|error| {
        tracing::debug!(
            operation = operation.name,
            line = error.line(),
            "Linear's answer didn't fit"
        );
        LinearError::Malformed
    })
}

/// Decodes the GraphQL response `body` and maps HTTP `status` and the first
/// error to a typed refusal, attaching `reset_at_ms` for rate limits.
/// When `strict`, rejects partial data accompanied by any GraphQL error. A
/// failed non-strict issue lookup can carry an error with a null issue.
/// A strict response with uncoded errors and partial data is malformed.
fn data(
    status: u16,
    reset_at_ms: Option<i64>,
    body: &[u8],
    strict: bool,
) -> Result<Value, LinearError> {
    let parsed: Option<Value> = serde_json::from_slice(body).ok();
    let code = parsed
        .as_ref()
        .and_then(|answer| answer.pointer("/errors/0/extensions/code"))
        .and_then(Value::as_str)
        .and_then(|code| LinearError::of_graphql_code(code, reset_at_ms));
    match status {
        401 => return Err(LinearError::Authentication),
        429 => return Err(LinearError::RateLimited { reset_at_ms }),
        200..=299 | 400 => {}
        403 => return Err(code.unwrap_or(LinearError::Forbidden)),
        status => return Err(code.unwrap_or(LinearError::Http { status })),
    }
    let parsed = parsed.ok_or(LinearError::Malformed)?;
    let data = parsed.get("data").filter(|data| !data.is_null());
    match (code, data) {
        (Some(LinearError::NotFound | LinearError::Invalid), Some(data))
            if !strict
                && data
                    .as_object()
                    .is_some_and(|fields| fields.values().all(Value::is_null)) =>
        {
            Err(LinearError::NotFound)
        }
        (Some(code), _) => Err(code),
        (None, Some(_))
            if strict
                && parsed.get("errors").is_some_and(|errors| {
                    errors.as_array().is_none_or(|errors| !errors.is_empty())
                }) =>
        {
            Err(LinearError::Malformed)
        }
        (None, Some(data)) => Ok(data.clone()),
        (None, None) if parsed.get("errors").is_some() => Err(LinearError::Invalid),
        (None, None) => Err(LinearError::Malformed),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::data;
    use crate::LinearError;

    fn body(value: &serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(value).unwrap()
    }

    /// Checks that a rate limit exposes only its reset time.
    #[test]
    fn a_rate_limit_carries_its_reset_and_nothing_of_the_message() {
        let answer = body(&json!({
            "errors": [{"message": "slow down lin_api_secret", "extensions": {"code": "RATELIMITED"}}]
        }));
        let error = data(400, Some(1_700_000_000_000), &answer, false).unwrap_err();
        assert_eq!(
            error,
            LinearError::RateLimited {
                reset_at_ms: Some(1_700_000_000_000)
            }
        );
        assert!(!error.to_string().contains("lin_api_secret"));
    }

    /// Checks HTTP and GraphQL error mapping and the data returned on success.
    #[test]
    fn each_status_and_code_maps_to_its_error() {
        let auth = body(&json!({"errors": [{"extensions": {"code": "AUTHENTICATION_ERROR"}}]}));
        assert_eq!(
            data(200, None, &auth, false),
            Err(LinearError::Authentication)
        );
        assert_eq!(
            data(401, None, b"nope", false),
            Err(LinearError::Authentication)
        );
        let forbidden = body(&json!({"errors": [{"extensions": {"code": "FORBIDDEN"}}]}));
        assert_eq!(
            data(200, None, &forbidden, false),
            Err(LinearError::Forbidden)
        );
        let invalid = body(&json!({"errors": [{"extensions": {"code": "INVALID_INPUT"}}]}));
        assert_eq!(data(400, None, &invalid, false), Err(LinearError::Invalid));
        let missing = body(&json!({
            "data": {"issue": null},
            "errors": [{"message": "Entity not found", "extensions": {"code": "INVALID_INPUT"}}]
        }));
        assert_eq!(data(200, None, &missing, false), Err(LinearError::NotFound));
        assert_eq!(
            data(502, None, b"<html>gateway</html>", false),
            Err(LinearError::Http { status: 502 })
        );
        assert_eq!(
            data(200, None, b"not json", false),
            Err(LinearError::Malformed)
        );
        let ok = body(&json!({"data": {"viewer": {"id": "u"}}}));
        assert_eq!(data(200, None, &ok, false).unwrap()["viewer"]["id"], "u");
        for error in [
            LinearError::Authentication,
            LinearError::Http { status: 502 },
            LinearError::Malformed,
        ] {
            assert!(!error.to_string().contains("gateway"));
        }
    }
}
