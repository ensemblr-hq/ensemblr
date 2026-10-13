//! Why a request to the Sync server didn't succeed.

use std::fmt;

use crate::wire::{API_VERSION, ErrorBody, ErrorKind};

/// Why a request to the Sync server didn't succeed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SyncError {
    /// The server answered and refused, saying why.
    #[error("the Sync server refused: {}", .0.message)]
    Refused(ErrorBody),
    /// The server couldn't be reached, didn't answer in time, or a proxy in
    /// front of it said it was down.
    #[error("couldn't reach the Sync server: {reason}")]
    Unreachable {
        /// What went wrong, as the network or the proxy said it.
        reason: String,
    },
    /// A file on this computer couldn't be read or written. Nothing is wrong
    /// with the connection, and the server isn't to blame for a full disk.
    #[error("couldn't use a file on this computer: {reason}")]
    Local {
        /// What went wrong, with the file's path when there is one.
        reason: String,
    },
    /// Something answered that isn't a Concierge Sync server: a failure
    /// without an [`ErrorBody`], or a success that isn't the JSON the
    /// server sends.
    #[error("{}", NotSyncServerAnswer(*status, server.as_deref()))]
    NotSyncServer {
        /// The HTTP status it answered with.
        status: u16,
        /// Its `Server` header, when it sent one: a proxy or tunnel in front
        /// of the Sync server names itself there.
        server: Option<String>,
    },
    /// The server is a Sync server speaking another version of the API.
    #[error("{}", Unsupported(*api))]
    UnsupportedApi {
        /// The version the server speaks.
        api: u32,
    },
}

impl SyncError {
    /// The kind of refusal, when the server refused.
    #[must_use]
    pub const fn kind(&self) -> Option<ErrorKind> {
        match self {
            Self::Refused(body) => Some(body.kind),
            _ => None,
        }
    }

    /// Whether the server said the Machine isn't signed in: its token is
    /// unknown or was signed out.
    #[must_use]
    pub fn is_signed_out(&self) -> bool {
        self.kind() == Some(ErrorKind::SignedOut)
    }

    /// The error for an answer with `status` that wasn't a success, from
    /// its `body`: the server's [`ErrorBody`] when it sent one. A proxy
    /// saying the server is down counts as unreachable, and so does a bare
    /// `401`: a gateway in front of the server that wants a sign-in of its
    /// own says that, and the Machine is still signed in behind it. Only an
    /// [`ErrorBody`] of [`ErrorKind::SignedOut`] signs it out. Anything
    /// else that isn't an [`ErrorBody`] isn't from a Sync server, and keeps
    /// the `status` and the `Server` header, `server`, for the message.
    #[must_use]
    pub fn from_answer(status: u16, server: Option<&str>, body: &[u8]) -> Self {
        if let Ok(body) = serde_json::from_slice::<ErrorBody>(body) {
            return Self::Refused(body);
        }
        match status {
            401 => Self::Unreachable {
                reason: "something in front of it answered HTTP 401, asking for a sign-in of \
                         its own"
                    .to_owned(),
            },
            502..=504 => Self::Unreachable {
                reason: format!("it answered HTTP {status}"),
            },
            _ => Self::not_sync_server(status, server),
        }
    }

    /// The error for an answer with `status` that isn't from a Sync server,
    /// from its `Server` header, `server`, when it sent a readable one. The
    /// header is the answerer's to write, so only its first
    /// [`MAX_SERVER_HEADER`] characters are kept.
    #[must_use]
    pub fn not_sync_server(status: u16, server: Option<&str>) -> Self {
        Self::NotSyncServer {
            status,
            server: server
                .map(str::trim)
                .filter(|server| !server.is_empty())
                .map(shortened),
        }
    }
}

/// How many characters of a `Server` header an error keeps.
const MAX_SERVER_HEADER: usize = 100;

/// `header`, cut after [`MAX_SERVER_HEADER`] characters, with `…` where it
/// was cut.
fn shortened(header: &str) -> String {
    let mut kept: String = header.chars().take(MAX_SERVER_HEADER).collect();
    if header.chars().nth(MAX_SERVER_HEADER).is_some() {
        kept.push('…');
    }
    kept
}

/// What a [`SyncError::NotSyncServer`] says about the answer.
struct NotSyncServerAnswer<'a>(u16, Option<&'a str>);

impl fmt::Display for NotSyncServerAnswer<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "it answered HTTP {}", self.0)?;
        if let Some(server) = self.1 {
            write!(f, " (server: {server})")?;
        }
        write!(f, ", which isn't an answer from a Concierge Sync server")
    }
}

/// What to update when the server speaks another API.
struct Unsupported(u32);

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let api = self.0;
        if api > API_VERSION {
            write!(
                f,
                "the Sync server speaks API v{api} and this Concierge speaks v{API_VERSION}: \
                 update Concierge"
            )
        } else {
            write!(
                f,
                "the Sync server speaks API v{api} and this Concierge speaks v{API_VERSION}: \
                 update the Sync server"
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SyncError;
    use crate::wire::ErrorKind;

    #[test]
    fn a_refusal_carries_the_servers_body() {
        let error = SyncError::from_answer(
            429,
            None,
            br#"{"kind":"rate_limited","message":"Too many codes.","retry_after_seconds":120}"#,
        );
        let SyncError::Refused(body) = &error else {
            panic!("{error:?}");
        };
        assert_eq!(body.kind, ErrorKind::RateLimited);
        assert_eq!(body.retry_after_seconds, Some(120));
        assert_eq!(
            error.to_string(),
            "the Sync server refused: Too many codes."
        );
    }

    #[test]
    fn a_proxy_saying_the_server_is_down_is_unreachable() {
        let error = SyncError::from_answer(502, None, b"<html>Bad Gateway</html>");
        assert_eq!(
            error,
            SyncError::Unreachable {
                reason: "it answered HTTP 502".to_owned()
            }
        );
    }

    #[test]
    fn an_answer_that_isnt_from_a_sync_server_says_so() {
        assert_eq!(
            SyncError::from_answer(404, None, b"<html>Not Found</html>"),
            SyncError::NotSyncServer {
                status: 404,
                server: None
            }
        );
    }

    #[test]
    fn a_404_keeps_its_status_and_the_server_header() {
        let error = SyncError::from_answer(404, Some("cloudflare"), b"");
        assert_eq!(
            error,
            SyncError::NotSyncServer {
                status: 404,
                server: Some("cloudflare".to_owned())
            }
        );
        assert_eq!(
            error.to_string(),
            "it answered HTTP 404 (server: cloudflare), which isn't an answer from a \
             Concierge Sync server"
        );
    }

    #[test]
    fn a_404_without_a_server_header_names_only_the_status() {
        let error = SyncError::from_answer(404, None, b"");
        assert_eq!(
            error.to_string(),
            "it answered HTTP 404, which isn't an answer from a Concierge Sync server"
        );
    }

    #[test]
    fn a_blank_server_header_counts_as_none() {
        assert_eq!(
            SyncError::from_answer(404, Some("  "), b""),
            SyncError::NotSyncServer {
                status: 404,
                server: None
            }
        );
    }

    #[test]
    fn a_long_server_header_is_cut_on_a_character_boundary() {
        let header = "é".repeat(150);

        let error = SyncError::from_answer(404, Some(&header), b"");

        assert_eq!(
            error,
            SyncError::NotSyncServer {
                status: 404,
                server: Some(format!("{}…", "é".repeat(100))),
            }
        );
        let exact = "a".repeat(100);
        assert_eq!(
            SyncError::not_sync_server(404, Some(&exact)),
            SyncError::NotSyncServer {
                status: 404,
                server: Some(exact),
            }
        );
    }

    #[test]
    fn only_the_servers_own_401_means_signed_out() {
        let bare = SyncError::from_answer(401, None, b"<html>Sign in</html>");
        assert!(!bare.is_signed_out());
        assert!(matches!(bare, SyncError::Unreachable { .. }), "{bare:?}");
        let signed_out = SyncError::from_answer(
            401,
            None,
            br#"{"kind":"signed_out","message":"Signed out."}"#,
        );
        assert!(signed_out.is_signed_out());
        assert!(!SyncError::from_answer(403, None, b"").is_signed_out());
    }

    #[test]
    fn another_api_says_which_side_to_update() {
        assert!(
            SyncError::UnsupportedApi { api: 2 }
                .to_string()
                .ends_with("update Concierge")
        );
        assert!(
            SyncError::UnsupportedApi { api: 0 }
                .to_string()
                .ends_with("update the Sync server")
        );
    }
}
