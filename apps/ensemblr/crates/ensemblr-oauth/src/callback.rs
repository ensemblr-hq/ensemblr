//! The loopback callback a sign-in comes back to: one HTTP server on
//! `127.0.0.1`, on the first free port of the list, that takes one
//! callback and closes (A07 INT-08/14).
//!
//! It answers `GET /callback` only; a request whose `Sec-Fetch-Mode` is
//! there and isn't `navigate` is refused; one without `state`, or with
//! another (compared in constant time), settles nothing; the first good
//! one settles it, once; after the deadline it is gone. Its pages are
//! constant English (the one exception to ADR 0115, as the browser shows
//! them), never a parameter of the request.

use std::collections::HashMap;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::response::{IntoResponse as _, Response};
use axum::routing::any;
use subtle::ConstantTimeEq as _;
use tokio::sync::{Notify, oneshot};
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// Why a sign-in's callback didn't give a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CallbackError {
    /// Every port of the list is taken.
    #[error("every callback port is in use")]
    PortsBusy,
    /// The browser didn't come back in time.
    #[error("the sign-in timed out")]
    TimedOut,
    /// Linear, or the user, refused.
    #[error("the sign-in was refused")]
    Denied,
}

/// The page a finished sign-in shows.
pub const CONNECTED_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Ensemblr</title>\
<p style=\"font:16px system-ui;margin:4em auto;max-width:28em\">&#10003; Ensemblr is connected \
to Linear. You can close this tab.</p>";

/// The page a refused sign-in shows.
pub const REFUSED_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Ensemblr</title>\
<p style=\"font:16px system-ui;margin:4em auto;max-width:28em\">Linear didn't connect. You can \
close this tab and try again from Ensemblr.</p>";

/// The page any other request gets.
pub const INVALID_PAGE: &str = "<!doctype html><meta charset=utf-8><title>Ensemblr</title>\
<p style=\"font:16px system-ui;margin:4em auto;max-width:28em\">This page isn't part of a \
sign-in Ensemblr is waiting for.</p>";

/// A callback waiting for its one request.
#[derive(Debug)]
pub struct Callback {
    port: u16,
    code: oneshot::Receiver<Result<String, CallbackError>>,
    deadline: Instant,
    task: JoinHandle<()>,
}

impl Drop for Callback {
    fn drop(&mut self) {
        self.task.abort();
    }
}

#[derive(Debug)]
struct Settle {
    state: String,
    sender: Mutex<Option<oneshot::Sender<Result<String, CallbackError>>>>,
    done: Notify,
    connected_page: &'static str,
    refused_page: &'static str,
}

impl Callback {
    /// Listens on the first of `ports` that is free (`0`: any), for a
    /// callback carrying `state`, until `timeout` from now. Call it inside
    /// a tokio runtime.
    ///
    /// # Errors
    ///
    /// `PortsBusy` when none is free.
    pub fn bind(ports: &[u16], state: String, timeout: Duration) -> Result<Self, CallbackError> {
        Self::bind_with_pages(ports, state, timeout, CONNECTED_PAGE, REFUSED_PAGE)
    }

    /// Binds configured ports with caller-supplied constant success and refusal pages.
    /// Inputs are the candidate ports, expected state, timeout and trusted HTML pages.
    /// Returns the waiting callback.
    /// # Errors
    /// Returns `PortsBusy` when no candidate can bind.
    pub fn bind_with_pages(
        ports: &[u16],
        state: String,
        timeout: Duration,
        connected_page: &'static str,
        refused_page: &'static str,
    ) -> Result<Self, CallbackError> {
        let bound = ports
            .iter()
            .find_map(|port| std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, *port)).ok())
            .ok_or(CallbackError::PortsBusy)?;
        let port = bound
            .local_addr()
            .map_err(|_| CallbackError::PortsBusy)?
            .port();
        bound
            .set_nonblocking(true)
            .map_err(|_| CallbackError::PortsBusy)?;
        let listener =
            tokio::net::TcpListener::from_std(bound).map_err(|_| CallbackError::PortsBusy)?;
        let (sender, code) = oneshot::channel();
        let settle = Arc::new(Settle {
            state,
            sender: Mutex::new(Some(sender)),
            done: Notify::new(),
            connected_page,
            refused_page,
        });
        let router = Router::new()
            .route("/callback", any(callback))
            .fallback(|| async { page(StatusCode::NOT_FOUND, INVALID_PAGE) })
            .with_state(Arc::clone(&settle));
        let task = tokio::spawn(async move {
            let shutdown = async move {
                tokio::select! {
                    () = settle.done.notified() => {}
                    () = tokio::time::sleep(timeout) => {}
                }
            };
            if let Err(error) = axum::serve(listener, router)
                .with_graceful_shutdown(shutdown)
                .await
            {
                tracing::warn!(%error, "sign-in callback stopped");
            }
        });
        Ok(Self {
            port,
            code,
            deadline: Instant::now() + timeout,
            task,
        })
    }

    /// The port it listens on.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// The redirect URI Linear sends the browser back to.
    #[must_use]
    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }

    /// The code, once the browser comes back with it.
    ///
    /// # Errors
    ///
    /// `TimedOut` past the deadline, `Denied` when Linear refused.
    pub async fn code(mut self) -> Result<String, CallbackError> {
        match tokio::time::timeout_at(self.deadline, &mut self.code).await {
            Ok(Ok(settled)) => settled,
            Ok(Err(_)) | Err(_) => Err(CallbackError::TimedOut),
        }
    }
}

fn page(status: StatusCode, html: &'static str) -> Response {
    (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        html,
    )
        .into_response()
}

/// Validates the method, navigation headers and state from one callback request.
/// Returns a constant caller-selected page and settles the waiting code once.
async fn callback(
    State(settle): State<Arc<Settle>>,
    method: Method,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if method != Method::GET {
        return page(StatusCode::METHOD_NOT_ALLOWED, INVALID_PAGE);
    }
    let fetch_mode = headers
        .get("sec-fetch-mode")
        .map(|mode| mode.as_bytes() == b"navigate");
    if fetch_mode == Some(false) {
        return page(StatusCode::FORBIDDEN, INVALID_PAGE);
    }
    let matches = query.get("state").is_some_and(|state| {
        let (state, expected) = (state.as_bytes(), settle.state.as_bytes());
        state.len() == expected.len() && bool::from(state.ct_eq(expected))
    });
    if !matches {
        return page(StatusCode::BAD_REQUEST, INVALID_PAGE);
    }
    let outcome = if query.contains_key("error") {
        Err(CallbackError::Denied)
    } else if let Some(code) = query.get("code").filter(|code| !code.is_empty()) {
        Ok(code.clone())
    } else {
        return page(StatusCode::BAD_REQUEST, INVALID_PAGE);
    };
    let sender = settle
        .sender
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    let Some(sender) = sender else {
        return page(StatusCode::GONE, INVALID_PAGE);
    };
    let shown = if outcome.is_ok() {
        settle.connected_page
    } else {
        settle.refused_page
    };
    // The waiter may have gone; the page is the same either way.
    let _gone = sender.send(outcome);
    settle.done.notify_one();
    page(StatusCode::OK, shown)
}

#[cfg(test)]
mod tests;
