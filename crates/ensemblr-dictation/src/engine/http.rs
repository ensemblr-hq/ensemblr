//! The model's download over HTTPS: ureq, blocking, rustls with Mozilla's
//! roots compiled in, so it works the same on every distribution and in
//! the AppImage. ureq follows the redirect Hugging Face answers with to
//! its CDN, and the proxy the environment names.

use std::io::{self, Read};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use ureq::Agent;
use ureq::http::{StatusCode, header};

use super::download::{Body, Source};
use crate::DictationError;

/// How long each step before the body may take: looking the host up,
/// connecting, sending the request and receiving the response's head.
const CONNECT: Duration = Duration::from_secs(30);

/// The slowest line a model arrives on in one try, in bytes a second. The
/// download resumes, so a slower one gets there in more than one try.
const SLOWEST: u64 = 64 * 1024;

/// How long the body may go without a single byte before the download gives
/// up on the connection. ureq's body timeout is one budget for the whole
/// body, so a stalled line would hold the caller, and its cancel button, for
/// all of [`body_limit`]. The next try resumes from the `.part` file.
const IDLE: Duration = Duration::from_secs(30);

/// The most one read hands over.
const CHUNK: usize = 64 * 1024;

/// How long the whole body of a file of `size` bytes may take, at
/// [`SLOWEST`]. It also bounds how long a read stuck on a stalled connection
/// keeps its thread and socket after [`IDLE`] gave up on it. Returns that
/// long.
const fn body_limit(size: u64) -> Duration {
    Duration::from_secs(size / SLOWEST)
}

/// Downloads from one URL.
#[derive(Debug)]
pub(super) struct Http {
    url: &'static str,
    agent: Agent,
}

impl Http {
    /// A source for the file of `size` bytes at `url`. Returns it.
    pub(super) fn new(url: &'static str, size: u64) -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            // The checksum keeps the bytes honest either way; this keeps a
            // redirect from sending the request in the clear.
            .https_only(true)
            .user_agent(concat!("concierge/", env!("CARGO_PKG_VERSION")))
            .timeout_resolve(Some(CONNECT))
            .timeout_connect(Some(CONNECT))
            .timeout_send_request(Some(CONNECT))
            .timeout_recv_response(Some(CONNECT))
            .timeout_recv_body(Some(body_limit(size)))
            .build()
            .new_agent();
        Self { url, agent }
    }
}

impl Source for Http {
    fn fetch(&self, offset: u64) -> Result<Body, DictationError> {
        let mut request = self.agent.get(self.url);
        if offset > 0 {
            request = request.header(header::RANGE, format!("bytes={offset}-"));
        }
        let response = request
            .call()
            .map_err(|error| DictationError::Download(error.to_string()))?;
        let status = response.status();
        let resumed = match status {
            StatusCode::OK => false,
            StatusCode::PARTIAL_CONTENT => {
                let range = response
                    .headers()
                    .get(header::CONTENT_RANGE)
                    .and_then(|value| value.to_str().ok());
                if !starts_at(range, offset) {
                    return Err(DictationError::Download(
                        "the server resumed from the wrong place".to_owned(),
                    ));
                }
                true
            }
            status => {
                return Err(DictationError::Download(format!(
                    "the server answered {status}"
                )));
            }
        };
        Ok(Body {
            reader: Box::new(IdleReader::new(response.into_body().into_reader(), IDLE)),
            resumed,
        })
    }
}

/// A reader that fails with [`io::ErrorKind::TimedOut`] when the reader
/// under it hands over nothing for `idle`.
///
/// The reads happen on a thread of their own, so a read stuck on a dead
/// connection doesn't hold the caller. Dropping the reader lets that thread
/// go the moment its read returns, which on a dead connection is at the
/// latest when [`body_limit`] runs out.
struct IdleReader {
    chunks: Receiver<io::Result<Vec<u8>>>,
    idle: Duration,
    pending: Vec<u8>,
    taken: usize,
    done: bool,
}

impl IdleReader {
    /// Reads `source` on a thread of its own, giving up on it after `idle`
    /// without data.
    ///
    /// The thread is one chunk ahead, so it reads while the caller writes to
    /// disk but doesn't run away from it. A thread that can't start is the
    /// reader's first error.
    fn new<R: Read + Send + 'static>(mut source: R, idle: Duration) -> Self {
        let (sender, chunks) = mpsc::sync_channel(1);
        let spawned = thread::Builder::new()
            .name("dictation-download".to_owned())
            .spawn(move || {
                loop {
                    let mut buffer = vec![0; CHUNK];
                    let chunk = source.read(&mut buffer).map(|read| {
                        buffer.truncate(read);
                        buffer
                    });
                    let last = !matches!(&chunk, Ok(chunk) if !chunk.is_empty());
                    if sender.send(chunk).is_err() || last {
                        return;
                    }
                }
            });
        let chunks = match spawned {
            Ok(_) => chunks,
            Err(error) => {
                let (failed, chunks) = mpsc::sync_channel(1);
                let _ = failed.send(Err(error));
                chunks
            }
        };
        Self {
            chunks,
            idle,
            pending: Vec::new(),
            taken: 0,
            done: false,
        }
    }
}

impl Read for IdleReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.taken == self.pending.len() && !self.done {
            match self.chunks.recv_timeout(self.idle) {
                Ok(Ok(chunk)) => {
                    self.done = chunk.is_empty();
                    self.pending = chunk;
                    self.taken = 0;
                }
                Ok(Err(error)) => {
                    self.done = true;
                    return Err(error);
                }
                Err(RecvTimeoutError::Timeout) => {
                    self.done = true;
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        format!("no data for {} seconds", self.idle.as_secs()),
                    ));
                }
                // The thread ended without a last chunk: it panicked.
                Err(RecvTimeoutError::Disconnected) => {
                    self.done = true;
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
            }
        }
        let mut available = self.pending.get(self.taken..).unwrap_or_default();
        let count = available.read(buffer)?;
        self.taken += count;
        Ok(count)
    }
}

/// Whether a `Content-Range` header, `bytes <first>-<last>/<size>`, starts
/// at `offset`.
fn starts_at(range: Option<&str>, offset: u64) -> bool {
    range
        .and_then(|range| range.strip_prefix("bytes "))
        .and_then(|range| range.split_once('-'))
        .and_then(|(first, _)| first.trim().parse::<u64>().ok())
        == Some(offset)
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor, Read};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::{Http, IdleReader, Source, starts_at};
    use crate::{BASE_EN, COHERE_TRANSCRIBE_2_NANO, DictationError};

    #[test]
    fn plain_http_is_refused_before_any_connection() {
        // Port 9 is discard; the refusal comes before a socket is opened.
        let fetched = Http::new("http://127.0.0.1:9/model.bin", 1).fetch(0);
        assert!(
            matches!(&fetched, Err(DictationError::Download(reason)) if reason.contains("https")),
            "{:?}",
            fetched.err()
        );
    }

    /// Hands over `first`, then blocks until the test drops `release`.
    struct Stalls {
        first: Cursor<Vec<u8>>,
        release: mpsc::Receiver<()>,
    }

    impl Read for Stalls {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            match self.first.read(buffer)? {
                0 => {
                    let _ = self.release.recv();
                    Ok(0)
                }
                read => Ok(read),
            }
        }
    }

    #[test]
    fn a_bigger_model_gets_longer_to_arrive() {
        for size in [BASE_EN.size, COHERE_TRANSCRIBE_2_NANO.size] {
            let http = Http::new("https://example.invalid/model", size);
            let limit = http.agent.config().timeouts().recv_body.unwrap();
            let at_70_kib = Duration::from_secs(size / (70 * 1024));
            assert!(limit > at_70_kib, "{limit:?} for {size}");
        }
    }

    #[test]
    fn a_reader_that_keeps_up_is_passed_through_whole() {
        let bytes: Vec<u8> = (0..200_000_u32)
            .map(|n| u8::try_from(n % 251).unwrap())
            .collect();
        let mut reader = IdleReader::new(Cursor::new(bytes.clone()), Duration::from_secs(5));
        let mut read = Vec::new();
        reader.read_to_end(&mut read).unwrap();
        assert_eq!(read, bytes);
    }

    #[test]
    fn a_stalled_reader_times_out_after_what_arrived() {
        let (hold, release) = mpsc::channel();
        let source = Stalls {
            first: Cursor::new(b"abc".to_vec()),
            release,
        };
        let mut reader = IdleReader::new(source, Duration::from_millis(100));
        let mut buffer = [0; 8];
        assert_eq!(reader.read(&mut buffer).unwrap(), 3);

        let started = Instant::now();
        let error = reader.read(&mut buffer).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(5));
        drop(hold);
    }

    #[test]
    fn a_content_range_is_read_for_where_it_starts() {
        assert!(starts_at(Some("bytes 100-199/200"), 100));
        assert!(!starts_at(Some("bytes 0-199/200"), 100));
        assert!(!starts_at(Some("items 100-199/200"), 100));
        assert!(!starts_at(None, 100));
    }
}
