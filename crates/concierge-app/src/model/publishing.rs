//! What the Task view says about Published copies (ADR 0095): the panel's
//! note, what each button is called, when a copy was published, and the
//! question before one is unpublished.

use concierge_client::PublishedCopy;

use crate::model::automations::relative;

/// What the Publish panel says about who can read a copy.
pub(crate) const NOTE: &str = "Anyone the Sync server allows can read a Published copy at its address. Turns you send later don't appear in it.";

/// Why the Publish button is off while this Machine has no Account.
pub(crate) const SIGN_IN_FIRST: &str = "Sign in to a Sync server in Settings to publish.";

/// What the Publish button's tooltip says while it can be used.
pub(crate) const TOOLTIP: &str = "Publish";

/// What the panel says where the copies would be, with none yet.
pub(crate) const NO_COPIES: &str = "This Task has no Published copies.";

/// The title of the question before a copy is unpublished.
pub(crate) const UNPUBLISH_TITLE: &str = "Unpublish this copy?";

/// What that question says follows.
pub(crate) const UNPUBLISH_NOTE: &str =
    "Its address stops working, and its files are deleted from the server.";

/// The label of the button that publishes: "Publish again" once the Task
/// has a copy, since that makes a new one at a new address.
pub(crate) const fn publish_label(copies: &[PublishedCopy]) -> &'static str {
    if copies.is_empty() {
        "Publish"
    } else {
        "Publish again"
    }
}

/// When `copy` was published, as a person says it next to `now` (both in
/// milliseconds since the Unix epoch).
pub(crate) fn published_line(copy: &PublishedCopy, now: u64) -> String {
    format!("Published {}", relative(copy.published, now))
}

/// What the panel says when a request arrives while another still runs.
pub(crate) const STILL_RUNNING: &str = "Wait for the request in progress to finish.";

/// Whether `url` is an `http` or `https` address, the only kind the panel
/// copies or opens.
pub(crate) fn is_web_address(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

/// The count on the Publish button: how many copies the Task has, or
/// `None` for none.
pub(crate) fn badge(copies: &[PublishedCopy]) -> Option<String> {
    (!copies.is_empty()).then(|| copies.len().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy(id: &str, published: u64) -> PublishedCopy {
        PublishedCopy {
            id: id.to_owned(),
            url: format!("https://sync.example.com/p/{id}"),
            published,
        }
    }

    #[test]
    fn publishing_again_is_named_once_a_copy_exists() {
        assert_eq!(publish_label(&[]), "Publish");
        assert_eq!(publish_label(&[copy("a", 0)]), "Publish again");
    }

    #[test]
    fn a_copy_says_how_long_ago_it_was_published() {
        let hour = 3_600_000;
        assert_eq!(
            published_line(&copy("a", 10 * hour), 12 * hour),
            "Published 2 h ago"
        );
        assert_eq!(
            published_line(&copy("a", 12 * hour - 10_000), 12 * hour),
            "Published just now"
        );
    }

    #[test]
    fn only_http_and_https_addresses_are_web_addresses() {
        assert!(is_web_address("https://sync.example.com/p/a"));
        assert!(is_web_address("HTTP://localhost:8470/p/a"));
        assert!(!is_web_address("file:///etc/passwd"));
        assert!(!is_web_address("javascript:alert(1)"));
        assert!(!is_web_address("sync.example.com/p/a"));
    }

    #[test]
    fn the_badge_counts_copies_and_hides_at_none() {
        assert_eq!(badge(&[]), None);
        assert_eq!(badge(&[copy("a", 0), copy("b", 1)]).as_deref(), Some("2"));
    }
}
