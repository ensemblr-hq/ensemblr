//! The open issue's pictures: the shared Markdown renderer asks what each one
//! shows as, and the model answers with the file the daemon read through the
//! issue's account.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_ui::markdown::{Media, NOT_SHOWN, Resolver, Resolving, name_of};
use gpui::{App, SharedString};

use crate::model::issues::pictures::fetchable;

/// What the model holds of an issue's pictures, as `IssuesModel::assets`, and
/// where a picture that can't be fetched leads.
struct IssuePictures {
    /// The pictures read.
    held: BTreeMap<String, Result<PathBuf, String>>,
    /// The page of a GitHub or GitLab issue, whose pictures that can't be
    /// fetched draw as links; none for a Tracker account's.
    page: Option<String>,
}

impl IssuePictures {
    /// Returns the card that opens the picture `reference` names, if this
    /// issue draws one and the reference is an address: a web one, or a GitLab
    /// upload, which lies under the issue's project.
    fn card(&self, reference: &str) -> Option<Media> {
        let page = self.page.as_ref()?;
        if !fetchable(reference) {
            return None;
        }
        let url = match reference.strip_prefix('/') {
            Some(_) => format!("{}{reference}", page.split("/-/").next()?),
            None => reference.to_owned(),
        };
        let host = url::Url::parse(&url).ok()?.host_str()?.to_owned();
        let title = url.rsplit('/').find(|part| !part.is_empty())?.to_owned();
        Some(Media::LinkCard {
            title: title.into(),
            thumbnail: None,
            host: host.into(),
            url: url.into(),
        })
    }
}

/// Returns the resolver of an issue whose pictures the model holds as `held`.
/// With `page`, the issue's own, a picture that can't be fetched is a link.
pub(super) fn resolver(
    held: &BTreeMap<String, Result<PathBuf, String>>,
    page: Option<&str>,
) -> Arc<dyn Resolver> {
    Arc::new(IssuePictures {
        held: held.clone(),
        page: page.map(str::to_owned),
    })
}

impl Resolver for IssuePictures {
    /// Returns a name for the renderer's cache, which stays empty: every
    /// answer is [`Self::known`].
    fn scope(&self) -> SharedString {
        SharedString::new_static("issue")
    }

    /// Returns [`Self::known`] for `reference`, a lone link when `link`.
    fn resolve(&self, reference: &str, link: bool, _: &mut App) -> Resolving {
        let media = self.known(reference, link).unwrap_or(Media::Link);
        Box::pin(std::future::ready(media))
    }

    /// Returns what `url` shows as already: no picture here offers a load.
    fn load_once(&self, url: &str, cx: &mut App) -> Resolving {
        self.resolve(url, false, cx)
    }

    /// Returns what `reference` shows as: its file, why the daemon couldn't
    /// read it, or pending while it is on its way. A `link` stays a link, and
    /// a reference that isn't [`fetchable`] was never asked for.
    fn known(&self, reference: &str, link: bool) -> Option<Media> {
        let blocked = |reason: SharedString| Media::Blocked {
            name: name_of(reference).into(),
            reason,
            load: false,
        };
        Some(match self.held.get(reference) {
            _ if link => Media::Link,
            Some(Ok(path)) => Media::file(path),
            Some(Err(reason)) => self
                .card(reference)
                .unwrap_or_else(|| blocked(reason.clone().into())),
            None if fetchable(reference) => Media::Pending,
            None => blocked(NOT_SHOWN.into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::markdown::Media;

    use super::resolver;

    #[test]
    fn a_picture_shows_its_file_its_refusal_or_that_it_is_on_its_way() {
        const READ: &str = "https://uploads.linear.app/a.png";
        const REFUSED: &str = "https://example.com/b.png";
        let held = [
            (READ.to_owned(), Ok("/cache/a".into())),
            (REFUSED.to_owned(), Err("Not from Linear.".to_owned())),
        ]
        .into();
        let pictures = resolver(&held, None);
        let shows = |reference| pictures.known(reference, false);
        assert_eq!(shows(READ), Some(Media::file("/cache/a")));
        assert_eq!(
            shows(REFUSED),
            Some(Media::Blocked {
                name: "example.com".into(),
                reason: "Not from Linear.".into(),
                load: false,
            })
        );
        assert_eq!(
            shows("https://uploads.linear.app/c.png"),
            Some(Media::Pending)
        );
        for unasked in ["graph.png", "https://[bad/a.png"] {
            assert!(matches!(shows(unasked), Some(Media::Blocked { .. })));
        }
        assert_eq!(pictures.known(READ, true), Some(Media::Link));
        let forge = resolver(&held, Some("https://gitlab.com/acme/api/-/issues/1"));
        let card = |reference| match forge.known(reference, false) {
            Some(Media::LinkCard { url, .. }) => Some(url.to_string()),
            _ => None,
        };
        assert_eq!(card(REFUSED).as_deref(), Some(REFUSED));
        assert_eq!(card("graph.png"), None, "no address to open");
    }
}
