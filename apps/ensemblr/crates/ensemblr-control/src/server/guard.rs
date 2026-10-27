//! The checks before a request reaches its route: the `Host` it names, the
//! `Origin` a browser would send (MCP's DNS-rebinding rule), and the bearer
//! token. The server binds `127.0.0.1` only, so `[::1]` is never a Host.

use axum::http::{HeaderMap, header};

/// The names a request may give in `Host`, any case, any port.
const HOSTS: [&str; 2] = ["127.0.0.1", "localhost"];

/// The loopback names an `Origin` may carry.
const ORIGINS: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// Whether `Host` names this server: `127.0.0.1` or `localhost`, with or
/// without a port. No `Host` is refused.
pub(super) fn host(headers: &HeaderMap) -> bool {
    headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|host| named(host, &HOSTS))
}

/// Whether the `Origin`, when one is sent, is a loopback page.
pub(super) fn origin(headers: &HeaderMap) -> bool {
    let Some(value) = headers.get(header::ORIGIN) else {
        return true;
    };
    let Some((scheme, authority)) = value.to_str().ok().and_then(|text| text.split_once("://"))
    else {
        return false;
    };
    matches!(scheme, "http" | "https") && named(authority, &ORIGINS)
}

/// The token `Authorization: Bearer <token>` presents.
pub(super) fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then(|| token.trim())
}

/// Whether `authority`, less a `:<digits>` port, is one of `names`.
fn named(authority: &str, names: &[&str]) -> bool {
    let name = match authority.rsplit_once(':') {
        Some((name, port))
            if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            name
        }
        _ => authority,
    };
    names
        .iter()
        .any(|allowed| name.eq_ignore_ascii_case(allowed))
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, HeaderValue, header};

    use super::{bearer, host, origin};

    fn with(name: header::HeaderName, value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(name, HeaderValue::from_str(value).unwrap());
        headers
    }

    #[test]
    fn only_the_loopback_names_pass_the_host_guard() {
        for good in ["127.0.0.1:4000", "127.0.0.1", "localhost", "LOCALHOST:1"] {
            assert!(host(&with(header::HOST, good)), "{good}");
        }
        let bad = [
            "localhost.",
            "127.0.0.2",
            "127.1",
            "0.0.0.0",
            "[::1]",
            "[::1]:80",
            "user@localhost",
            "localhost.evil.com",
            "evil.com:80",
            "127.0.0.1:",
            "127.0.0.1:x",
        ];
        for bad in bad {
            assert!(!host(&with(header::HOST, bad)), "{bad}");
        }
        assert!(!host(&HeaderMap::new()));
    }

    #[test]
    fn an_origin_is_checked_only_when_sent() {
        assert!(origin(&HeaderMap::new()));
        for good in [
            "http://localhost:3000",
            "https://127.0.0.1",
            "http://[::1]:8",
        ] {
            assert!(origin(&with(header::ORIGIN, good)), "{good}");
        }
        for bad in [
            "null",
            "http://evil.com",
            "file://localhost",
            "http://localhost.evil",
        ] {
            assert!(!origin(&with(header::ORIGIN, bad)), "{bad}");
        }
    }

    #[test]
    fn the_token_is_the_bearer_credential() {
        let headers = with(header::AUTHORIZATION, "Bearer abc");
        assert_eq!(bearer(&headers), Some("abc"));
        assert_eq!(bearer(&with(header::AUTHORIZATION, "Basic abc")), None);
        assert_eq!(bearer(&HeaderMap::new()), None);
    }
}
