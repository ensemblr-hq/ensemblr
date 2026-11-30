//! Reading from the network: the release list with its `ETag`, the small
//! documents beside it, and the artifact's bytes as a stream.

use std::io::Read;
use std::time::Duration;

use ureq::Agent;
use ureq::http::{StatusCode, header};

use crate::source::Source;

/// How long looking the host up, connecting, sending the request and
/// receiving the response's head may each take.
const CONNECT: Duration = Duration::from_secs(30);

/// How long a whole body may take: 400 MiB at about 250 KiB/s.
const BODY: Duration = Duration::from_mins(30);

/// A stalled download gets at most 15 seconds per read before returning to the worker.
const READ_IDLE: Duration = Duration::from_secs(15);

/// The most a release list may be.
pub const MAX_RELEASE_LIST_BYTES: u64 = 4 * 1024 * 1024;

/// The most a feed document may be.
pub const MAX_FEED_BYTES: u64 = 1024 * 1024;

/// The most a signature file may be.
pub const MAX_SIGNATURE_BYTES: u64 = 16 * 1024;

/// Why a request failed.
#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    /// The server has nothing at the address.
    #[error("{url} was not found")]
    NotFound {
        /// The address asked for.
        url: String,
    },
    /// GitHub says the rate limit is used up: a 403 or 429 with
    /// `x-ratelimit-remaining: 0`. Both apps and everyone behind the same
    /// address share the 60 requests an hour.
    #[error("GitHub's rate limit is used up")]
    RateLimited {
        /// When the limit resets, in seconds since the epoch, from
        /// `x-ratelimit-reset`, when GitHub sent it.
        reset: Option<u64>,
    },
    /// The server answered with a status other than success.
    #[error("{url} answered {status}")]
    Status {
        /// The address asked for.
        url: String,
        /// The HTTP status code.
        status: u16,
    },
    /// The request didn't get an answer: no network, a failed handshake, a
    /// timeout.
    #[error("couldn't reach {url}: {message}")]
    Transport {
        /// The address asked for.
        url: String,
        /// What went wrong.
        message: String,
    },
    /// The body is longer than the limit for this kind of document.
    #[error("{url} is larger than {limit} bytes")]
    TooLarge {
        /// The address asked for.
        url: String,
        /// The limit that was passed.
        limit: u64,
    },
}

/// The answer to a request that carried an `ETag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Conditional {
    /// The server says nothing changed since the `ETag`.
    NotModified,
    /// The server sent the document.
    Fresh {
        /// The document.
        body: Vec<u8>,
        /// The `ETag` to send next time, when the server gave one.
        etag: Option<String>,
    },
}

/// A body being read, and its length when the server said.
pub struct Stream {
    /// The bytes.
    pub reader: Box<dyn Read + Send>,
    /// The `Content-Length`, when the server sent one.
    pub length: Option<u64>,
}

impl std::fmt::Debug for Stream {
    /// Writes the length; the reader has nothing to show.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stream")
            .field("length", &self.length)
            .finish_non_exhaustive()
    }
}

/// A blocking HTTP client with this crate's timeouts and user agent.
#[derive(Debug, Clone)]
pub struct Client {
    agent: Agent,
}

impl Client {
    /// A client for `source`: TLS only when the source requires it, which
    /// keeps a redirect from sending a request in the clear.
    #[must_use]
    pub fn new(source: &Source) -> Self {
        Self::with_read_idle(source, READ_IDLE)
    }

    /// Builds a client for `source` with a per-read idle limit.
    pub(crate) fn with_read_idle(source: &Source, idle: Duration) -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .https_only(source.requires_tls())
            .user_agent(concat!("ensemblr-update/", env!("CARGO_PKG_VERSION")))
            .timeout_resolve(Some(CONNECT))
            .timeout_connect(Some(CONNECT))
            .timeout_send_request(Some(CONNECT))
            .timeout_recv_response(Some(CONNECT))
            .timeout_recv_body(Some(BODY))
            .timeout_per_read(Some(idle))
            .build()
            .new_agent();
        Self { agent }
    }

    /// Reads the release list, sending `etag` as `If-None-Match` when there
    /// is one.
    ///
    /// # Errors
    ///
    /// A [`FetchError`] for anything but a 200 or a 304.
    pub fn releases(&self, source: &Source, etag: Option<&str>) -> Result<Conditional, FetchError> {
        let url = source.releases_url();
        let mut request = self
            .agent
            .get(&url)
            .header(header::ACCEPT, "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(etag) = etag {
            request = request.header(header::IF_NONE_MATCH, etag);
        }
        let mut response = request.call().map_err(|error| transport(&url, &error))?;
        match response.status() {
            StatusCode::NOT_MODIFIED => Ok(Conditional::NotModified),
            StatusCode::OK => {
                let etag = response
                    .headers()
                    .get(header::ETAG)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned);
                let body = read_limited(&mut response, &url, MAX_RELEASE_LIST_BYTES)?;
                Ok(Conditional::Fresh { body, etag })
            }
            status => Err(status_error(&url, status, response.headers())),
        }
    }

    /// Reads a small document, at most `limit` bytes.
    ///
    /// # Errors
    ///
    /// [`FetchError::NotFound`] for a 404, and another [`FetchError`] for any
    /// other failure, a body over `limit` included.
    pub fn small(&self, url: &str, limit: u64) -> Result<Vec<u8>, FetchError> {
        let mut response = self
            .agent
            .get(url)
            .call()
            .map_err(|error| transport(url, &error))?;
        match response.status() {
            StatusCode::OK => read_limited(&mut response, url, limit),
            status => Err(status_error(url, status, response.headers())),
        }
    }

    /// Opens the body at `url` for reading as a stream.
    ///
    /// # Errors
    ///
    /// [`FetchError::NotFound`] for a 404, and another [`FetchError`] for any
    /// other failure to get a 200.
    pub fn stream(&self, url: &str) -> Result<Stream, FetchError> {
        let response = self
            .agent
            .get(url)
            .call()
            .map_err(|error| transport(url, &error))?;
        match response.status() {
            StatusCode::OK => {
                let length = response
                    .headers()
                    .get(header::CONTENT_LENGTH)
                    .and_then(|value| value.to_str().ok())
                    .and_then(|value| value.parse().ok());
                Ok(Stream {
                    reader: Box::new(response.into_body().into_reader()),
                    length,
                })
            }
            status => Err(status_error(url, status, response.headers())),
        }
    }
}

/// Reads a response's body, refusing one longer than `limit`.
fn read_limited(
    response: &mut ureq::http::Response<ureq::Body>,
    url: &str,
    limit: u64,
) -> Result<Vec<u8>, FetchError> {
    response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|error| match error {
            ureq::Error::BodyExceedsLimit(_) => FetchError::TooLarge {
                url: url.to_owned(),
                limit,
            },
            other => transport(url, &other),
        })
}

/// A request that got no answer, as a [`FetchError`].
fn transport(url: &str, error: &ureq::Error) -> FetchError {
    FetchError::Transport {
        url: url.to_owned(),
        message: error.to_string(),
    }
}

/// A status that isn't success, as a [`FetchError`]; `headers` are the
/// response's, which say whether it is a rate limit.
fn status_error(url: &str, status: StatusCode, headers: &header::HeaderMap) -> FetchError {
    let text = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    let limited = matches!(
        status,
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    ) && text("x-ratelimit-remaining") == Some("0");
    if limited {
        FetchError::RateLimited {
            reset: text("x-ratelimit-reset").and_then(|value| value.parse().ok()),
        }
    } else if status == StatusCode::NOT_FOUND {
        FetchError::NotFound {
            url: url.to_owned(),
        }
    } else {
        FetchError::Status {
            url: url.to_owned(),
            status: status.as_u16(),
        }
    }
}
