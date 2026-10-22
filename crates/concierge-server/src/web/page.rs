//! The HTML the server's web pages are made of (ADR 0094): a Published
//! copy's page, the sign-in in front of it, and the page that says why
//! there is nothing to show. Every page is one document with its styles
//! inline and no JavaScript, and everything that came from a Task or a
//! visitor is escaped.
//!
//! These are pure functions of what they are given. The routes in
//! `crate::web` read the copy, its files and the visitor's session, and
//! send what these return with [`CONTENT_SECURITY_POLICY`].

use concierge_sync::wire::PublishedCopy;

/// The Content-Security-Policy every page goes out with: no script, no
/// frame, images only from the server, forms only to it.
pub(crate) const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; img-src 'self'; \
    style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

/// A Published copy as its page shows it.
#[derive(Debug)]
pub(crate) struct CopyPage<'a> {
    /// The copy's id, which its file links carry: `/p/{id}/files/{n}`.
    pub(crate) id: &'a str,
    /// When it was published, in milliseconds since the Unix epoch.
    pub(crate) published: i64,
    /// The document the daemon sent.
    pub(crate) copy: &'a PublishedCopy,
    /// What the page can show of each of `copy.files`, by the same place.
    pub(crate) previews: &'a [Preview],
}

/// What a copy's page can show of one of its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Preview {
    /// A picture the browser draws, shown as a tile from its file link.
    Picture,
    /// A text file, shown as a card with these first lines.
    Text(String),
    /// Anything else, shown as a card with its type and size.
    Other,
    /// A file the server doesn't hold: over its limit, so the page lists
    /// it without a link.
    Missing,
}

/// The page of a Published copy.
pub(crate) fn copy_page(page: &CopyPage<'_>) -> String {
    message_page(
        page.copy.title.as_deref().unwrap_or("Published copy"),
        "This copy can't be shown yet.",
    )
}

/// The page that asks a visitor for their email address, before a copy
/// that only this server's Accounts may open. It posts `email` to
/// `/p/{id}/code`. `notice` is why it is asked again, if it is.
pub(crate) fn sign_in_page(id: &str, notice: Option<&str>) -> String {
    let _ = (id, notice);
    message_page("Sign in", "Sign in to read this copy.")
}

/// The page that asks for the code mailed to `email`. It posts `email`
/// and `code` to `/p/{id}/sign-in`. `notice` is why it is asked again, if
/// it is.
pub(crate) fn code_page(id: &str, email: &str, notice: Option<&str>) -> String {
    let _ = (id, email, notice);
    message_page("Sign in", "Type the code we sent you.")
}

/// A page that only says something: that there is no copy at an address,
/// say.
pub(crate) fn message_page(title: &str, text: &str) -> String {
    let _ = (title, text);
    String::from("<!doctype html><title>Concierge</title>")
}
