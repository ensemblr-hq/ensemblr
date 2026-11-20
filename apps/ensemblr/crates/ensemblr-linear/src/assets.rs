//! Linear's images. They live on one uploads host, and a fetch carries the
//! account's bearer token, so nothing is fetched from any other. Their
//! addresses carry an expiring signature in the query; it is stripped
//! before an address reaches the app or an agent.

use crate::http;
use crate::{Endpoints, LinearError, Token};

/// The largest image fetched.
pub const MAX_IMAGE: u64 = 20 * 1024 * 1024;

/// `url` without its query and fragment, where Linear puts the signature.
#[must_use]
pub fn strip_signature(url: &str) -> String {
    url.split(['?', '#']).next().unwrap_or_default().to_owned()
}

/// Whether `url` is on `uploads_host` (`host` or `host:port`): `https://`,
/// or `http://` on loopback alone (the fake's).
#[must_use]
pub fn on_uploads_host(url: &str, uploads_host: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let at = parsed
        .port()
        .map_or_else(|| host.to_owned(), |port| format!("{host}:{port}"));
    let loopback = matches!(host, "127.0.0.1" | "localhost" | "[::1]");
    let secure = parsed.scheme() == "https" || (parsed.scheme() == "http" && loopback);
    secure
        && at.eq_ignore_ascii_case(uploads_host)
        && parsed.username().is_empty()
        && parsed.password().is_none()
}

/// `text` (Markdown) with every address on `uploads_host` stripped of its
/// signature.
#[must_use]
pub fn strip_signatures_in(text: &str, uploads_host: &str) -> String {
    // A scheme is case-insensitive (`HTTPS://` is a web address too), and
    // ASCII lowercasing keeps every byte offset of `text`.
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower.get(at..).and_then(|rest| rest.find("http")) {
        let start = at + found;
        let (Some(before), Some(from)) = (text.get(at..start), text.get(start..)) else {
            break;
        };
        out.push_str(before);
        let end = from
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | '"' | '\'' | '>' | ']' | '<'))
            .unwrap_or(from.len());
        let (url, _) = from.split_at(end);
        let stripped = strip_signature(url);
        out.push_str(if on_uploads_host(&stripped, uploads_host) {
            &stripped
        } else {
            url
        });
        at = start + end;
    }
    out.push_str(text.get(at..).unwrap_or_default());
    out
}

/// The image at `url`, with `token`; at most [`MAX_IMAGE`].
///
/// # Errors
///
/// `Forbidden` for an address off the uploads host (nothing is sent),
/// `Authentication`, `NotFound`, `Unreachable`, `Malformed` when it is
/// larger.
pub async fn fetch(
    endpoints: &Endpoints,
    token: &Token,
    url: &str,
) -> Result<Vec<u8>, LinearError> {
    let url = strip_signature(url);
    if !on_uploads_host(&url, &endpoints.uploads_host) {
        return Err(LinearError::Forbidden);
    }
    let answer = http::get(url, token.clone(), MAX_IMAGE).await?;
    match answer.status {
        200..=299 => Ok(answer.body),
        401 => Err(LinearError::Authentication),
        403 => Err(LinearError::Forbidden),
        404 => Err(LinearError::NotFound),
        status => Err(LinearError::Http { status }),
    }
}

#[cfg(test)]
mod tests {
    use super::{on_uploads_host, strip_signature, strip_signatures_in};

    #[test]
    fn a_signature_is_stripped_and_the_path_kept() {
        assert_eq!(
            strip_signature("https://uploads.linear.app/o/i/f.png?signature=abc&expires=1#x"),
            "https://uploads.linear.app/o/i/f.png"
        );
        assert_eq!(
            strip_signature("https://uploads.linear.app/a"),
            "https://uploads.linear.app/a"
        );
    }

    #[test]
    fn only_the_uploads_host_over_https_is_on_it() {
        let host = "uploads.linear.app";
        assert!(on_uploads_host("https://uploads.linear.app/o/f.png", host));
        assert!(!on_uploads_host("http://uploads.linear.app/o/f.png", host));
        assert!(!on_uploads_host(
            "https://uploads.linear.app.evil.com/f",
            host
        ));
        assert!(!on_uploads_host(
            "https://evil.com/uploads.linear.app/f",
            host
        ));
        assert!(!on_uploads_host("https://user@uploads.linear.app/f", host));
        assert!(!on_uploads_host(
            "https://:password@uploads.linear.app/f",
            host
        ));
        assert!(on_uploads_host(
            "http://127.0.0.1:4000/uploads/f",
            "127.0.0.1:4000"
        ));
        assert!(!on_uploads_host(
            "http://127.0.0.1:4001/uploads/f",
            "127.0.0.1:4000"
        ));
    }

    #[test]
    fn every_upload_in_markdown_loses_its_signature_and_others_keep_theirs() {
        let text = "See ![shot](https://uploads.linear.app/o/a.png?signature=s1) and \
                    <https://uploads.linear.app/o/b.png?sig=s2> but https://example.com/x?y=1.";
        let stripped = strip_signatures_in(text, "uploads.linear.app");
        assert!(
            !stripped.contains("s1") && !stripped.contains("s2"),
            "{stripped}"
        );
        assert!(stripped.contains("![shot](https://uploads.linear.app/o/a.png)"));
        assert!(stripped.contains("https://example.com/x?y=1."));
    }

    #[test]
    fn an_upload_with_an_uppercase_scheme_loses_its_signature_too() {
        let text = "é [a](HTTPS://uploads.linear.app/o/a.png?signature=s1) Https:/x";
        assert_eq!(
            strip_signatures_in(text, "uploads.linear.app"),
            "é [a](HTTPS://uploads.linear.app/o/a.png) Https:/x"
        );
    }
}
