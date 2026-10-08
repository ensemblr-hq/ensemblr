//! Which hosts a sandbox may reach through the daemon's proxy.

use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;

use serde::Deserialize;

/// Text that isn't a host name, a `*.` wildcard or an IP address.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{text}` isn't a host name, a `*.` wildcard or an IP address")]
pub struct InvalidHostPattern {
    /// The text as it was given.
    pub text: String,
}

/// One entry of a network allowlist.
///
/// A pattern is `example.com` (that host only), `*.example.com` (any
/// subdomain at any depth, but not `example.com` itself) or an IP address.
/// Matching ignores case, a trailing dot and the brackets around an IPv6
/// address.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub struct HostPattern {
    kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Kind {
    /// A host name, lowercase, without a trailing dot.
    Exact(String),
    /// The name after `*.`: matches every host below it.
    Subdomain(String),
    Ip(IpAddr),
}

impl HostPattern {
    /// Whether `host`, as it appears in a CONNECT target or a URL, is covered
    /// by this pattern.
    #[must_use]
    pub fn matches(&self, host: &str) -> bool {
        let host = normalize(host);
        match &self.kind {
            Kind::Exact(name) => host == *name,
            Kind::Subdomain(base) => is_below(&host, base),
            Kind::Ip(ip) => host
                .parse::<IpAddr>()
                .is_ok_and(|candidate| candidate == *ip),
        }
    }
}

impl FromStr for HostPattern {
    type Err = InvalidHostPattern;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidHostPattern {
            text: text.to_owned(),
        };
        let normalized = normalize(text);
        if let Ok(ip) = normalized.parse::<IpAddr>() {
            return Ok(Self { kind: Kind::Ip(ip) });
        }
        let kind = match normalized.strip_prefix("*.") {
            Some(base) if is_host_name(base) => Kind::Subdomain(base.to_owned()),
            None if is_host_name(&normalized) => Kind::Exact(normalized),
            _ => return Err(invalid()),
        };
        Ok(Self { kind })
    }
}

impl TryFrom<String> for HostPattern {
    type Error = InvalidHostPattern;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl fmt::Display for HostPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            Kind::Exact(name) => f.write_str(name),
            Kind::Subdomain(base) => write!(f, "*.{base}"),
            Kind::Ip(ip) => write!(f, "{ip}"),
        }
    }
}

/// The ports an allowlist reaches: HTTP and HTTPS.
pub(crate) const ALLOWLIST_PORTS: [u16; 2] = [80, 443];

/// What a sandbox may reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetworkPolicy {
    /// Every host on every port, loopback included.
    Open,
    /// Only the hosts some pattern matches, on ports 80 and 443.
    Allowlist(Vec<HostPattern>),
}

impl NetworkPolicy {
    /// Whether the sandbox may reach `host`.
    #[must_use]
    pub fn allows(&self, host: &str) -> bool {
        match self {
            Self::Open => true,
            Self::Allowlist(patterns) => patterns.iter().any(|pattern| pattern.matches(host)),
        }
    }

    /// Whether the sandbox may reach `port` on a host it may reach.
    #[must_use]
    pub fn allows_port(&self, port: u16) -> bool {
        match self {
            Self::Open => true,
            Self::Allowlist(_) => ALLOWLIST_PORTS.contains(&port),
        }
    }
}

/// Trims, lowercases, drops one trailing dot and the brackets around an IPv6
/// address.
fn normalize(text: &str) -> String {
    let lowered = text.trim().to_ascii_lowercase();
    let unbracketed = lowered
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(&lowered);
    unbracketed
        .strip_suffix('.')
        .unwrap_or(unbracketed)
        .to_owned()
}

/// Whether `host` is a name with at least one label before `base`.
fn is_below(host: &str, base: &str) -> bool {
    host.strip_suffix(base)
        .and_then(|prefix| prefix.strip_suffix('.'))
        .is_some_and(|labels| labels.split('.').all(|label| !label.is_empty()))
}

/// Whether `text` is dot-separated labels of letters, digits, `-` and `_`.
fn is_host_name(text: &str) -> bool {
    !text.is_empty()
        && text.split('.').all(|label| {
            !label.is_empty()
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> HostPattern {
        text.parse().expect("a valid pattern")
    }

    #[test]
    fn exact_pattern_matches_only_that_host() {
        let pattern = pattern("example.com");
        assert!(pattern.matches("example.com"));
        assert!(!pattern.matches("www.example.com"));
        assert!(!pattern.matches("example.org"));
        assert!(!pattern.matches("badexample.com"));
    }

    #[test]
    fn pattern_is_normalized() {
        assert_eq!(pattern("  Example.COM. ").to_string(), "example.com");
        assert_eq!(pattern("*.Example.com.").to_string(), "*.example.com");
        assert_eq!(pattern("[::1]").to_string(), "::1");
        assert_eq!(pattern("10.0.0.1").to_string(), "10.0.0.1");
    }

    #[test]
    fn host_matching_ignores_case_and_a_trailing_dot() {
        let pattern = pattern("example.com");
        assert!(pattern.matches("EXAMPLE.com"));
        assert!(pattern.matches("example.com."));
    }

    #[test]
    fn wildcard_matches_subdomains_at_any_depth() {
        let pattern = pattern("*.example.com");
        assert!(pattern.matches("api.example.com"));
        assert!(pattern.matches("a.b.c.example.com"));
        assert!(pattern.matches("API.Example.com."));
    }

    #[test]
    fn wildcard_does_not_match_the_apex() {
        let pattern = pattern("*.example.com");
        assert!(!pattern.matches("example.com"));
        assert!(!pattern.matches("badexample.com"));
        assert!(!pattern.matches(".example.com"));
        assert!(!pattern.matches("a..example.com"));
    }

    #[test]
    fn ip_literals_match_with_and_without_brackets() {
        let v4 = pattern("127.0.0.1");
        assert!(v4.matches("127.0.0.1"));
        assert!(!v4.matches("127.0.0.2"));

        let v6 = pattern("::1");
        assert!(v6.matches("::1"));
        assert!(v6.matches("[::1]"));
        assert!(!v6.matches("::2"));

        assert!(pattern("[2001:db8::1]").matches("2001:DB8:0::1"));
    }

    #[test]
    fn ip_pattern_does_not_match_a_host_name() {
        assert!(!pattern("127.0.0.1").matches("localhost"));
        assert!(!pattern("example.com").matches("93.184.216.34"));
    }

    #[test]
    fn invalid_patterns_are_rejected() {
        for text in [
            "",
            "   ",
            ".",
            "foo bar",
            "foo/bar",
            "example.com/path",
            "example.com:443",
            "[::1]:443",
            "*",
            "*.",
            "*.*.example.com",
            "foo.*.com",
            "*example.com",
            "ex*mple.com",
            "a..b",
            ".example.com",
            "*..example.com",
            "exämple.com",
            "http://example.com",
        ] {
            let error = text.parse::<HostPattern>().unwrap_err();
            assert_eq!(error.text, text, "error keeps the text it was given");
        }
    }

    #[test]
    fn error_message_names_the_text() {
        let error = "foo bar".parse::<HostPattern>().unwrap_err();
        assert_eq!(
            error.to_string(),
            "`foo bar` isn't a host name, a `*.` wildcard or an IP address"
        );
    }

    #[test]
    fn pattern_deserializes_from_a_string() {
        let patterns: Vec<HostPattern> =
            serde_json::from_str(r#"["example.com", "*.Example.org"]"#).unwrap();
        assert_eq!(
            patterns,
            vec![pattern("example.com"), pattern("*.example.org")]
        );
        assert!(serde_json::from_str::<HostPattern>(r#""not a host""#).is_err());
    }

    #[test]
    fn open_policy_allows_everything() {
        let policy = NetworkPolicy::Open;
        assert!(policy.allows("example.com"));
        assert!(policy.allows("127.0.0.1"));
        assert!(policy.allows("[::1]"));
    }

    #[test]
    fn allowlist_allows_only_matching_hosts() {
        let policy =
            NetworkPolicy::Allowlist(vec![pattern("example.com"), pattern("*.anthropic.com")]);
        assert!(policy.allows("example.com"));
        assert!(policy.allows("api.anthropic.com"));
        assert!(!policy.allows("anthropic.com"));
        assert!(!policy.allows("127.0.0.1"));
    }

    #[test]
    fn empty_allowlist_allows_nothing() {
        assert!(!NetworkPolicy::Allowlist(Vec::new()).allows("example.com"));
    }

    #[test]
    fn open_policy_allows_every_port() {
        for port in [1, 22, 80, 443, 3128, 8080, u16::MAX] {
            assert!(NetworkPolicy::Open.allows_port(port), "{port}");
        }
    }

    #[test]
    fn allowlist_allows_only_http_and_https_ports() {
        let policy = NetworkPolicy::Allowlist(vec![pattern("example.com")]);
        assert!(policy.allows_port(80));
        assert!(policy.allows_port(443));
        for port in [1, 22, 25, 8080, 8443, u16::MAX] {
            assert!(!policy.allows_port(port), "{port}");
        }
    }
}
