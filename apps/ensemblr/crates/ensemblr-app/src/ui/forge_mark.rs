//! The icon that names a forge: GitHub's from gpui-component, GitLab's from
//! `ensemblr-ui`'s assets (Simple Icons, CC0-1.0), and a neutral git mark
//! where the forge isn't known.

use ensemblr_core::forge::Forge;
use gpui_component::{Icon, IconName};

/// GitLab's mark, in `ensemblr-ui`'s asset bundle.
const GITLAB_MARK: &str = "icons/gitlab.svg";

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
