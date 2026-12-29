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
/// whether one that can't be fetched is a link.
struct IssuePictures {
    /// The pictures read.
    held: BTreeMap<String, Result<PathBuf, String>>,
    /// Whether a picture the daemon can't fetch draws as a link, as a GitHub or
    /// GitLab issue's does.
    links: bool,
}

/// Returns the resolver of an issue whose pictures the model holds as `held`.
/// With `links`, a picture that can't be fetched is a link.
pub(super) fn resolver(
    held: &BTreeMap<String, Result<PathBuf, String>>,
    links: bool,
) -> Arc<dyn Resolver> {
    Arc::new(IssuePictures {
        held: held.clone(),
        links,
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
            Some(Err(_)) if self.links => Media::Link,
            Some(Err(reason)) => blocked(reason.clone().into()),
            None if fetchable(reference) => Media::Pending,
            None if self.links => Media::Link,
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
        let pictures = resolver(&held, false);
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
        let forge = resolver(&held, true);
        assert_eq!(forge.known(REFUSED, false), Some(Media::Link));
        assert_eq!(forge.known("graph.png", false), Some(Media::Link));
    }
}
