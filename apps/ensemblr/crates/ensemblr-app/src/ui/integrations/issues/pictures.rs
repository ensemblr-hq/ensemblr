//! The open issue's pictures: the shared Markdown renderer asks what each one
//! shows as, and the model answers with the file the daemon read through the
//! issue's account.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_ui::markdown::{Media, NOT_SHOWN, Resolver, Resolving, name_of};
use gpui::{App, SharedString};

use crate::model::issues::pictures::fetchable;
use crate::strings::integrations::forge_issues as forge_words;

/// What the model holds of an issue's pictures, as `IssuesModel::assets`, and
/// where a picture that can't be fetched leads.
struct IssuePictures {
    /// The pictures read.
    held: BTreeMap<String, Result<PathBuf, String>>,
    /// The page of a GitHub or GitLab issue, whose pictures that can't be
    /// fetched draw as links; none for a Tracker account's.
    page: Option<ForgePage>,
}

/// The page of a GitHub or GitLab issue, and what its pictures are called.
pub(super) struct ForgePage {
    /// Its address.
    pub(super) url: String,
    /// Each picture's alt text, by its address.
    pub(super) names: BTreeMap<String, String>,
}

/// Returns what the card of the picture at `url` reads, which the issue calls
/// `named`: its name, else its file's, and only that it is a picture when the
/// address ends in an id, as GitHub's attachments do.
fn card_title(named: Option<&String>, url: &str) -> Option<String> {
    if let Some(name) = named {
        return Some(name.clone());
    }
    let last = url.rsplit('/').find(|part| !part.is_empty())?;
    Some(if uuid::Uuid::parse_str(last).is_ok() {
        forge_words::PICTURE.to_string()
    } else {
        last.to_owned()
    })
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
            Some(_) => format!("{}{reference}", page.url.split("/-/").next()?),
            None => reference.to_owned(),
        };
        let host = url::Url::parse(&url).ok()?.host_str()?.to_owned();
        let title = card_title(page.names.get(reference), &url)?;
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
    page: Option<ForgePage>,
) -> Arc<dyn Resolver> {
    Arc::new(IssuePictures {
        held: held.clone(),
        page,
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

    use super::{ForgePage, card_title, resolver};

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
        let page = ForgePage {
            url: "https://gitlab.com/acme/api/-/issues/1".to_owned(),
            names: std::collections::BTreeMap::new(),
        };
        let forge = resolver(&held, Some(page));
        let card = |reference| match forge.known(reference, false) {
            Some(Media::LinkCard { url, .. }) => Some(url.to_string()),
            _ => None,
        };
        assert_eq!(card(REFUSED).as_deref(), Some(REFUSED));
        assert_eq!(card("graph.png"), None, "no address to open");
    }
    #[test]
    fn a_card_reads_the_pictures_name_its_file_or_that_it_is_one() {
        const ATTACHED: &str =
            "https://github.com/user-attachments/assets/0f8fad5b-d9cb-469f-a165-70867728950e";
        let named = "Upload trace".to_owned();
        assert_eq!(
            card_title(Some(&named), ATTACHED).as_deref(),
            Some("Upload trace")
        );
        assert_eq!(card_title(None, ATTACHED).as_deref(), Some("Picture"));
        assert_eq!(
            card_title(None, "https://gitlab.com/acme/api/uploads/ab12/trace.png").as_deref(),
            Some("trace.png")
        );
    }
}
