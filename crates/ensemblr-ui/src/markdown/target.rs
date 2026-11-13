//! Where a link in an answer goes when it is clicked. An address with a
//! scheme goes to the system's URL handler as before; a file on this
//! computer goes to the app's own Open. A bare path must never reach the
//! URL handler: it can't parse one, and macOS answers with error -50.

use std::path::PathBuf;

use gpui::{ClickEvent, MouseButton};
use percent_encoding::percent_decode_str;

/// What a link's address points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// An address with a scheme other than `file:` (`https:`, `mailto:`,
    /// an app's own), which the system's URL handler opens.
    Address,
    /// A file on this computer, by its absolute path.
    File(PathBuf),
    /// Neither, such as a path relative to a folder the click doesn't know.
    Unknown,
}

/// What `url`, a link's address as an answer wrote it, points at.
#[must_use]
pub fn link_target(url: &str) -> LinkTarget {
    let url = url.trim();
    if let Some(rest) = url
        .get(..FILE.len())
        .filter(|scheme| scheme.eq_ignore_ascii_case(FILE))
        .and_then(|_| url.get(FILE.len()..))
    {
        // `file:///path` or `file://localhost/path`: no other host is here.
        return absolute(rest.strip_prefix("localhost").unwrap_or(rest));
    }
    if url.starts_with('/') {
        return absolute(url);
    }
    if has_scheme(url) {
        LinkTarget::Address
    } else {
        LinkTarget::Unknown
    }
}

/// Whether `event` opens a link: as gpui-base's own default, a left or
/// middle click, a key, or a tap that isn't a long press.
#[must_use]
pub fn opens_link(event: &ClickEvent) -> bool {
    match event {
        ClickEvent::Mouse(click) => {
            matches!(click.up.button, MouseButton::Left | MouseButton::Middle)
        }
        ClickEvent::Keyboard(_) => true,
        ClickEvent::Touch(click) => !click.long_press,
    }
}

/// The scheme of a file address, lowercase.
const FILE: &str = "file://";

/// The file at `path`, percent-decoded, when it is absolute.
fn absolute(path: &str) -> LinkTarget {
    let decoded = percent_decode_str(path).decode_utf8_lossy();
    if decoded.starts_with('/') {
        LinkTarget::File(PathBuf::from(decoded.into_owned()))
    } else {
        LinkTarget::Unknown
    }
}

/// Whether `url` starts with a URL scheme: a letter, then letters, digits,
/// `+`, `-` or `.`, then `:`.
fn has_scheme(url: &str) -> bool {
    let Some((scheme, _)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> LinkTarget {
        LinkTarget::File(PathBuf::from(path))
    }

    #[test]
    fn an_absolute_path_with_spaces_is_a_file_not_an_address() {
        let path = "/Users/me/Library/Application Support/Concierge/scratch/a/report.md";
        assert_eq!(link_target(path), file(path));
    }

    #[test]
    fn a_percent_encoded_path_is_decoded() {
        assert_eq!(
            link_target("/Users/me/Application%20Support/report.md"),
            file("/Users/me/Application Support/report.md")
        );
    }

    #[test]
    fn a_file_url_is_its_path_on_this_computer() {
        assert_eq!(link_target("file:///tmp/a%20b.md"), file("/tmp/a b.md"));
        assert_eq!(link_target("FILE://localhost/tmp/x"), file("/tmp/x"));
        assert_eq!(link_target("file://elsewhere/tmp/x"), LinkTarget::Unknown);
    }

    #[test]
    fn web_mail_and_app_addresses_go_to_the_url_handler() {
        for url in [
            "https://example.com/a b",
            "http://x",
            "mailto:me@example.com",
            "vscode://file/x",
        ] {
            assert_eq!(link_target(url), LinkTarget::Address, "{url}");
        }
    }

    #[test]
    fn a_relative_path_is_unknown() {
        for url in ["report.md", "./out/report.md", "../x", "", "1x:y"] {
            assert_eq!(link_target(url), LinkTarget::Unknown, "{url}");
        }
    }
}
