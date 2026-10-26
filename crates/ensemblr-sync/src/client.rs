//! The daemon's client for its Sync server (ADR 0065, ADR 0070).
//!
//! [`SyncClient`] makes the HTTP requests in [`wire`](crate::wire), each on
//! the blocking pool with [`REQUEST_TIMEOUT`], and opens the
//! [`PushSocket`]. Blobs move as streams between the server and files on
//! disk, with [`BLOB_TIMEOUT`] to do it in (ADR 0074). TLS is rustls over
//! ring with Mozilla's roots, for the requests and the socket alike.

mod address;
mod blobs;
mod error;
mod events;
mod keys;
mod published;
mod push;
mod runs;
mod sharing;
#[cfg(test)]
mod tests;
mod turns;

use std::sync::Once;
use std::time::Duration;

use ensemblr_base::{EmailAddress, MachineId};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub use address::{InvalidServerAddress, ServerAddress};
pub use error::SyncError;
pub use push::PushSocket;

use crate::wire::{
    ACCOUNT_PATH, API_VERSION, AccountState, AppSignIn, CODES_PATH, CodeRequest, CodeSent,
    MachineSignedOut, MachineToken, PUSH_PATH, SERVER_PATH, SIGN_IN_PATH, ServerInfo,
    SignInRequest, SignedIn, machine_path,
};

/// How long one request, or opening the push socket, may take.
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// How long one push or pull of events may take. A batch is megabytes of
/// JSON, so it gets far longer than [`REQUEST_TIMEOUT`].
pub const EVENTS_TIMEOUT: Duration = Duration::from_secs(300);

/// How long moving one blob, up or down, may take. Files are far bigger
/// than any JSON body, so they get far longer than [`REQUEST_TIMEOUT`].
pub const BLOB_TIMEOUT: Duration = Duration::from_secs(600);

/// Why a request that ran out of time failed.
const TIMED_OUT: &str = "it didn't answer within 15 seconds";

/// How long a request may take, and what to say when it takes longer.
#[derive(Debug, Clone, Copy)]
struct Limit {
    after: Duration,
    said: &'static str,
}

/// The limit on an ordinary request.
const REQUEST_LIMIT: Limit = Limit {
    after: REQUEST_TIMEOUT,
    said: TIMED_OUT,
};

/// The limit on pushing or pulling events.
const EVENTS_LIMIT: Limit = Limit {
    after: EVENTS_TIMEOUT,
    said: "it didn't answer within 5 minutes",
};

/// Why a blob transfer that ran out of time failed.
const BLOB_TIMED_OUT: &str = "it didn't finish within 10 minutes";

/// The most bytes of one answer the client reads. A pull holds about 8 MiB
/// of events' JSON, which escaping can make several times as long again.
const MAX_ANSWER: u64 = 256 * 1024 * 1024;

/// A Sync server's HTTP API, at one address. Cheap to clone.
#[derive(Debug, Clone)]
pub struct SyncClient {
    address: ServerAddress,
    agent: ureq::Agent,
}

/// What a request does.
#[derive(Debug, Clone, Copy)]
enum Method {
    Get,
    Post,
    Put,
    Delete,
}

impl SyncClient {
    /// A client of the server at `address`. Nothing is sent until a
    /// request is made.
    #[must_use]
    pub fn new(address: ServerAddress) -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            // Every answer is read, refusals included.
            .http_status_as_error(false)
            // A redirect would take a POST somewhere the user didn't name.
            .max_redirects(0)
            .user_agent(concat!("concierge/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Self { address, agent }
    }

    /// The server's address.
    #[must_use]
    pub const fn address(&self) -> &ServerAddress {
        &self.address
    }

    /// What the server says about itself, once it is clear it is a Sync
    /// server speaking [`API_VERSION`].
    ///
    /// # Errors
    ///
    /// [`SyncError::NotSyncServer`] when something else answers,
    /// [`SyncError::UnsupportedApi`] when it speaks another version, and
    /// the other [`SyncError`]s as for every request.
    pub async fn server_info(&self) -> Result<ServerInfo, SyncError> {
        let info: ServerInfo = self.json(Method::Get, SERVER_PATH, None, None).await?;
        if info.api == API_VERSION {
            Ok(info)
        } else {
            Err(SyncError::UnsupportedApi { api: info.api })
        }
    }

    /// Has the server mail a code to `email`.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; a refusal says why, such as an address outside the
    /// allowed domains or too many codes.
    pub async fn request_code(&self, email: &EmailAddress) -> Result<CodeSent, SyncError> {
        let body = encode(&CodeRequest {
            email: email.clone(),
        });
        self.json(Method::Post, CODES_PATH, None, Some(body)).await
    }

    /// Trades the code in `request` for the Machine's token.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; a refusal says why, such as a wrong or expired code.
    pub async fn sign_in(&self, request: &SignInRequest) -> Result<SignedIn, SyncError> {
        self.json(Method::Post, SIGN_IN_PATH, None, Some(encode(request)))
            .await
    }

    /// Trades the code in `request` for the token of a Machine that runs
    /// `request.app`.
    ///
    /// # Errors
    ///
    /// As [`sign_in`](Self::sign_in).
    pub async fn sign_in_as(&self, request: &AppSignIn) -> Result<SignedIn, SyncError> {
        self.json(Method::Post, SIGN_IN_PATH, None, Some(encode(request)))
            .await
    }

    /// The Account `token` belongs to and its Machines.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`SyncError::is_signed_out`] when the token no
    /// longer works.
    pub async fn account(&self, token: &MachineToken) -> Result<AccountState, SyncError> {
        self.json(Method::Get, ACCOUNT_PATH, Some(token), None)
            .await
    }

    /// Signs `machine` out of the Account `token` belongs to; the token's
    /// own Machine signs itself out this way. Says whether that was the
    /// Account's last Machine, so the server deleted the Account.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; a refusal says why, such as a Machine not signed in
    /// to the Account.
    pub async fn sign_out_machine(
        &self,
        token: &MachineToken,
        machine: MachineId,
    ) -> Result<bool, SyncError> {
        let signed_out: MachineSignedOut = self
            .json(Method::Delete, &machine_path(machine), Some(token), None)
            .await?;
        Ok(signed_out.account_deleted)
    }

    /// Opens the Machine's push socket with `token`.
    ///
    /// # Errors
    ///
    /// A [`SyncError`]; [`SyncError::is_signed_out`] when the server
    /// refuses the token. A handshake refused with a `401` that says
    /// nothing more is checked with a plain request for the Account, so a
    /// gateway in front of the server never signs the Machine out.
    pub async fn connect_push(&self, token: &MachineToken) -> Result<PushSocket, SyncError> {
        match PushSocket::connect(self.address.socket_url(PUSH_PATH), token.as_str()).await {
            Ok(socket) => Ok(socket),
            Err(push::Opened::Failed(error)) => Err(error),
            Err(push::Opened::Unauthorized) => match self.account(token).await {
                Err(error) if error.is_signed_out() => Err(error),
                // The token still works, or the answer says nothing either
                // way: the socket is worth another try later.
                _ => Err(SyncError::Unreachable {
                    reason: "the push socket was refused with HTTP 401".to_owned(),
                }),
            },
        }
    }

    /// Sends a request and reads its answer as `T`.
    async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        token: Option<&MachineToken>,
        body: Option<Vec<u8>>,
    ) -> Result<T, SyncError> {
        self.json_within(REQUEST_LIMIT, method, path, token, body)
            .await
    }

    /// As [`json`](Self::json), with `limit` to answer in.
    async fn json_within<T: DeserializeOwned>(
        &self,
        limit: Limit,
        method: Method,
        path: &str,
        token: Option<&MachineToken>,
        body: Option<Vec<u8>>,
    ) -> Result<T, SyncError> {
        let answer = self
            .send_within(limit, method, path.to_owned(), token, body)
            .await?;
        serde_json::from_slice(&answer.body)
            .map_err(|_| SyncError::not_sync_server(answer.status, answer.server.as_deref()))
    }

    /// Sends a request on the blocking pool and returns a successful
    /// answer.
    async fn send(
        &self,
        method: Method,
        path: String,
        token: Option<&MachineToken>,
        body: Option<Vec<u8>>,
    ) -> Result<Answer, SyncError> {
        self.send_within(REQUEST_LIMIT, method, path, token, body)
            .await
    }

    /// As [`send`](Self::send), with `limit` to answer in.
    async fn send_within(
        &self,
        limit: Limit,
        method: Method,
        path: String,
        token: Option<&MachineToken>,
        body: Option<Vec<u8>>,
    ) -> Result<Answer, SyncError> {
        let agent = self.agent.clone();
        let url = self.address.url(&path);
        let authorization = token.map(|token| bearer(token.as_str()));
        let answer = tokio::task::spawn_blocking(move || {
            call(&agent, method, &url, authorization.as_deref(), body, limit)
        })
        .await
        .map_err(|_| SyncError::Unreachable {
            reason: "the request stopped".to_owned(),
        })?;
        let answer = answer.map_err(|error| unreachable_in(&error, limit.said))?;
        succeeded(answer)
    }
}

/// `answer` if it succeeded, the error it stands for otherwise.
fn succeeded(answer: Answer) -> Result<Answer, SyncError> {
    if (200..300).contains(&answer.status) {
        Ok(answer)
    } else {
        Err(SyncError::from_answer(
            answer.status,
            answer.server.as_deref(),
            &answer.body,
        ))
    }
}

/// A whole answer: its status, its `Server` header when it sent one, and
/// its body.
struct Answer {
    status: u16,
    server: Option<String>,
    body: Vec<u8>,
}

/// Makes one request, to answer within `limit`, and reads the whole
/// answer.
fn call(
    agent: &ureq::Agent,
    method: Method,
    url: &str,
    authorization: Option<&str>,
    body: Option<Vec<u8>>,
    limit: Limit,
) -> Result<Answer, ureq::Error> {
    let mut answer = match method {
        Method::Get | Method::Delete => {
            let request = if matches!(method, Method::Get) {
                agent.get(url)
            } else {
                agent.delete(url)
            };
            let mut request = request
                .config()
                .timeout_global(Some(limit.after))
                .build()
                .header("Accept", "application/json");
            if let Some(authorization) = authorization {
                request = request.header("Authorization", authorization);
            }
            request.call()?
        }
        Method::Post | Method::Put => {
            let request = if matches!(method, Method::Post) {
                agent.post(url)
            } else {
                agent.put(url)
            };
            let mut request = request
                .config()
                .timeout_global(Some(limit.after))
                .build()
                .header("Accept", "application/json")
                .header("Content-Type", "application/json");
            if let Some(authorization) = authorization {
                request = request.header("Authorization", authorization);
            }
            request.send(body.unwrap_or_default())?
        }
    };
    read_answer(&mut answer)
}

/// The status, `Server` header and whole body of an answer.
fn read_answer(answer: &mut ureq::http::Response<ureq::Body>) -> Result<Answer, ureq::Error> {
    let status = answer.status().as_u16();
    let server = answer
        .headers()
        .get("Server")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = answer
        .body_mut()
        .with_config()
        .limit(MAX_ANSWER)
        .read_to_vec()?;
    Ok(Answer {
        status,
        server,
        body,
    })
}

/// A request body as JSON. Every body in [`wire`](crate::wire) is plain
/// data that always serializes.
fn encode(body: &impl Serialize) -> Vec<u8> {
    serde_json::to_vec(body).unwrap_or_default()
}

/// The `Authorization` header's value for `token`.
fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

/// The reason a request couldn't reach the server, in words a person can
/// read after "Couldn't reach the server: ", saying `timed_out` when the
/// request ran out of time.
fn unreachable_in(error: &ureq::Error, timed_out: &str) -> SyncError {
    let reason = match error {
        ureq::Error::Timeout(_) => timed_out.to_owned(),
        ureq::Error::HostNotFound => "no host has that name".to_owned(),
        ureq::Error::ConnectionFailed => "the connection failed".to_owned(),
        ureq::Error::Io(error) => error.to_string(),
        other => other.to_string(),
    };
    SyncError::Unreachable { reason }
}

/// Makes ring the process's TLS provider, once, before the push socket
/// builds its rustls config: with more than one provider compiled in,
/// rustls would refuse to pick, and aws-lc-rs must never be the one.
fn install_crypto() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        // Another provider already installed is the one used; ring is the
        // only one built in.
        let _installed = rustls::crypto::ring::default_provider().install_default();
    });
}
