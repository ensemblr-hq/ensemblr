//! The icon that names a forge: GitHub's from gpui-component, GitLab's from
//! `ensemblr-ui`'s assets (Simple Icons, CC0-1.0), and a neutral git mark
//! where the forge isn't known.

use ensemblr_core::forge::Forge;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _};

/// GitLab's mark, in `ensemblr-ui`'s asset bundle.
pub(crate) const GITLAB_MARK: &str = "icons/gitlab.svg";

/// The neutral mark for a Project whose forge isn't known.
const GIT_MARK: &str = "icons/git-branch.svg";

/// The mark that names `forge`.
///
/// # Arguments
///
/// * `forge`: the forge a Project is on; `None` draws the neutral git icon.
#[must_use]
pub(crate) fn forge_icon(forge: Option<Forge>) -> Icon {
    match forge {
        Some(Forge::Github) => Icon::from(IconName::Github),
        Some(Forge::Gitlab) => Icon::default().path(GITLAB_MARK),
        None => Icon::default().path(GIT_MARK),
    }
}

/// Returns `host` when the mark of `forge` can't say it: a self-managed
/// host, or any host of a forge that isn't known.
///
/// # Arguments
///
/// * `forge` - The forge whose mark is drawn.
/// * `host` - The host the item is on.
pub(crate) fn self_managed_host(forge: Option<Forge>, host: &str) -> Option<&str> {
    let own = match forge {
        Some(Forge::Github) => "github.com",
        Some(Forge::Gitlab) => "gitlab.com",
        None => return Some(host),
    };
    (!host.eq_ignore_ascii_case(own)).then_some(host)
}

/// The mark that names `forge` in a list row, its tooltip saying the forge
/// and `host`.
///
/// # Arguments
///
/// * `id` - Unique among the rows on screen, so each tooltip is its own.
/// * `forge` - The forge the row's item is on.
/// * `host` - The host the item is on.
/// * `cx` - Where the theme is read.
pub(crate) fn forge_tag(
    id: impl Into<ElementId>,
    forge: Option<Forge>,
    host: &str,
    cx: &App,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_none()
        .child(
            forge_icon(forge)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .tip(crate::strings::settings::forge_mark(forge, host))
}

#[cfg(test)]
mod tests {
    use ensemblr_core::forge::Forge;

    use super::self_managed_host;

    #[test]
    fn only_a_self_managed_host_is_worth_writing_beside_the_mark() {
        assert_eq!(self_managed_host(Some(Forge::Github), "github.com"), None);
        assert_eq!(self_managed_host(Some(Forge::Gitlab), "GitLab.com"), None);
        assert_eq!(
            self_managed_host(Some(Forge::Gitlab), "git.acme.dev"),
            Some("git.acme.dev")
        );
        assert_eq!(
            self_managed_host(None, "gitlab.com"),
            Some("gitlab.com"),
            "an unknown forge has no mark of its own"
        );
    }
}
