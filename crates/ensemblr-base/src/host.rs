//! Which hosts a sandbox may reach: one entry of a network allowlist, and
//! what is worth knowing about an entry before the user saves it
//! (ADR 0017, ADR 0048).
//!
//! The daemon's proxy matches hosts with [`HostPattern`], and Settings
//! checks an entry with it as the user types, so the two always agree on
//! what an entry means.

use std::error::Error;
use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;

/// Text that isn't a host name, a `*.` wildcard or an IP address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidHostPattern {
    /// The text as it was given.
    pub text: String,
}

impl fmt::Display for InvalidHostPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` isn't a host name, a `*.` wildcard or an IP address",
            self.text
        )
    }
}

impl Error for InvalidHostPattern {}

/// One entry of a network allowlist.
///
/// A pattern is `example.com` (that host only), `*.example.com` (any
/// subdomain at any depth, but not `example.com` itself) or an IP address.
/// Matching ignores case, a trailing dot and the brackets around an IPv6
/// address.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

/// Something worth knowing about a [`HostPattern`] before saving it. None
/// of it makes the pattern invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAdvice {
    /// A `*.` wildcard covers the subdomains of `apex`, not `apex` itself.
    ApexNotCovered {
        /// The name after `*.`.
        apex: String,
    },
    /// A wildcard over a CDN or hosting service that serves anyone's
    /// sites: it reaches every one of them (ADR 0017).
    SharedService {
        /// The service's domain, such as `cloudfront.net`.
        service: String,
    },
    /// A wildcard over a whole top-level domain, such as `*.com`.
    TopLevelDomain {
        /// The top-level domain, without a dot.
        domain: String,
    },
}

impl fmt::Display for HostAdvice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ApexNotCovered { apex } => write!(
                f,
                "This covers the subdomains of {apex}, not {apex} itself. Add {apex} on its own \
                 if you need it too."
            ),
            Self::SharedService { service } => write!(
                f,
                "{service} hosts sites for anyone, so *.{service} lets Tasks reach every one of \
                 them, a stranger's included. List the exact host instead."
            ),
            Self::TopLevelDomain { domain } => write!(
                f,
                "*.{domain} covers every site under .{domain}. List the hosts you need instead."
            ),
        }
    }
}

/// Domains of CDNs and hosting services that serve anyone's sites. A
/// wildcard over one of them reaches far more than the site the user had in
/// mind.
pub const SHARED_SERVICES: [&str; 33] = [
    "akamaihd.net",
    "akamaized.net",
    "amazonaws.com",
    "appspot.com",
    "azureedge.net",
    "azurefd.net",
    "azurewebsites.net",
    "b-cdn.net",
    "blob.core.windows.net",
    "cdn77.org",
    "cloudflare.net",
    "cloudfront.net",
    "edgekey.net",
    "edgesuite.net",
    "fastly.net",
    "fastlylb.net",
    "firebaseapp.com",
    "fly.dev",
    "github.io",
    "githubusercontent.com",
    "googleapis.com",
    "googleusercontent.com",
    "herokuapp.com",
    "netlify.app",
    "ngrok-free.app",
    "ngrok.io",
    "onrender.com",
    "pages.dev",
    "r2.dev",
    "run.app",
    "vercel.app",
    "web.app",
    "workers.dev",
];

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

    /// Whether every host `other` matches, this pattern matches too, so
    /// listing `other` beside it adds nothing.
    #[must_use]
    pub fn covers(&self, other: &Self) -> bool {
        match (&self.kind, &other.kind) {
            (Kind::Subdomain(base), Kind::Exact(name)) => is_below(name, base),
            (Kind::Subdomain(base), Kind::Subdomain(below)) => {
                below == base || is_below(below, base)
            }
            _ => self == other,
        }
    }

    /// Whether it is a `*.` wildcard.
    #[must_use]
    pub const fn is_wildcard(&self) -> bool {
        matches!(self.kind, Kind::Subdomain(_))
    }

    /// What is worth knowing about it before saving it, most important
    /// first. Empty for a host name or an address. A wildcard warns about a
    /// shared service it names or reaches from above, such as
    /// `*.core.windows.net` for `blob.core.windows.net`.
    #[must_use]
    pub fn advice(&self) -> Vec<HostAdvice> {
        let Kind::Subdomain(base) = &self.kind else {
            return Vec::new();
        };
        if !base.contains('.') {
            return vec![HostAdvice::TopLevelDomain {
                domain: base.clone(),
            }];
        }
        let mut advice = Vec::new();
        if let Some(service) = SHARED_SERVICES
            .into_iter()
            .find(|service| *service == base || is_below(service, base))
        {
            advice.push(HostAdvice::SharedService {
                service: service.to_owned(),
            });
        }
        advice.push(HostAdvice::ApexNotCovered { apex: base.clone() });
        advice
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
    fn a_wildcard_covers_its_subdomains_and_narrower_wildcards_but_not_its_apex() {
        let wildcard = pattern("*.github.com");
        assert!(wildcard.covers(&pattern("api.github.com")));
        assert!(wildcard.covers(&pattern("*.api.github.com")));
        assert!(wildcard.covers(&pattern("*.GitHub.com")));
        assert!(!wildcard.covers(&pattern("github.com")));
        assert!(!wildcard.covers(&pattern("*.com")));
        assert!(!wildcard.covers(&pattern("notgithub.com")));
    }

    #[test]
    fn a_host_or_address_covers_only_itself() {
        assert!(pattern("github.com").covers(&pattern("GitHub.com.")));
        assert!(!pattern("github.com").covers(&pattern("api.github.com")));
        assert!(!pattern("github.com").covers(&pattern("*.github.com")));
        assert!(pattern("[::1]").covers(&pattern("::1")));
        assert!(!pattern("127.0.0.1").covers(&pattern("localhost")));
    }

    #[test]
    fn a_host_name_or_an_address_needs_no_advice() {
        assert_eq!(pattern("mcp.linear.app").advice(), Vec::<HostAdvice>::new());
        assert_eq!(pattern("cloudfront.net").advice(), Vec::<HostAdvice>::new());
        assert_eq!(pattern("127.0.0.1").advice(), Vec::<HostAdvice>::new());
        assert!(!pattern("mcp.linear.app").is_wildcard());
    }

    #[test]
    fn a_wildcard_says_its_apex_needs_its_own_entry() {
        let pattern = pattern("*.example.com");

        assert!(pattern.is_wildcard());
        assert_eq!(
            pattern.advice(),
            [HostAdvice::ApexNotCovered {
                apex: "example.com".to_owned()
            }]
        );
        assert_eq!(
            pattern.advice()[0].to_string(),
            "This covers the subdomains of example.com, not example.com itself. Add example.com \
             on its own if you need it too."
        );
    }

    #[test]
    fn a_wildcard_over_a_shared_cdn_is_warned_about_first() {
        let advice = pattern("*.CloudFront.net").advice();

        assert_eq!(
            advice[0],
            HostAdvice::SharedService {
                service: "cloudfront.net".to_owned()
            }
        );
        assert!(matches!(advice[1], HostAdvice::ApexNotCovered { .. }));
        assert!(advice[0].to_string().contains("*.cloudfront.net"));
        assert_eq!(pattern("*.d111111abcdef8.cloudfront.net").advice().len(), 1);
    }

    #[test]
    fn a_wildcard_above_a_shared_service_warns_about_the_service() {
        assert_eq!(
            pattern("*.core.windows.net").advice()[0],
            HostAdvice::SharedService {
                service: "blob.core.windows.net".to_owned()
            }
        );
    }

    #[test]
    fn a_wildcard_over_a_top_level_domain_is_warned_about() {
        assert_eq!(
            pattern("*.com").advice(),
            [HostAdvice::TopLevelDomain {
                domain: "com".to_owned()
            }]
        );
        assert_eq!(
            pattern("*.io").advice()[0].to_string(),
            "*.io covers every site under .io. List the hosts you need instead."
        );
    }

    #[test]
    fn the_shared_services_are_valid_names_in_order() {
        for service in SHARED_SERVICES {
            assert!(is_host_name(service), "{service}");
        }
        assert!(SHARED_SERVICES.is_sorted());
    }
}
