//! A picture on the web an answer links to: fetched by the daemon alone,
//! under the user's setting, into the Task's cache.

use std::io::Read as _;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::time::Duration;

use concierge_core::TaskId;
use concierge_protocol::{BlockReason, Media, MediaProblem};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::{Host, Url};

use super::Fetches;
use super::cache;
use super::cards::{self, KnownHost};

/// The most bytes a picture may hold: 10 MB.
pub(crate) const MAX_PICTURE: u64 = 10 * 1024 * 1024;

/// How long one fetch may take, redirects included.
const TIMEOUT: Duration = Duration::from_secs(20);

/// How many redirects a fetch follows.
const MAX_REDIRECTS: u32 = 5;

/// The `User-Agent` every fetch sends. It names no Machine and no Task.
const USER_AGENT: &str = "Concierge";

/// Who asked for a fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// An answer, under *Load images from the web*.
    ByAnswer {
        /// Whether the setting is on.
        load_from_web: bool,
        /// Whether the Task's own sandbox reaches the web: Full access.
        reaches_web: bool,
    },
    /// The user, with *Load image*: once, whatever the setting, `http`
    /// too.
    Once,
}

/// Whether `url` may be fetched as `asked`.
///
/// # Errors
///
/// Why not, as the placeholder says it.
pub(crate) fn allowed(url: &Url, asked: Asked) -> Result<(), BlockReason> {
    match asked {
        Asked::ByAnswer {
            load_from_web: false,
            ..
        } => Err(BlockReason::WebOff),
        Asked::ByAnswer {
            reaches_web: false, ..
        } => Err(BlockReason::OutsideReach),
        Asked::ByAnswer { .. } if url.scheme() != "https" => Err(BlockReason::NotHttps),
        Asked::ByAnswer { .. } | Asked::Once => Ok(()),
    }
}

/// What a fetch for one Task works with.
#[derive(Debug)]
pub(crate) struct Web<'a> {
    pub(crate) task: TaskId,
    /// The Task's cache.
    pub(crate) cache: PathBuf,
    pub(crate) fetcher: Fetcher,
    /// The hosts whose links show as cards.
    pub(crate) hosts: Vec<KnownHost>,
    pub(crate) fetches: &'a Fetches,
}

/// What `url` shows as, as `asked`: a card or a plain link for a `link`,
/// the cached picture otherwise.
pub(crate) async fn resolve(web: &Web<'_>, url: &Url, link: bool, asked: Asked) -> Media {
    if link {
        return cards::resolve(web, url, asked).await;
    }
    let name = host_of(url);
    if let Err(reason) = allowed(url, asked) {
        return Media::Blocked { name, reason };
    }
    picture(web, url, asked)
        .await
        .unwrap_or_else(|problem| Media::Blocked {
            name,
            reason: BlockReason::Failed(problem),
        })
}

/// The host a placeholder or a card names: `url`'s, without `www.`.
pub(crate) fn host_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(host).to_owned()
}

/// The picture at `url` from the Task's cache, fetched into it the first
/// time, or [`Media::Pending`] while another request fetches it.
///
/// # Errors
///
/// What went wrong with the fetch.
pub(crate) async fn picture(web: &Web<'_>, url: &Url, asked: Asked) -> Result<Media, MediaProblem> {
    let key = cache::key(url.as_str());
    let directory = web.cache.clone();
    let looked = (directory.clone(), key.clone());
    let cached = tokio::task::spawn_blocking(move || cache::picture(&looked.0, &looked.1))
        .await
        .ok()
        .flatten();
    if let Some(path) = cached {
        return Ok(Media::File { path });
    }
    let Some(_fetching) = web.fetches.start(web.task, url.as_str()) else {
        return Ok(Media::Pending);
    };
    let (fetcher, url) = (web.fetcher, url.clone());
    let https_only = asked != Asked::Once;
    tokio::task::spawn_blocking(move || {
        let got = fetcher.get(&url, "image/*", MAX_PICTURE, https_only)?;
        if !got
            .content_type
            .trim()
            .to_ascii_lowercase()
            .starts_with("image/")
        {
            return Err(MediaProblem::NotAnImage);
        }
        let extension = cache::extension(&got.content_type);
        cache::store(&directory, &key, extension, &got.bytes)
            .map(|path| Media::File { path })
            .map_err(|error| {
                tracing::warn!(%error, cache = %directory.display(), "couldn't cache a picture");
                MediaProblem::Unreachable
            })
    })
    .await
    .map_err(|_| MediaProblem::Unreachable)?
}

/// What a fetch got.
#[derive(Debug)]
pub(crate) struct Got {
    pub(crate) content_type: String,
    pub(crate) bytes: Vec<u8>,
}

/// How the daemon fetches: a fresh agent each time, so no cookie from an
/// earlier fetch goes out, and no referrer, which ureq never sends.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Fetcher {
    /// Whether to reach hosts directly rather than through the proxy the
    /// environment names, and to reach this computer and its network.
    /// Only tests, whose server is on loopback, set it.
    pub(crate) local: bool,
}

impl Fetcher {
    /// GETs `url`, blocking, and reads at most `limit` bytes of it. A
    /// longer body is [`MediaProblem::TooLarge`].
    ///
    /// # Errors
    ///
    /// A local address, a server that couldn't be reached or didn't answer
    /// 2xx, or a body over the limit.
    pub(crate) fn get(
        self,
        url: &Url,
        accept: &str,
        limit: u64,
        https_only: bool,
    ) -> Result<Got, MediaProblem> {
        self.read(url, accept, limit, https_only, false)
    }

    /// [`Fetcher::get`], cutting a body over `limit` there.
    pub(crate) fn get_start(
        self,
        url: &Url,
        accept: &str,
        limit: u64,
        https_only: bool,
    ) -> Result<Got, MediaProblem> {
        self.read(url, accept, limit, https_only, true)
    }

    fn read(
        self,
        url: &Url,
        accept: &str,
        limit: u64,
        https_only: bool,
        truncate: bool,
    ) -> Result<Got, MediaProblem> {
        let mut config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .https_only(https_only)
            // Redirects are followed below, one hop at a time, so every
            // address the fetch reaches is checked before it is asked.
            .max_redirects(0)
            .timeout_global(Some(TIMEOUT))
            .user_agent(USER_AGENT);
        if self.local {
            config = config.proxy(None);
        }
        // Every connection goes through a resolver that drops this
        // computer's and its network's addresses. Through a proxy the
        // proxy resolves, so each hop's host is also resolved and checked
        // here first.
        let agent = if self.local {
            ureq::Agent::new_with_config(config.build())
        } else {
            ureq::Agent::with_parts(
                config.build(),
                DefaultConnector::new(),
                PublicOnly::default(),
            )
        };
        let mut at = url.clone();
        let mut hops = 0;
        let response = loop {
            if !self.local && (is_local(&at) || !resolves_public(&at)) {
                return Err(MediaProblem::LocalAddress);
            }
            let response = agent
                .get(at.as_str())
                .header("Accept", accept)
                .call()
                .map_err(|_| MediaProblem::Unreachable)?;
            if !response.status().is_redirection() {
                break response;
            }
            let next = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .and_then(|location| at.join(location).ok());
            hops += 1;
            match next {
                Some(next)
                    if hops <= MAX_REDIRECTS && (!https_only || next.scheme() == "https") =>
                {
                    at = next;
                }
                _ => return Err(MediaProblem::Unreachable),
            }
        };
        if !response.status().is_success() {
            return Err(MediaProblem::Unreachable);
        }
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let content_type = header("content-type").unwrap_or_default();
        let declared = header("content-length").and_then(|length| length.parse::<u64>().ok());
        if !truncate && declared.is_some_and(|length| length > limit) {
            return Err(MediaProblem::TooLarge);
        }
        let mut bytes = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(limit.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|_| MediaProblem::Unreachable)?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
            if !truncate {
                return Err(MediaProblem::TooLarge);
            }
            bytes.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        }
        Ok(Got {
            content_type,
            bytes,
        })
    }
}

/// The system resolver, keeping only public addresses. A name that
/// resolves to nothing else isn't found. The proxy the environment names is
/// the user's own and resolves as it is: what it reaches is up to it.
#[derive(Debug, Default)]
struct PublicOnly(DefaultResolver);

impl Resolver for PublicOnly {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.0.resolve(uri, config, timeout)?;
        if config
            .proxy()
            .is_some_and(|proxy| uri.host() == Some(proxy.host()))
        {
            return Ok(found);
        }
        let mut kept = self.empty();
        for address in found.iter().filter(|address| !is_local_ip(address.ip())) {
            kept.push(*address);
        }
        if kept.is_empty() {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(kept)
    }
}

/// Whether every address `url`'s host resolves to is public; a host that
/// doesn't resolve isn't. Checked before each hop, so a fetch through a
/// proxy, which resolves for itself, reaches no local address either.
fn resolves_public(url: &Url) -> bool {
    use std::net::ToSocketAddrs as _;
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return false;
    };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    (host, port).to_socket_addrs().is_ok_and(|mut found| {
        let mut any = false;
        found.all(|address| {
            any = true;
            !is_local_ip(address.ip())
        }) && any
    })
}

/// Whether `address` is this computer's or its local network's.
pub(crate) fn is_local_ip(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_local_v4(address),
        IpAddr::V6(address) => is_local_v6(address),
    }
}

/// Whether `url` names this computer or its local network by name or
/// address, as written. What a name resolves to is checked when the fetch
/// connects ([`PublicOnly`]).
pub(crate) fn is_local(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(name)) => {
            let name = name.trim_end_matches('.').to_ascii_lowercase();
            let last = name.rsplit('.').next().unwrap_or_default();
            last == "localhost" || (last == "local" && name.contains('.'))
        }
        Some(Host::Ipv4(address)) => is_local_v4(address),
        Some(Host::Ipv6(address)) => is_local_v6(address),
        None => true,
    }
}

fn is_local_v4(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_broadcast()
        // 0.0.0.0/8, "this network".
        || first == 0
        // 100.64.0.0/10, carrier-grade NAT and tailnets.
        || (first == 100 && (64..128).contains(&second))
        // 198.18.0.0/15, benchmarking, which some networks route inside.
        || (first == 198 && (18..20).contains(&second))
}

fn is_local_v6(address: Ipv6Addr) -> bool {
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_local_v4(mapped);
    }
    let segments = address.segments();
    let embedded = |high: u16, low: u16| {
        let [a, b] = high.to_be_bytes();
        let [c, d] = low.to_be_bytes();
        Ipv4Addr::new(a, b, c, d)
    };
    // Forms that carry an IPv4 address lead to it: NAT64 (64:ff9b::/96),
    // 6to4 (2002::/16) and the old IPv4-compatible ::a.b.c.d.
    if segments[..6] == [0x64, 0xff9b, 0, 0, 0, 0] || segments[..6] == [0; 6] {
        return is_local_v4(embedded(segments[6], segments[7]));
    }
    if segments[0] == 0x2002 {
        return is_local_v4(embedded(segments[1], segments[2]));
    }
    let first = segments[0];
    address.is_loopback()
        || address.is_unspecified()
        // fc00::/7, unique local; fe80::/10, link local.
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
}

#[cfg(test)]
mod resolver_tests {
    use ureq::unversioned::transport::time::Duration;

    use ureq::Timeout;
    use ureq::config::Config;
    use ureq::http::Uri;
    use ureq::unversioned::resolver::Resolver as _;
    use ureq::unversioned::transport::NextTimeout;

    use super::PublicOnly;

    fn resolve(address: &str) -> Result<Vec<std::net::SocketAddr>, ureq::Error> {
        let uri: Uri = address.parse().expect("a URI");
        let timeout = NextTimeout {
            after: Duration::from_secs(5),
            reason: Timeout::Resolve,
            per_read: None,
            per_write: None,
        };
        PublicOnly::default()
            .resolve(&uri, &Config::default(), timeout)
            .map(|found| found.to_vec())
    }

    #[test]
    fn a_name_that_resolves_to_this_computer_reaches_nothing() {
        assert!(matches!(
            resolve("https://localhost/a.png"),
            Err(ureq::Error::HostNotFound)
        ));
        assert!(matches!(
            resolve("http://10.0.0.7/a.png"),
            Err(ureq::Error::HostNotFound)
        ));
    }

    #[test]
    fn each_hop_is_checked_before_it_is_asked_even_through_a_proxy() {
        let url = |text: &str| url::Url::parse(text).expect("a URL");
        assert!(!super::resolves_public(&url("https://localhost/a.png")));
        assert!(!super::resolves_public(&url("http://192.168.1.1/a.png")));
        assert!(!super::resolves_public(&url("http://[::1]/a.png")));
        assert!(super::resolves_public(&url("https://93.184.215.14/a.png")));
    }

    #[test]
    fn an_ipv4_address_carried_in_ipv6_is_checked_as_itself() {
        let local = |text: &str| super::is_local_ip(text.parse().expect("an address"));
        assert!(local("64:ff9b::10.0.0.1"));
        assert!(local("2002:c0a8:0101::1"));
        assert!(local("::127.0.0.1"));
        assert!(local("0.1.2.3"));
        assert!(local("198.18.0.5"));
        assert!(!local("64:ff9b::93.184.215.14"));
        assert!(!local("2606:4700::1111"));
    }

    #[test]
    fn a_public_address_resolves_as_it_is() {
        let found = resolve("https://93.184.215.14/a.png").expect("a public address");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].port(), 443);
    }
}
