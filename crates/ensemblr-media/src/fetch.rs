//! How a daemon fetches from the web: a fresh agent each time, so no
//! cookie from an earlier fetch goes out, no referrer, which ureq never
//! sends, one redirect at a time with each hop checked public before it is
//! asked, and every connection through a resolver that drops this
//! computer's and its network's addresses.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::Url;

use crate::Problem;
use crate::address::{is_local, is_local_ip, resolves_public};
use crate::cache;

/// The most bytes a picture may hold: 10 MB.
pub const MAX_PICTURE: u64 = 10 * 1024 * 1024;

/// How long one fetch may take, redirects included.
const TIMEOUT: Duration = Duration::from_secs(20);

/// How many redirects a fetch follows.
const MAX_REDIRECTS: u32 = 5;

/// What a fetch got.
#[derive(Debug)]
pub struct Got {
    /// The `Content-Type` the server sent.
    pub content_type: String,
    /// The body, at most the limit asked for.
    pub bytes: Vec<u8>,
}

/// How a daemon fetches.
#[derive(Debug, Clone, Copy)]
pub struct Fetcher {
    /// The `User-Agent` every fetch sends: the app's name, and nothing
    /// that names a Machine or a chat.
    user_agent: &'static str,
    /// Whether to reach hosts directly rather than through the proxy the
    /// environment names, and to reach this computer and its network.
    /// Only tests, whose server is on loopback, set it.
    local: bool,
}

impl Fetcher {
    /// A fetcher that sends `user_agent`.
    #[must_use]
    pub const fn new(user_agent: &'static str) -> Self {
        Self {
            user_agent,
            local: false,
        }
    }

    /// The same, reaching this computer and not through a proxy: for a
    /// test whose server is on loopback.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub const fn reaching_local(self) -> Self {
        Self {
            local: true,
            ..self
        }
    }

    /// GETs `url`, blocking, and reads at most `limit` bytes of it. A
    /// longer body is [`Problem::TooLarge`].
    ///
    /// # Errors
    ///
    /// A local address, a server that couldn't be reached or didn't answer
    /// 2xx, or a body over the limit.
    pub fn get(
        self,
        url: &Url,
        accept: &str,
        limit: u64,
        https_only: bool,
    ) -> Result<Got, Problem> {
        self.read(url, accept, limit, https_only, false)
    }

    /// [`Fetcher::get`], cutting a body over `limit` there.
    ///
    /// # Errors
    ///
    /// As [`Fetcher::get`], but never [`Problem::TooLarge`].
    pub fn get_start(
        self,
        url: &Url,
        accept: &str,
        limit: u64,
        https_only: bool,
    ) -> Result<Got, Problem> {
        self.read(url, accept, limit, https_only, true)
    }

    /// The picture at `url`, blocking: fetched, checked to be an image of
    /// at most [`MAX_PICTURE`], and kept in `directory`.
    ///
    /// # Errors
    ///
    /// What went wrong with the fetch, or [`Problem::NotAnImage`]; a cache
    /// that can't be written is [`Problem::Unreachable`], logged.
    pub fn picture(
        self,
        url: &Url,
        directory: &Path,
        https_only: bool,
    ) -> Result<PathBuf, Problem> {
        let got = self.get(url, "image/*", MAX_PICTURE, https_only)?;
        if !got
            .content_type
            .trim()
            .to_ascii_lowercase()
            .starts_with("image/")
        {
            return Err(Problem::NotAnImage);
        }
        let extension = cache::extension(&got.content_type);
        cache::store(directory, &cache::key(url.as_str()), extension, &got.bytes).map_err(|error| {
            tracing::warn!(%error, cache = %directory.display(), "couldn't cache a picture");
            Problem::Unreachable
        })
    }

    fn agent(self, https_only: bool) -> ureq::Agent {
        let mut config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .https_only(https_only)
            // Redirects are followed by `read`, one hop at a time, so every
            // address the fetch reaches is checked before it is asked.
            .max_redirects(0)
            .timeout_global(Some(TIMEOUT))
            .user_agent(self.user_agent);
        if self.local {
            config = config.proxy(None);
            return ureq::Agent::new_with_config(config.build());
        }
        // Every connection goes through a resolver that drops this
        // computer's and its network's addresses. Through a proxy the
        // proxy resolves, so each hop's host is also resolved and checked
        // first.
        ureq::Agent::with_parts(
            config.build(),
            DefaultConnector::new(),
            PublicOnly::default(),
        )
    }

    fn read(
        self,
        url: &Url,
        accept: &str,
        limit: u64,
        https_only: bool,
        truncate: bool,
    ) -> Result<Got, Problem> {
        let agent = self.agent(https_only);
        let mut at = url.clone();
        let mut hops = 0;
        let response = loop {
            if !self.local && (is_local(&at) || !resolves_public(&at)) {
                return Err(Problem::LocalAddress);
            }
            let response = agent
                .get(at.as_str())
                .header("Accept", accept)
                .call()
                .map_err(|_| Problem::Unreachable)?;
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
                _ => return Err(Problem::Unreachable),
            }
        };
        if !response.status().is_success() {
            return Err(Problem::Unreachable);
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
            return Err(Problem::TooLarge);
        }
        let mut bytes = Vec::new();
        response
            .into_body()
            .into_reader()
            .take(limit.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|_| Problem::Unreachable)?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > limit {
            if !truncate {
                return Err(Problem::TooLarge);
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

#[cfg(test)]
mod tests {
    use ureq::Timeout;
    use ureq::config::Config;
    use ureq::http::Uri;
    use ureq::unversioned::resolver::Resolver as _;
    use ureq::unversioned::transport::NextTimeout;
    use ureq::unversioned::transport::time::Duration;
    use url::Url;

    use super::{Fetcher, PublicOnly};
    use crate::Problem;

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
    fn a_public_address_resolves_as_it_is() {
        let found = resolve("https://93.184.215.14/a.png").expect("a public address");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].port(), 443);
    }

    #[test]
    fn a_fetch_of_this_computer_is_refused_before_it_is_asked() {
        let fetcher = Fetcher::new("test");
        for local in ["http://127.0.0.1:9/a.png", "https://localhost/a.png"] {
            let url = Url::parse(local).expect("a URL");
            assert_eq!(
                fetcher.get(&url, "image/*", 10, false).map(|_| ()),
                Err(Problem::LocalAddress),
                "{local}"
            );
        }
    }
}
