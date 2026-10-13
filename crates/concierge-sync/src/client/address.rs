//! A Sync server's address, as a person types it into Settings.

use std::error::Error;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

/// Where a Sync server answers: `https://` and a host, with a port when it
/// isn't 443. `http://` is taken only for a host on this computer's
/// loopback, for a server on this computer and for tests; anywhere else the
/// token would cross the network in the clear.
///
/// The address is kept in one normal form: the scheme and host in
/// lowercase, the default port dropped and no trailing `/`, such as
/// `https://sync.example.com` or `http://127.0.0.1:8470`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerAddress {
    /// The normal form, which every path is appended to.
    base: String,
    /// Whether it is `https://`.
    secure: bool,
}

impl ServerAddress {
    /// Reads an address a person typed: surrounding whitespace and one
    /// trailing `/` are dropped.
    ///
    /// # Errors
    ///
    /// [`InvalidServerAddress`] when it isn't `https://` and a host, is
    /// `http://` for a host off this computer, has a path, query, fragment
    /// or user name, or a port that isn't one.
    pub fn parse(address: &str) -> Result<Self, InvalidServerAddress> {
        let typed = address.trim();
        let invalid = |reason| InvalidServerAddress {
            address: typed.to_owned(),
            reason,
        };
        if typed.is_empty() {
            return Err(invalid(Reason::Blank));
        }
        let (secure, rest) = scheme(typed).ok_or_else(|| invalid(Reason::Scheme))?;
        let rest = rest.strip_suffix('/').unwrap_or(rest);
        if rest.contains(['/', '?', '#']) {
            return Err(invalid(Reason::Path));
        }
        if rest.contains('@') {
            return Err(invalid(Reason::UserName));
        }
        let (host, port) = split_port(rest).ok_or_else(|| invalid(Reason::Port))?;
        let host = Host::parse(host).ok_or_else(|| invalid(Reason::Host))?;
        if !secure && !host.is_loopback() {
            return Err(invalid(Reason::PlainHttp));
        }
        let default_port = if secure { 443 } else { 80 };
        let scheme = if secure { "https" } else { "http" };
        let base = match port {
            Some(port) if port != default_port => format!("{scheme}://{}:{port}", host.text),
            _ => format!("{scheme}://{}", host.text),
        };
        Ok(Self { base, secure })
    }

    /// The address in its normal form.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.base
    }

    /// The URL of `path`, which starts with `/`.
    #[must_use]
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    /// The WebSocket URL of `path`: `wss://` for `https://`, `ws://` for
    /// `http://`.
    #[must_use]
    pub fn socket_url(&self, path: &str) -> String {
        let scheme = if self.secure { "wss" } else { "ws" };
        let authority = self
            .base
            .split_once("://")
            .map_or(self.base.as_str(), |(_, authority)| authority);
        format!("{scheme}://{authority}{path}")
    }
}

impl fmt::Display for ServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.base)
    }
}

/// Whether `address` is `https://` or `http://`, and what follows it.
fn scheme(address: &str) -> Option<(bool, &str)> {
    let (scheme, rest) = address.split_once("://")?;
    if scheme.eq_ignore_ascii_case("https") {
        Some((true, rest))
    } else if scheme.eq_ignore_ascii_case("http") {
        Some((false, rest))
    } else {
        None
    }
}

/// `authority` split into its host and its port, if it names one. `None`
/// when the port isn't a number from 1 to 65535.
fn split_port(authority: &str) -> Option<(&str, Option<u16>)> {
    let (host, port) = match authority.rsplit_once(':') {
        // A bracketed IPv6 address has colons of its own: the last one is
        // a port's only after the closing bracket.
        Some((host, port))
            if !port.contains(']') && (!host.starts_with('[') || host.ends_with(']')) =>
        {
            (host, port)
        }
        _ => return Some((authority, None)),
    };
    let port: u16 = port.parse().ok()?;
    (port != 0).then_some((host, Some(port)))
}

/// A host in an address, in lowercase.
struct Host {
    text: String,
    kind: HostKind,
}

enum HostKind {
    Name,
    V4(Ipv4Addr),
    V6(Ipv6Addr),
}

impl Host {
    /// Reads a host name, an IPv4 address or a bracketed IPv6 address.
    fn parse(host: &str) -> Option<Self> {
        let text = host.to_ascii_lowercase();
        if let Some(inner) = text.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
            let address: Ipv6Addr = inner.parse().ok()?;
            return Some(Self {
                text: format!("[{address}]"),
                kind: HostKind::V6(address),
            });
        }
        if let Ok(address) = text.parse::<Ipv4Addr>() {
            return Some(Self {
                text,
                kind: HostKind::V4(address),
            });
        }
        let name = text.strip_suffix('.').unwrap_or(&text);
        let labels_ok = !name.is_empty()
            && name.len() <= 253
            && name.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            });
        labels_ok.then(|| Self {
            text: name.to_owned(),
            kind: HostKind::Name,
        })
    }

    /// Whether the host is this computer: `localhost`, `127.0.0.0/8` or
    /// `::1`.
    fn is_loopback(&self) -> bool {
        match &self.kind {
            HostKind::Name => self.text == "localhost",
            HostKind::V4(address) => address.is_loopback(),
            HostKind::V6(address) => address.is_loopback(),
        }
    }
}

/// Text that can't be a Sync server's address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidServerAddress {
    address: String,
    reason: Reason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reason {
    Blank,
    Scheme,
    PlainHttp,
    Path,
    UserName,
    Port,
    Host,
}

impl fmt::Display for InvalidServerAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self.reason {
            Reason::Blank => return f.write_str("a Sync server's address can't be blank"),
            Reason::Scheme => "it starts with https://",
            Reason::PlainHttp => {
                "http:// is only for a Sync server on this computer; use https:// for any other"
            }
            Reason::Path => "it is https:// and a host, with no path, query or fragment",
            Reason::UserName => "it has no user name or password in it",
            Reason::Port => "its port is a number from 1 to 65535",
            Reason::Host => "its host isn't a host name or an IP address",
        };
        write!(
            f,
            "\"{}\" isn't a Sync server's address: {reason}",
            self.address
        )
    }
}

impl Error for InvalidServerAddress {}

#[cfg(test)]
mod tests {
    use super::ServerAddress;

    fn normal(address: &str) -> String {
        ServerAddress::parse(address).unwrap().as_str().to_owned()
    }

    fn refused(address: &str) -> String {
        ServerAddress::parse(address).unwrap_err().to_string()
    }

    #[test]
    fn an_https_address_is_kept_in_its_normal_form() {
        assert_eq!(
            normal("  HTTPS://Sync.Example.com/ "),
            "https://sync.example.com"
        );
        assert_eq!(
            normal("https://sync.example.com:443"),
            "https://sync.example.com"
        );
        assert_eq!(
            normal("https://sync.example.com:8443"),
            "https://sync.example.com:8443"
        );
        assert_eq!(normal("https://203.0.113.9"), "https://203.0.113.9");
        assert_eq!(
            normal("https://[2001:DB8::1]:9000"),
            "https://[2001:db8::1]:9000"
        );
    }

    #[test]
    fn plain_http_is_taken_only_on_this_computer() {
        assert_eq!(normal("http://localhost:8470/"), "http://localhost:8470");
        assert_eq!(normal("http://127.0.0.5:8470"), "http://127.0.0.5:8470");
        assert_eq!(normal("http://[::1]:8470"), "http://[::1]:8470");
        assert_eq!(normal("http://127.0.0.1:80"), "http://127.0.0.1");
        for address in [
            "http://sync.example.com",
            "http://192.168.1.4:8470",
            "http://localhost.example.com",
        ] {
            assert!(refused(address).contains("only for a Sync server on this computer"));
        }
    }

    #[test]
    fn a_path_query_or_fragment_is_refused() {
        for address in [
            "https://sync.example.com/v1",
            "https://sync.example.com//",
            "https://sync.example.com?x=1",
            "https://sync.example.com/#top",
        ] {
            assert!(refused(address).contains("no path"), "{address}");
        }
    }

    #[test]
    fn what_isnt_an_address_is_refused_with_the_reason() {
        assert!(refused("   ").contains("can't be blank"));
        assert!(refused("sync.example.com").contains("starts with https://"));
        assert!(refused("ftp://sync.example.com").contains("starts with https://"));
        assert!(refused("https://ada:pw@sync.example.com").contains("no user name"));
        assert!(refused("https://sync.example.com:0").contains("port"));
        assert!(refused("https://sync.example.com:99999").contains("port"));
        assert!(refused("https://").contains("host"));
        assert!(refused("https://sync example.com").contains("host"));
        assert!(refused("https://[nonsense]").contains("host"));
    }

    #[test]
    fn the_push_socket_uses_the_matching_websocket_scheme() {
        let secure = ServerAddress::parse("https://sync.example.com").unwrap();
        assert_eq!(
            secure.socket_url("/v1/push"),
            "wss://sync.example.com/v1/push"
        );
        let local = ServerAddress::parse("http://127.0.0.1:8470").unwrap();
        assert_eq!(local.socket_url("/v1/push"), "ws://127.0.0.1:8470/v1/push");
        assert_eq!(local.url("/v1/server"), "http://127.0.0.1:8470/v1/server");
    }
}
