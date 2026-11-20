//! A stand-in Sync server on loopback: it answers each request by its
//! request line, and holds the ones a test says to until it lets them go.

use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{mpsc, watch};

/// How the stand-in answers one request.
pub(super) struct Answer {
    pub(super) status: &'static str,
    pub(super) body: String,
    /// Whether to wait for [`StandIn::release`] before answering.
    pub(super) hold: bool,
}

impl Answer {
    pub(super) fn now(status: &'static str, body: &str) -> Self {
        Self {
            status,
            body: body.to_owned(),
            hold: false,
        }
    }

    pub(super) fn held(status: &'static str, body: &str) -> Self {
        Self {
            hold: true,
            ..Self::now(status, body)
        }
    }
}

type Router = Arc<dyn Fn(&str) -> Answer + Send + Sync>;

pub(super) struct StandIn {
    pub(super) address: String,
    /// Each request line, as it arrives.
    pub(super) seen: mpsc::UnboundedReceiver<String>,
    release: watch::Sender<bool>,
}

impl StandIn {
    pub(super) async fn start(route: impl Fn(&str) -> Answer + Send + Sync + 'static) -> Self {
        Self::start_recording(Arc::default(), route).await
    }

    /// `start`, pushing each request's body onto `bodies` before it is
    /// routed, so a route can answer by what an earlier request sent.
    pub(super) async fn start_recording(
        bodies: Arc<Mutex<Vec<String>>>,
        route: impl Fn(&str) -> Answer + Send + Sync + 'static,
    ) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (seen_sender, seen) = mpsc::unbounded_channel();
        let (release, released) = watch::channel(false);
        let route: Router = Arc::new(route);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let route = Arc::clone(&route);
                let seen = seen_sender.clone();
                let mut released = released.clone();
                let bodies = Arc::clone(&bodies);
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut buffer = [0; 4096];
                    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                        match stream.read(&mut buffer).await {
                            Ok(0) | Err(_) => return,
                            Ok(read) => request.extend_from_slice(&buffer[..read]),
                        }
                    }
                    let head_end = request
                        .windows(4)
                        .position(|window| window == b"\r\n\r\n")
                        .map_or(request.len(), |at| at + 4);
                    let wanted = String::from_utf8_lossy(&request[..head_end])
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(':')?;
                            name.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse::<usize>().ok())?
                        })
                        .unwrap_or(0);
                    while request.len() < head_end + wanted {
                        match stream.read(&mut buffer).await {
                            Ok(0) | Err(_) => return,
                            Ok(read) => request.extend_from_slice(&buffer[..read]),
                        }
                    }
                    let text = String::from_utf8_lossy(&request);
                    let line = text.lines().next().unwrap_or_default().to_owned();
                    bodies
                        .lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&request[head_end..]).into_owned());
                    let answer = route(&line);
                    let _seen = seen.send(line);
                    if answer.hold {
                        let _released = released.wait_for(|released| *released).await;
                    }
                    let reply = format!(
                        "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
                         Connection: close\r\n\r\n{}",
                        answer.status,
                        answer.body.len(),
                        answer.body
                    );
                    let _written = stream.write_all(reply.as_bytes()).await;
                    let _closed = stream.shutdown().await;
                });
            }
        });
        Self {
            address,
            seen,
            release,
        }
    }

    /// Waits for a request whose line starts with `start`.
    pub(super) async fn arrives(&mut self, start: &str) {
        while let Some(line) = self.seen.recv().await {
            if line.starts_with(start) {
                return;
            }
        }
        panic!("the stand-in stopped before {start}");
    }

    /// Answers every held request, and every later one at once.
    pub(super) fn release(&self) {
        let _sent = self.release.send(true);
    }
}
