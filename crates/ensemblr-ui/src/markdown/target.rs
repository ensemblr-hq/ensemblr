//! Where a link in an answer goes when it is clicked. An address with a
//! scheme goes to the system's URL handler as before; a file goes to the
//! app's own Open or preview. A bare path must never reach the URL handler:
//! it can't parse one, and macOS answers with error -50.

use std::path::PathBuf;

use gpui::{App, ClickEvent, MouseButton, SharedString, Window};
use percent_encoding::percent_decode_str;

/// What a link's address points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkTarget {
    /// An address with a scheme other than `file:` (`https:`, `mailto:`,
    /// an app's own), which the system's URL handler opens.
    Address,
    /// A file on this computer, by its absolute path.
    File(PathBuf),
    /// A path from a folder the click has to know, as written: relative,
    /// such as from the agent's working directory, or `~/`.
    Relative(PathBuf),
    /// Nothing to open, such as an anchor within the text.
    Unknown,
}

/// What `url`, a link's address as an answer wrote it, points at. A file's
/// path is percent-decoded and loses an anchor (`#L10`), a query, and a
/// line and column after it (`src/main.rs:42:7`), which no file opener
/// takes.
#[must_use]
pub fn link_target(url: &str) -> LinkTarget {
    let url = url.trim();
    if let Some(rest) = url
        .get(..FILE.len())
        .filter(|scheme| scheme.eq_ignore_ascii_case(FILE))
        .and_then(|_| url.get(FILE.len()..))
    {
        // `file:///path`, `file://localhost/path` or `file:/path`: no other
        // host is here.
        let rest = rest
            .strip_prefix("//")
            .map_or(rest, |host| host.strip_prefix("localhost").unwrap_or(host));
        return match path_of(rest) {
            Some(path) if path.starts_with('/') => LinkTarget::File(path.into()),
            _ => LinkTarget::Unknown,
        };
    }
    if has_scheme(url) {
        return LinkTarget::Address;
    }
    match path_of(url) {
        Some(path) if path.starts_with('/') => LinkTarget::File(path.into()),
        Some(path) => LinkTarget::Relative(path.into()),
        None => LinkTarget::Unknown,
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

/// The link handler of every `TextView` this crate draws inside another
/// view, where the app's own handler doesn't reach: it opens only a web
/// page or a mail address. Without one, gpui-base hands any link, a
/// `file://` script's or an `smb://` share's included, to the system's URL
/// handler.
pub fn open_address(url: &SharedString, event: &ClickEvent, _: &mut Window, cx: &mut App) {
    if opens_address(url, event) {
        cx.open_url(url);
    }
}

/// Whether [`open_address`] opens `url` on `event`.
fn opens_address(url: &str, event: &ClickEvent) -> bool {
    let url = url.trim();
    opens_link(event)
        && link_target(url) == LinkTarget::Address
        && OPENED.iter().any(|scheme| {
            url.get(..scheme.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
        })
}

/// The schemes [`open_address`] opens, lowercase.
const OPENED: [&str; 3] = ["https://", "http://", "mailto:"];

/// The scheme of a file address, lowercase.
const FILE: &str = "file:";

/// The file `link` names: before its anchor or query, percent-decoded,
/// without a line and column after it; `None` when nothing is left.
fn path_of(link: &str) -> Option<String> {
    let link = link.split(['#', '?']).next().unwrap_or_default();
    let decoded = percent_decode_str(link).decode_utf8_lossy();
    let path = without_line(&decoded);
    (!path.is_empty()).then(|| path.to_owned())
}

/// `path` without one or two `:digits` at its end: a line, and a column.
fn without_line(path: &str) -> &str {
    let once = before_number(path).unwrap_or(path);
    before_number(once).unwrap_or(once)
}

/// What comes before `path`'s last `:`, when only digits follow it.
fn before_number(path: &str) -> Option<&str> {
    let (before, after) = path.rsplit_once(':')?;
    (!after.is_empty() && after.bytes().all(|byte| byte.is_ascii_digit())).then_some(before)
}

/// Whether `url` starts with a URL scheme: a letter, then letters, digits,
/// `+`, `-` or `.`, then `:` and something other than a line number, which
/// would make `main.rs:42` a scheme.
fn has_scheme(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !rest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b':')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> LinkTarget {
        LinkTarget::File(PathBuf::from(path))
    }

    fn relative(path: &str) -> LinkTarget {
        LinkTarget::Relative(PathBuf::from(path))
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
        assert_eq!(link_target("file:/tmp/x"), file("/tmp/x"));
        assert_eq!(link_target("file:tmp/x"), LinkTarget::Unknown);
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
    fn a_relative_path_is_relative_and_an_anchor_alone_is_nothing() {
        assert_eq!(link_target("report.md"), relative("report.md"));
        assert_eq!(link_target("./out/report.md"), relative("./out/report.md"));
        assert_eq!(link_target("~/notes.md"), relative("~/notes.md"));
        for url in ["", "#install", "?x"] {
            assert_eq!(link_target(url), LinkTarget::Unknown, "{url}");
        }
    }

    #[test]
    fn a_files_anchor_query_line_and_column_are_dropped() {
        assert_eq!(link_target("src/main.rs#L42"), relative("src/main.rs"));
        assert_eq!(link_target("main.rs:42"), relative("main.rs"));
        assert_eq!(link_target("src/main.rs:42:7"), relative("src/main.rs"));
        assert_eq!(link_target("/w/src/lib.rs:9"), file("/w/src/lib.rs"));
        assert_eq!(link_target("file:///w/a.md#top"), file("/w/a.md"));
        assert_eq!(link_target("notes.md?raw"), relative("notes.md"));
    }

    #[test]
    fn a_nested_view_opens_an_address_and_never_a_file() {
        let key = ClickEvent::Keyboard(gpui::KeyboardClickEvent::default());
        assert!(opens_address("https://example.com", &key));
        assert!(opens_address("mailto:me@example.com", &key));
        for url in [
            "file:///Users/me/work/run.command",
            "file:/Users/me/work/run.command",
            "smb://elsewhere/share",
            "vscode://file/Users/me/x",
            "/Users/me/work/run.command",
            "run.desktop",
        ] {
            assert!(!opens_address(url, &key), "{url}");
        }
    }
}
