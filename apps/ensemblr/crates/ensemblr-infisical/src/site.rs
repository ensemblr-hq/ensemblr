//! An instance's address, normalized: scheme and host lowercased, no
//! trailing slash, no credentials, query or fragment, and `http://` only on
//! loopback (a LAN instance over plain HTTP would carry the client secret in
//! the clear).

use url::{Host, Url};

use crate::Error;

/// Infisical's US cloud.
pub const US_CLOUD: &str = "https://app.infisical.com";
/// Infisical's EU cloud.
pub const EU_CLOUD: &str = "https://eu.infisical.com";

/// `site` as the one form it is kept, compared and reached in: `Url`
/// lowercases the scheme and the host and drops a default port, and a
/// trailing slash and `/api` path go.
///
/// # Errors
///
/// [`Error::InsecureUrl`] when it isn't a URL Ensemblr reaches.
pub fn normalize(site: &str) -> Result<String, Error> {
    let url = Url::parse(site.trim()).map_err(|_| Error::InsecureUrl)?;
    let loopback = match url.host() {
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        Some(Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        None => return Err(Error::InsecureUrl),
    };
    let secure = match url.scheme() {
        "https" => true,
        "http" => loopback,
        _ => false,
    };
    let bare = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    if !secure || !bare {
        return Err(Error::InsecureUrl);
    }
    let mut text = url.as_str().trim_end_matches('/').to_owned();
    if url.path().trim_end_matches('/').ends_with("/api") {
        text.truncate(text.len() - "/api".len());
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::{Error, normalize};

    #[test]
    fn an_instance_is_kept_in_one_form() {
        assert_eq!(
            normalize(" HTTPS://App.Infisical.com/ ").unwrap(),
            "https://app.infisical.com"
        );
        assert_eq!(
            normalize("https://secrets.example.com:443/infisical/").unwrap(),
            "https://secrets.example.com/infisical"
        );
        assert_eq!(
            normalize("https://eu.infisical.com/api").unwrap(),
            "https://eu.infisical.com"
        );
        assert_eq!(
            normalize("http://127.0.0.1:8080").unwrap(),
            "http://127.0.0.1:8080"
        );
        assert_eq!(normalize("http://[::1]:9/").unwrap(), "http://[::1]:9");
        assert_eq!(normalize("https://api/").unwrap(), "https://api");
        assert_eq!(normalize("https://api/api").unwrap(), "https://api");
        assert_eq!(
            normalize("http://LOCALHOST:3000").unwrap(),
            "http://localhost:3000"
        );
    }

    #[test]
    fn plain_http_off_loopback_and_odd_addresses_are_refused() {
        for site in [
            "http://secrets.example.com",
            "http://10.0.0.5:8080",
            "ftp://app.infisical.com",
            "https://user:pass@app.infisical.com",
            "https://app.infisical.com/?redirect=x",
            "https://app.infisical.com/#x",
            "app.infisical.com",
            "",
        ] {
            assert_eq!(normalize(site), Err(Error::InsecureUrl), "{site}");
        }
    }
}
