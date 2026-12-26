//! A link to a known video or page host, as a card: its title and
//! thumbnail from the host's oEmbed data or the page's Open Graph tags,
//! fetched under the same rules as a picture.

use concierge_protocol::{Media, MediaProblem};
use serde_json::Value;
use url::Url;

use super::cache::{self, Card};
use super::remote::{self, Asked, Fetcher, Web};

/// The most bytes of an oEmbed answer read.
const MAX_OEMBED: u64 = 256 * 1024;

/// The most bytes of a page read for its Open Graph tags, which sit in its
/// head.
const MAX_PAGE_START: u64 = 512 * 1024;

/// A host whose links show as cards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KnownHost {
    /// The domain; its subdomains count too.
    pub(crate) domain: String,
    /// Its oEmbed endpoint, or `None` to read the page's Open Graph tags.
    pub(crate) oembed: Option<String>,
}

impl KnownHost {
    fn new(domain: &str, oembed: Option<&str>) -> Self {
        Self {
            domain: domain.to_owned(),
            oembed: oembed.map(str::to_owned),
        }
    }

    fn covers(&self, url: &Url) -> bool {
        url.host_str().is_some_and(|host| {
            host == self.domain
                || host
                    .strip_suffix(&self.domain)
                    .is_some_and(|start| start.ends_with('.'))
        })
    }
}

/// The hosts whose links show as cards.
pub(crate) fn known_hosts() -> Vec<KnownHost> {
    let youtube = Some("https://www.youtube.com/oembed");
    let vimeo = Some("https://vimeo.com/api/oembed.json");
    vec![
        KnownHost::new("youtube.com", youtube),
        KnownHost::new("youtu.be", youtube),
        KnownHost::new("vimeo.com", vimeo),
        KnownHost::new("github.com", None),
        KnownHost::new("wikipedia.org", None),
    ]
}

/// What a link alone on its line shows as: a card for a known host whose
/// data the daemon may fetch and got, a plain link otherwise.
pub(crate) async fn resolve(web: &Web<'_>, url: &Url, asked: Asked) -> Media {
    let Some(host) = web.hosts.iter().find(|host| host.covers(url)).cloned() else {
        return Media::Link;
    };
    if remote::allowed(url, asked).is_err() {
        return Media::Link;
    }
    let key = cache::key(&format!("card:{url}"));
    let card = match cached(web, &key).await {
        Some(card) => card,
        None => match fetch(web, url, &host, asked, &key).await {
            Ok(Some(card)) => card,
            Ok(None) => return Media::Pending,
            Err(()) => return Media::Link,
        },
    };
    Media::LinkCard {
        title: card.title,
        thumbnail: card.thumbnail,
        host: remote::host_of(url),
        url: url.to_string(),
    }
}

async fn cached(web: &Web<'_>, key: &str) -> Option<Card> {
    let (directory, key) = (web.cache.clone(), key.to_owned());
    tokio::task::spawn_blocking(move || cache::card(&directory, &key))
        .await
        .ok()
        .flatten()
}

/// Fetches the card of `url`, or `Ok(None)` while another request fetches
/// it or its thumbnail. The card is cached unless its thumbnail couldn't be
/// reached, so a later look tries again.
async fn fetch(
    web: &Web<'_>,
    url: &Url,
    host: &KnownHost,
    asked: Asked,
    key: &str,
) -> Result<Option<Card>, ()> {
    let Some(_fetching) = web.fetches.start(web.task, &format!("card:{url}")) else {
        return Ok(None);
    };
    let (fetcher, page, host) = (web.fetcher, url.clone(), host.clone());
    let https_only = asked != Asked::Once;
    let (title, thumbnail) =
        tokio::task::spawn_blocking(move || card_data(fetcher, &page, &host, https_only))
            .await
            .map_err(|_| ())??;
    let mut unreached = false;
    let thumbnail = match thumbnail.and_then(|address| url.join(&address).ok()) {
        Some(address) if remote::allowed(&address, asked).is_ok() => {
            match remote::picture(web, &address, asked).await {
                Ok(Media::File { path }) => Some(path),
                Ok(Media::Pending) => return Ok(None),
                got => {
                    unreached = got == Err(MediaProblem::Unreachable);
                    None
                }
            }
        }
        _ => None,
    };
    let card = Card { title, thumbnail };
    if unreached {
        return Ok(Some(card));
    }
    let (directory, key, kept) = (web.cache.clone(), key.to_owned(), card.clone());
    let stored =
        tokio::task::spawn_blocking(move || cache::store_card(&directory, &key, &kept)).await;
    if !matches!(stored, Ok(Ok(()))) {
        tracing::warn!("couldn't cache a link card");
    }
    Ok(Some(card))
}

/// The title and thumbnail address of `page`, blocking: from its host's
/// oEmbed answer, or from its own Open Graph tags.
fn card_data(
    fetcher: Fetcher,
    page: &Url,
    host: &KnownHost,
    https_only: bool,
) -> Result<(String, Option<String>), ()> {
    let Some(endpoint) = &host.oembed else {
        let got = fetcher
            .get_start(page, "text/html", MAX_PAGE_START, https_only)
            .map_err(|_| ())?;
        return open_graph(&String::from_utf8_lossy(&got.bytes)).ok_or(());
    };
    let mut address = Url::parse(endpoint).map_err(|_| ())?;
    address
        .query_pairs_mut()
        .append_pair("format", "json")
        .append_pair("url", page.as_str());
    let got = fetcher
        .get(
            &address,
            "application/json",
            MAX_OEMBED,
            address.scheme() == "https",
        )
        .map_err(|_| ())?;
    oembed(&got.bytes).ok_or(())
}

/// The title and thumbnail address in an oEmbed answer.
fn oembed(bytes: &[u8]) -> Option<(String, Option<String>)> {
    let answer: Value = serde_json::from_slice(bytes).ok()?;
    let title = answer.get("title")?.as_str()?.trim();
    if title.is_empty() {
        return None;
    }
    let thumbnail = answer
        .get("thumbnail_url")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some((title.to_owned(), thumbnail))
}

/// The title and image a page's Open Graph tags name, or its `<title>`.
pub(crate) fn open_graph(html: &str) -> Option<(String, Option<String>)> {
    let mut title = None;
    let mut image = None;
    for tag in html.split("<meta").skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        let property = attribute(tag, "property").or_else(|| attribute(tag, "name"));
        match property.as_deref() {
            Some("og:title") if title.is_none() => title = attribute(tag, "content"),
            Some("og:image") if image.is_none() => image = attribute(tag, "content"),
            _ => {}
        }
    }
    let title = title.or_else(|| {
        let (_, after) = html.split_once("<title")?;
        let (_, after) = after.split_once('>')?;
        let (text, _) = after.split_once("</title>")?;
        Some(unescape(text.trim()))
    })?;
    (!title.trim().is_empty()).then(|| (title.trim().to_owned(), image))
}

/// The value of `name` in a tag's attributes, quoted either way.
fn attribute(tag: &str, name: &str) -> Option<String> {
    for quote in ['"', '\''] {
        let needle = format!("{name}={quote}");
        if let Some((_, after)) = tag.split_once(&needle) {
            let (value, _) = after.split_once(quote)?;
            return Some(unescape(value));
        }
    }
    None
}

/// The few entities titles carry.
fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
