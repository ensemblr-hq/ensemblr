//! Which hosts a sandbox may reach through the daemon's proxy.

pub use concierge_core::{HostPattern, InvalidHostPattern};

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

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> HostPattern {
        text.parse().expect("a valid pattern")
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
