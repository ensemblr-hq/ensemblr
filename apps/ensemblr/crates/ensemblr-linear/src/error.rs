//! Why a call to Linear failed, as a code: no variant holds a token, a
//! message or any text of Linear's answer. Only the OAuth `error` field and
//! GraphQL's `errors[0].extensions.code` are read, each matched against a
//! closed list.

/// Why a call to Linear failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinearError {
    /// Linear limits the requests until `reset_at_ms` (ms since the epoch),
    /// if it said.
    #[error("Linear is limiting requests")]
    RateLimited {
        /// When the limit resets.
        reset_at_ms: Option<i64>,
    },
    /// The access token was refused: refresh it.
    #[error("Linear refused the access token")]
    Authentication,
    /// Linear refused the account the request.
    #[error("Linear refused the request")]
    Forbidden,
    /// Linear refused a value of the request.
    #[error("Linear refused a value of the request")]
    Invalid,
    /// Linear has nothing with that id.
    #[error("Linear has nothing with that id")]
    NotFound,
    /// The refresh token, or the code, was refused: connect again.
    #[error("Linear refused the grant")]
    InvalidGrant,
    /// Linear, or the user, refused the sign-in.
    #[error("Linear refused the sign-in")]
    Denied,
    /// Linear couldn't be reached, or didn't answer in time.
    #[error("Linear couldn't be reached")]
    Unreachable,
    /// Linear answered with an HTTP status nothing else explains.
    #[error("Linear answered with HTTP status {status}")]
    Http {
        /// The status.
        status: u16,
    },
    /// Linear's answer wasn't what its API says.
    #[error("Linear's answer couldn't be read")]
    Malformed,
}

impl LinearError {
    /// The code a GraphQL error's `extensions.code` names; `None` for one
    /// this client doesn't know.
    #[must_use]
    pub fn of_graphql_code(code: &str, reset_at_ms: Option<i64>) -> Option<Self> {
        Some(match code {
            "RATELIMITED" => Self::RateLimited { reset_at_ms },
            "AUTHENTICATION_ERROR" => Self::Authentication,
            "FORBIDDEN" => Self::Forbidden,
            "INVALID_INPUT" | "BAD_USER_INPUT" => Self::Invalid,
            "ENTITY_NOT_FOUND" | "NOT_FOUND" => Self::NotFound,
            _ => return None,
        })
    }

    /// The code an OAuth answer's `error` field names.
    #[must_use]
    pub fn of_oauth_error(error: &str) -> Self {
        match error {
            "invalid_grant" => Self::InvalidGrant,
            "access_denied"
            | "invalid_client"
            | "unauthorized_client"
            | "invalid_scope"
            | "unsupported_grant_type"
            | "invalid_request" => Self::Denied,
            _ => Self::Malformed,
        }
    }
}
