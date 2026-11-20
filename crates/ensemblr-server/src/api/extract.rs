//! What handlers read from a request: its JSON body, the client's IP and
//! the Machine its token belongs to.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{ConnectInfo, FromRequest, FromRequestParts, Request};
use axum::http::request::Parts;
use axum::http::{HeaderMap, StatusCode};
use ensemblr_base::AccountId;
use ensemblr_sync::wire::ErrorKind;
use futures_util::StreamExt as _;
use serde::de::DeserializeOwned;
use tokio::sync::{OwnedSemaphorePermit, SemaphorePermit};
use tokio::time::{Instant, timeout_at};

use super::{ApiError, AppState};
use crate::config::Config;
use crate::secret::{Hash, token_hash};
use crate::store::TokenOwner;
use crate::uploads::BODY_DEADLINE;

/// Bodies announcing at most this many bytes skip the server-wide limit on
/// large bodies: an ordinary push never waits behind a slow large one.
const SMALL_BODY: u64 = 1024 * 1024;

/// What a body must bring in each stall window, unless it ends first.
const MIN_BODY_PROGRESS: usize = 64 * 1024;

/// What a handler holds while it reads and stores a large JSON body: the
/// Account's batch place and, for a body that isn't small, one of the
/// server's.
#[derive(Debug)]
pub(crate) struct BodyPermits<'a> {
    _batch: OwnedSemaphorePermit,
    _body: Option<SemaphorePermit<'a>>,
}

/// Waits for room among `account`'s batches and, unless the body announces
/// at most [`SMALL_BODY`] bytes, among the server's large bodies; then reads
/// the JSON body within [`BODY_DEADLINE`], and refuses it when each
/// `upload_stall` window brings under [`MIN_BODY_PROGRESS`] bytes. The
/// permits come back with the value, to be held through the store call.
pub(crate) async fn read_json_body<T: DeserializeOwned>(
    state: &AppState,
    account: AccountId,
    request: Request,
) -> Result<(T, BodyPermits<'_>), ApiError> {
    let batch = state
        .0
        .batches
        .start(account)
        .await
        .map_err(|error| ApiError::internal(&error))?;
    let small = request
        .headers()
        .get(axum::http::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .is_some_and(|size| size <= SMALL_BODY);
    let permit = if small {
        None
    } else {
        Some(
            state
                .0
                .bodies
                .acquire()
                .await
                .map_err(|error| ApiError::internal(&error))?,
        )
    };
    let (parts, body) = request.into_parts();
    let body = with_progress_floor(body, state.0.config.upload_stall);
    let request = Request::from_parts(parts, body);
    let value = json_within(request, BODY_DEADLINE).await?;
    Ok((
        value,
        BodyPermits {
            _batch: batch,
            _body: permit,
        },
    ))
}

/// `body`, ending in an error when a `window` brings fewer than
/// [`MIN_BODY_PROGRESS`] bytes and the body hasn't ended.
fn with_progress_floor(body: Body, window: Duration) -> Body {
    struct Floor {
        stream: axum::body::BodyDataStream,
        deadline: Instant,
        seen: usize,
    }
    let floor = Floor {
        stream: body.into_data_stream(),
        deadline: Instant::now() + window,
        seen: 0,
    };
    Body::from_stream(futures_util::stream::unfold(
        Some(floor),
        move |floor| async move {
            let mut floor = floor?;
            match timeout_at(floor.deadline, floor.stream.next()).await {
                Err(_) => {
                    let message = format!(
                        "the body stalled: fewer than {} KiB arrived in {} seconds",
                        MIN_BODY_PROGRESS / 1024,
                        window.as_secs().max(1)
                    );
                    Some((
                        Err(std::io::Error::new(std::io::ErrorKind::TimedOut, message)),
                        None,
                    ))
                }
                Ok(None) => None,
                Ok(Some(Err(error))) => Some((Err(std::io::Error::other(error)), None)),
                Ok(Some(Ok(chunk))) => {
                    floor.seen += chunk.len();
                    if floor.seen >= MIN_BODY_PROGRESS {
                        floor.seen = 0;
                        floor.deadline = Instant::now() + window;
                    }
                    Some((Ok(chunk), Some(floor)))
                }
            }
        },
    ))
}

/// How long an ordinary JSON body may take to arrive: four times the 15
/// seconds a client waits, so a body that stops coming holds no connection,
/// nor a shutdown, for long.
const JSON_DEADLINE: Duration = Duration::from_secs(60);

/// A JSON body that arrives within [`JSON_DEADLINE`], refused as
/// [`ErrorKind::InvalidRequest`] with serde's message when it isn't the JSON
/// the path takes, and as [`ErrorKind::TooLarge`] when it is over the
/// route's limit.
#[derive(Debug)]
pub(crate) struct JsonBody<T>(pub(crate) T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for JsonBody<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, _state: &S) -> Result<Self, Self::Rejection> {
        json_within(request, JSON_DEADLINE).await.map(Self)
    }
}

/// The JSON body of `request`, refused as [`JsonBody`] says, and when it
/// hasn't arrived within `deadline`.
async fn json_within<T: DeserializeOwned>(
    request: Request,
    deadline: Duration,
) -> Result<T, ApiError> {
    let parsed = tokio::time::timeout(deadline, Json::<T>::from_request(request, &()))
        .await
        .map_err(|_| {
            ApiError::invalid(format!(
                "the body didn't arrive within {} seconds",
                deadline.as_secs()
            ))
        })?;
    match parsed {
        Ok(Json(value)) => Ok(value),
        Err(rejection) if rejection.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            Err(ApiError::new(
                ErrorKind::TooLarge,
                "the request is bigger than this server reads in one go",
            ))
        }
        Err(rejection) => Err(ApiError::invalid(rejection.body_text())),
    }
}

/// The IP a request counts against for rate limits: the TCP peer, or the
/// client a trusted reverse proxy names.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClientIp(pub(crate) IpAddr);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = ApiError;

    fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> impl Future<Output = Result<Self, Self::Rejection>> + Send {
        let ip = match parts.extensions.get::<ConnectInfo<SocketAddr>>() {
            Some(ConnectInfo(peer)) => {
                Ok(Self(client_ip(peer.ip(), &parts.headers, &state.0.config)))
            }
            None => Err(ApiError::new(
                ErrorKind::Internal,
                "the server doesn't know who is asking",
            )),
        };
        std::future::ready(ip)
    }
}

/// The client behind `peer`. When `peer` is a trusted proxy, that is the
/// right-most `X-Forwarded-For` entry that isn't a trusted proxy too;
/// otherwise, and when no entry names one, it is `peer`. The walk stops at
/// an entry that isn't an IP: nothing to the left of it can be trusted.
///
/// `X-Real-IP` never counts: a plain TCP forwarder on loopback adds no
/// header, so a client could name any IP it liked in its own.
fn client_ip(peer: IpAddr, headers: &HeaderMap, config: &Config) -> IpAddr {
    let peer = peer.to_canonical();
    if !config.trusts_proxy(peer) {
        return peer;
    }
    let entries: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .collect();
    for entry in entries.iter().rev() {
        let Ok(address) = entry.trim().parse::<IpAddr>() else {
            break;
        };
        let address = address.to_canonical();
        if !config.trusts_proxy(address) {
            return address;
        }
    }
    peer
}

/// The Machine whose token signed the request, refused as
/// [`ErrorKind::SignedOut`] when there is none.
#[derive(Debug, Clone)]
pub(crate) struct Authenticated {
    pub(crate) owner: TokenOwner,
    /// The token's hash, which the push socket checks again later.
    pub(crate) token_hash: Hash,
}

impl FromRequestParts<AppState> for Authenticated {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
            .map(|(_, token)| token.trim())
            .filter(|token| !token.is_empty());
        let Some(token) = token else {
            return Err(signed_out("this needs a Machine's token: sign in first"));
        };
        let hash = token_hash(token);
        let now = state.now();
        match state
            .store(move |store| store.token_owner(&hash, now))
            .await?
        {
            Some(owner) => Ok(Self {
                owner,
                token_hash: hash,
            }),
            None => Err(signed_out(
                "this Machine isn't signed in: its token is unknown or was signed out",
            )),
        }
    }
}

fn signed_out(message: &str) -> ApiError {
    ApiError::new(ErrorKind::SignedOut, message)
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;
    use std::time::Duration;

    use axum::body::{Body, Bytes, to_bytes};
    use futures_util::{StreamExt as _, stream};

    use axum::http::{HeaderMap, HeaderValue};

    use super::{MIN_BODY_PROGRESS, client_ip, json_within, with_progress_floor};
    use crate::config::Config;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn trusting(proxies: &[&str]) -> Config {
        Config {
            trusted_proxies: proxies.iter().map(|proxy| proxy.parse().unwrap()).collect(),
            ..Config::default()
        }
    }

    fn forwarded_for(value: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static(value));
        headers
    }

    #[test]
    fn a_proxy_on_loopback_names_the_client_in_its_right_most_entry() {
        let headers = forwarded_for("203.0.113.9, 198.51.100.7");
        let config = Config::default();
        assert_eq!(
            client_ip(ip("127.0.0.1"), &headers, &config),
            ip("198.51.100.7")
        );
        assert_eq!(client_ip(ip("::1"), &headers, &config), ip("198.51.100.7"));
        assert_eq!(
            client_ip(ip("::ffff:127.0.0.1"), &headers, &config),
            ip("198.51.100.7")
        );
    }

    #[test]
    fn a_proxy_in_a_docker_range_is_trusted_once_listed() {
        let headers = forwarded_for("198.51.100.7");
        let peer = ip("172.18.0.2");
        assert_eq!(client_ip(peer, &headers, &Config::default()), peer);
        let docker = trusting(&["172.16.0.0/12"]);
        assert_eq!(client_ip(peer, &headers, &docker), ip("198.51.100.7"));
    }

    #[test]
    fn trusted_proxies_in_the_chain_are_skipped() {
        let mut headers = forwarded_for("203.0.113.9, 198.51.100.7");
        headers.append("x-forwarded-for", HeaderValue::from_static("10.0.0.5"));
        let config = trusting(&["127.0.0.1", "10.0.0.0/8"]);
        assert_eq!(
            client_ip(ip("127.0.0.1"), &headers, &config),
            ip("198.51.100.7")
        );
    }

    #[test]
    fn x_real_ip_never_counts() {
        let mut headers = HeaderMap::new();
        headers.insert("x-real-ip", HeaderValue::from_static("198.51.100.7"));
        let config = Config::default();
        assert_eq!(
            client_ip(ip("127.0.0.1"), &headers, &config),
            ip("127.0.0.1")
        );
        headers.insert("x-forwarded-for", HeaderValue::from_static("127.0.0.1"));
        assert_eq!(
            client_ip(ip("127.0.0.1"), &headers, &config),
            ip("127.0.0.1")
        );
    }

    #[test]
    fn a_peer_that_isnt_trusted_counts_as_itself() {
        let headers = forwarded_for("198.51.100.7");
        assert_eq!(
            client_ip(ip("192.0.2.1"), &headers, &Config::default()),
            ip("192.0.2.1")
        );
        assert_eq!(
            client_ip(ip("127.0.0.1"), &headers, &trusting(&[])),
            ip("127.0.0.1")
        );
    }

    #[test]
    fn the_walk_stops_at_an_entry_that_isnt_an_ip() {
        let config = Config::default();
        let garbage = forwarded_for("unknown");
        assert_eq!(
            client_ip(ip("127.0.0.1"), &garbage, &config),
            ip("127.0.0.1")
        );
        let behind_garbage = forwarded_for("198.51.100.7, unknown, 127.0.0.1");
        assert_eq!(
            client_ip(ip("127.0.0.1"), &behind_garbage, &config),
            ip("127.0.0.1")
        );
    }

    const WINDOW: Duration = Duration::from_millis(100);

    #[tokio::test]
    async fn a_body_that_sends_a_few_bytes_and_then_pends_is_refused_as_stalled() {
        let slow = stream::iter([Ok::<_, std::io::Error>(Bytes::from_static(b"{\"a\""))])
            .chain(stream::pending());
        let body = with_progress_floor(Body::from_stream(slow), WINDOW);
        let error = to_bytes(body, usize::MAX).await.unwrap_err();
        assert!(error.to_string().contains("stalled"), "{error}");
    }

    #[tokio::test]
    async fn a_body_that_ends_under_the_floor_is_fine() {
        let body = with_progress_floor(Body::from("{}"), WINDOW);
        assert_eq!(to_bytes(body, usize::MAX).await.unwrap(), "{}");
    }

    #[tokio::test]
    async fn a_body_that_brings_the_floor_in_each_window_is_not_cut_off() {
        let chunk = Bytes::from(vec![0; MIN_BODY_PROGRESS]);
        let steady = stream::unfold(0, move |sent| {
            let chunk = chunk.clone();
            async move { (sent < 4).then(|| (Ok::<_, std::io::Error>(chunk), sent + 1)) }
        });
        let body = with_progress_floor(Body::from_stream(steady), WINDOW);
        assert_eq!(
            to_bytes(body, usize::MAX).await.unwrap().len(),
            4 * MIN_BODY_PROGRESS
        );
    }

    #[tokio::test]
    async fn a_body_that_keeps_coming_and_never_ends_is_refused_at_the_deadline() {
        // Over the floor in every window, so only the deadline ends it.
        let chunk = Bytes::from(vec![b' '; MIN_BODY_PROGRESS]);
        let endless = stream::once(async { Ok::<_, std::io::Error>(Bytes::from_static(b"[")) })
            .chain(
                stream::repeat_with(move || Ok(chunk.clone())).then(|chunk| async {
                    // About 640 KiB in the 200 ms, under axum's 2 MB default.
                    tokio::time::sleep(Duration::from_millis(20)).await;
                    chunk
                }),
            );
        let request = axum::http::Request::builder()
            .header(axum::http::header::CONTENT_TYPE, "application/json")
            .body(with_progress_floor(Body::from_stream(endless), WINDOW))
            .unwrap();
        let read = tokio::time::timeout(
            Duration::from_secs(10),
            json_within::<serde_json::Value>(request, Duration::from_millis(200)),
        )
        .await
        .expect("the deadline should end the read");
        let error = read.unwrap_err();
        assert!(error.body().message.contains("didn't arrive"), "{error:?}");
    }
}
