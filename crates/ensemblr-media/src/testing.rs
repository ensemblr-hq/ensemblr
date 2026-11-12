//! A loopback HTTP server for the daemons' media tests: it answers each
//! request from its routes and keeps each request's head.

use std::io::{BufRead as _, BufReader, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use url::Url;

/// One answer the server gives.
#[derive(Debug, Clone)]
pub struct Route {
    path: &'static str,
    content_type: &'static str,
    body: Vec<u8>,
    /// Whether to leave out `Content-Length` and end the body by closing.
    unsized_body: bool,
    /// Where a redirect sends the client.
    location: Option<String>,
    /// How long the server waits before it answers.
    delay: Duration,
}

impl Route {
    /// The same, with no `Content-Length`: the body ends when the server
    /// closes.
    #[must_use]
    pub fn unsized_body(self) -> Self {
        Self {
            unsized_body: true,
            ..self
        }
    }

    /// The same, answered only after `delay`: a slow server.
    #[must_use]
    pub fn delayed(self, delay: Duration) -> Self {
        Self { delay, ..self }
    }
}

/// `body` of `content_type` at `path`.
#[must_use]
pub fn route(path: &'static str, content_type: &'static str, body: &[u8]) -> Route {
    Route {
        path,
        content_type,
        body: body.to_vec(),
        unsized_body: false,
        location: None,
        delay: Duration::ZERO,
    }
}

/// A `302` at `path` to `location`.
#[must_use]
pub fn redirect(path: &'static str, location: &str) -> Route {
    Route {
        location: Some(location.to_owned()),
        ..route(path, "text/plain", b"")
    }
}

/// The server, on a port of its own until the test ends.
#[derive(Debug)]
pub struct Server {
    base: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Starts it, answering from `routes`; any other path is a `404`.
    ///
    /// # Panics
    ///
    /// When no loopback port can be bound.
    #[must_use]
    #[expect(
        clippy::expect_used,
        reason = "a test's server that can't start fails the test"
    )]
    pub fn start(routes: Vec<Route>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let base = format!("http://{}", listener.local_addr().expect("its address"));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                answer(stream, &routes, &kept);
            }
        });
        Self { base, requests }
    }

    /// The address of `path` on it.
    ///
    /// # Panics
    ///
    /// When `path` doesn't make an address.
    #[must_use]
    #[expect(clippy::expect_used, reason = "a test's bad path fails the test")]
    pub fn url(&self, path: &str) -> Url {
        Url::parse(&format!("{}{path}", self.base)).expect("an address")
    }

    /// How many requests it got.
    #[must_use]
    pub fn hits(&self) -> usize {
        self.heads().len()
    }

    /// The head of each request it got, in order.
    #[must_use]
    pub fn heads(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Answers one request on `stream` from `routes`.
fn answer(mut stream: TcpStream, routes: &[Route], kept: &Mutex<Vec<String>>) {
    let Ok(reading) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(reading);
    let mut head = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
            break;
        }
        head.push_str(&line);
    }
    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
    kept.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(head);
    let found = routes
        .iter()
        .find(|route| path.split('?').next() == Some(route.path));
    let Some(found) = found else {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return;
    };
    std::thread::sleep(found.delay);
    if let Some(location) = &found.location {
        let head = format!(
            "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.write_all(head.as_bytes());
        return;
    }
    let length = if found.unsized_body {
        String::new()
    } else {
        format!("Content-Length: {}\r\n", found.body.len())
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\n{length}Connection: close\r\n\r\n",
        found.content_type
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&found.body);
}
