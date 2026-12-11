//! What a forge CLI's `api` call answers (ADR 0241): the HTTP status, the
//! `ETag`, the rate-limit headers and the body, read from `--include`
//! output. Status codes are read from the answer, never from English
//! stderr.

use std::time::Duration;

/// The rate-limit headers of an answer, as the forge sent them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RateHeaders {
    /// The requests allowed per window (`X-RateLimit-Limit`,
    /// `RateLimit-Limit`).
    pub(crate) limit: Option<u32>,
    /// The requests left in the window.
    pub(crate) remaining: Option<u32>,
    /// When the window resets, seconds since the Unix epoch.
    pub(crate) reset_at_s: Option<i64>,
    /// `Retry-After`, in seconds.
    pub(crate) retry_after_s: Option<u32>,
}

/// One answer of `gh api --include` or `glab api --include`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ApiAnswer {
    /// The HTTP status.
    pub(crate) status: u16,
    /// The `ETag`, as the server wrote it (weak marker and quotes kept),
    /// ready for the next `If-None-Match`.
    pub(crate) etag: Option<String>,
    /// The rate-limit headers.
    pub(crate) rate: RateHeaders,
    /// The body; empty for a 304.
    pub(crate) body: Vec<u8>,
}

impl ApiAnswer {
    /// Whether the status is 2xx.
    pub(crate) const fn ok(&self) -> bool {
        self.status >= 200 && self.status < 300
    }

    /// Whether the server said nothing changed since the `ETag` sent.
    pub(crate) const fn not_modified(&self) -> bool {
        self.status == 304
    }

    /// Whether the status says the forge limited the rate (403 or 429 with
    /// nothing left, or a `Retry-After`).
    pub(crate) const fn rate_limited(&self) -> bool {
        self.status == 429
            || (self.status == 403
                && (self.rate.retry_after_s.is_some() || matches!(self.rate.remaining, Some(0))))
    }

    /// How long the server asked to wait, from `Retry-After`.
    pub(crate) fn retry_after(&self) -> Option<Duration> {
        self.rate
            .retry_after_s
            .map(|seconds| Duration::from_secs(u64::from(seconds)))
    }
}

/// Splits the first line off `bytes`, without its `\n` or `\r\n`.
///
/// Returns the line and what follows it; `None` when `bytes` is empty.
fn split_line(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    if bytes.is_empty() {
        return None;
    }
    let (line, rest) = bytes
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or((bytes, &[][..]), |end| (&bytes[..end], &bytes[end + 1..]));
    Some((line.strip_suffix(b"\r").unwrap_or(line), rest))
}

/// The status code of an `HTTP/<version> <code> <text>` line.
fn parse_status(line: &[u8]) -> Option<u16> {
    let line = std::str::from_utf8(line).ok()?;
    let mut words = line.split_ascii_whitespace();
    words
        .next()
        .filter(|version| version.starts_with("HTTP/"))?;
    words.next()?.parse().ok()
}

/// Reads one `Name: value` header line into `etag` and `rate`; a line that
/// isn't a header, or a header the daemon doesn't use, changes nothing.
fn read_header(line: &[u8], etag: &mut Option<String>, rate: &mut RateHeaders) {
    let Some((name, value)) = std::str::from_utf8(line)
        .ok()
        .and_then(|line| line.split_once(':'))
    else {
        return;
    };
    let value = value.trim();
    match name.trim().to_ascii_lowercase().as_str() {
        "etag" => *etag = Some(value.to_owned()).filter(|value| !value.is_empty()),
        "x-ratelimit-limit" | "ratelimit-limit" => rate.limit = value.parse().ok(),
        "x-ratelimit-remaining" | "ratelimit-remaining" => rate.remaining = value.parse().ok(),
        "x-ratelimit-reset" | "ratelimit-reset" => rate.reset_at_s = value.parse().ok(),
        "retry-after" => rate.retry_after_s = value.parse().ok(),
        _ => {}
    }
}

/// Parses what `gh api --include` or `glab api --include` printed: a status
/// line, header lines up to a blank line (`\r\n` or `\n`), then the body.
///
/// Header names are case-insensitive. The `ETag` keeps the server's exact
/// text. A missing blank line (a header-only 304) gives an empty body.
///
/// # Arguments
///
/// * `stdout` - The CLI's standard output.
///
/// # Returns
///
/// The answer; `None` when `stdout` doesn't start with a status line.
pub(crate) fn parse_include(stdout: &[u8]) -> Option<ApiAnswer> {
    let (status_line, mut rest) = split_line(stdout)?;
    let status = parse_status(status_line)?;
    let mut etag = None;
    let mut rate = RateHeaders::default();
    let mut body = Vec::new();
    while let Some((line, after)) = split_line(rest) {
        rest = after;
        if line.trim_ascii().is_empty() {
            body = rest.to_vec();
            break;
        }
        read_header(line, &mut etag, &mut rate);
    }
    Some(ApiAnswer {
        status,
        etag,
        rate,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::{RateHeaders, parse_include};

    #[test]
    fn a_github_answer_gives_status_etag_rate_and_body() {
        let text = "HTTP/2.0 200 OK\r\nEtag: W/\"abc\"\r\nX-Ratelimit-Limit: 5000\r\n\
                    X-Ratelimit-Remaining: 4999\r\nX-Ratelimit-Reset: 1700000000\r\n\r\n{\"a\":1}";

        let answer = parse_include(text.as_bytes()).unwrap();

        assert_eq!(answer.status, 200);
        assert_eq!(answer.etag.as_deref(), Some("W/\"abc\""));
        assert_eq!(
            answer.rate,
            RateHeaders {
                limit: Some(5000),
                remaining: Some(4999),
                reset_at_s: Some(1_700_000_000),
                retry_after_s: None,
            }
        );
        assert_eq!(answer.body, b"{\"a\":1}");
    }

    #[test]
    fn a_gitlab_answer_with_lf_lines_and_lowercase_names_parses() {
        let text = "HTTP/1.1 429 Too Many Requests\nratelimit-limit: 60\nratelimit-remaining: 0\n\
                    ratelimit-reset: 1700000100\nretry-after: 30\n\n{\"message\":\"slow\"}";

        let answer = parse_include(text.as_bytes()).unwrap();

        assert_eq!(answer.status, 429);
        assert_eq!(answer.rate.limit, Some(60));
        assert_eq!(answer.rate.remaining, Some(0));
        assert_eq!(answer.rate.reset_at_s, Some(1_700_000_100));
        assert_eq!(answer.rate.retry_after_s, Some(30));
        assert!(answer.rate_limited());
    }

    #[test]
    fn a_header_only_not_modified_answer_has_no_body_even_without_a_blank_line() {
        let with = parse_include(b"HTTP/2.0 304 Not Modified\r\nEtag: \"x\"\r\n\r\n").unwrap();
        let without = parse_include(b"HTTP/2.0 304 Not Modified\r\nEtag: \"x\"").unwrap();

        assert!(with.not_modified() && without.not_modified());
        assert_eq!(with, without);
        assert_eq!(with.etag.as_deref(), Some("\"x\""));
        assert!(with.body.is_empty());
    }

    #[test]
    fn a_body_with_blank_lines_is_kept_whole() {
        let answer =
            parse_include(b"HTTP/2.0 200 OK\r\nEtag: \"e\"\r\n\r\nfirst\n\nsecond\r\n\r\n")
                .unwrap();

        assert_eq!(answer.body, b"first\n\nsecond\r\n\r\n");
    }

    #[test]
    fn extra_whitespace_around_header_values_is_dropped() {
        let answer =
            parse_include(b"HTTP/2.0   404   Not Found\r\nETag:   \"padded\"  \r\n\r\n").unwrap();

        assert_eq!(answer.status, 404);
        assert_eq!(answer.etag.as_deref(), Some("\"padded\""));
    }

    #[test]
    fn output_without_a_status_line_is_no_answer() {
        assert_eq!(parse_include(b""), None);
        assert_eq!(parse_include(b"{\"message\":\"x\"}"), None);
        assert_eq!(parse_include(b"HTTP/2.0 abc\r\n\r\n"), None);
        assert_eq!(parse_include(b"gh: not logged in\n"), None);
    }
}
