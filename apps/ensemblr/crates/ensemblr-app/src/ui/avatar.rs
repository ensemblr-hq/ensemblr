//! GitHub owners' avatars: the daemon fetches each into its cache and
//! answers a file (ADR 0105: the app fetches nothing itself), asked once
//! per owner for the app's run. Until the file is known, or when there is
//! none, a neutral square with the owner's initial stands in.

use std::collections::HashMap;
use std::path::PathBuf;

use ensemblr_client::ClientError;
use gpui::{
    AnyElement, App, Entity, FontWeight, Global, IntoElement, ObjectFit, ParentElement as _,
    Pixels, Styled as _, StyledImage as _, div, img,
};
use gpui_component::{ActiveTheme as _, Icon, IconName};

use crate::state::app::AppState;

/// What the app knows of each owner's avatar, lowercased: `None` once the
/// daemon couldn't get it, absent while asked or not yet asked.
#[derive(Debug, Default)]
struct Avatars {
    known: HashMap<String, Option<PathBuf>>,
    asked: std::collections::HashSet<String>,
    /// A refresh for answers that just landed is on its way.
    refresh_pending: bool,
}

/// How long answers gather before the windows draw them.
const REFRESH_AFTER: std::time::Duration = std::time::Duration::from_millis(60);

impl Global for Avatars {}

/// `owner`'s avatar, `size` square with rounded corners. The first call
/// for an owner asks the daemon; the windows draw again once it answers.
pub(crate) fn owner_avatar(
    app: &Entity<AppState>,
    owner: &str,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    let key = owner.to_ascii_lowercase();
    let known = cx
        .try_global::<Avatars>()
        .and_then(|avatars| avatars.known.get(&key).cloned())
        .flatten();
    let radius = size * 0.22;
    if let Some(path) = known {
        return img(path)
            .flex_none()
            .size(size)
            .rounded(radius)
            .object_fit(ObjectFit::Cover)
            .into_any_element();
    }
    ask(app, key, cx);
    let theme = cx.theme();
    div()
        .flex_none()
        .size(size)
        .rounded(radius)
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .flex()
        .items_center()
        .justify_center()
        // Big enough to read as a letter at the sidebar's 14 px.
        .text_size(size * 0.64)
        .line_height(size)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.foreground.opacity(0.72))
        .child(initial(owner))
        .into_any_element()
}

/// A Project's mark: the avatar of the owner its GitHub `remote`
/// (`owner/repo`) names, or a folder for a Project with none.
pub(crate) fn project_avatar(
    app: &Entity<AppState>,
    remote: Option<&str>,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    match remote.and_then(|remote| remote.split_once('/')) {
        Some((owner, _)) => owner_avatar(app, owner, size, cx),
        None => Icon::new(IconName::Folder)
            .size(size)
            .text_color(cx.theme().muted_foreground)
            .into_any_element(),
    }
}

/// The owner's first letter, capitalized; `?` for none.
fn initial(owner: &str) -> String {
    owner
        .chars()
        .find(char::is_ascii_alphanumeric)
        .map_or_else(|| "?".to_owned(), |c| c.to_ascii_uppercase().to_string())
}

/// Asks the daemon for `key`'s avatar unless it was asked already. Without
/// a connection nothing is asked, so a later draw asks again.
fn ask(app: &Entity<AppState>, key: String, cx: &mut App) {
    if cx
        .try_global::<Avatars>()
        .is_some_and(|avatars| avatars.asked.contains(&key))
    {
        return;
    }
    let state = app.read(cx);
    let (Some(client), Some(io)) = (state.client().cloned(), state.io().cloned()) else {
        return;
    };
    cx.default_global::<Avatars>().asked.insert(key.clone());
    let owner = key.clone();
    let asked = io.run(async move { client.gh_avatar(owner).await });
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        cx.update(|cx| {
            let avatars = cx.default_global::<Avatars>();
            if matches!(answer, Err(ClientError::Disconnected)) {
                // Not an answer: a draw once connected asks again.
                avatars.asked.remove(&key);
                return;
            }
            let path = answer
                .inspect_err(|error| tracing::debug!(%error, "no avatar"))
                .ok()
                .flatten();
            avatars.known.insert(key, path);
            refresh_soon(cx);
        });
    })
    .detach();
}

/// Draws every window again shortly, once for the answers that land
/// together: cached views draw again only on a refresh, and a sidebar of
/// fifteen owners shouldn't cost fifteen.
fn refresh_soon(cx: &mut App) {
    let avatars = cx.default_global::<Avatars>();
    if avatars.refresh_pending {
        return;
    }
    avatars.refresh_pending = true;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(REFRESH_AFTER).await;
        cx.update(|cx| {
            cx.default_global::<Avatars>().refresh_pending = false;
            cx.refresh_windows();
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::initial;

    #[test]
    fn the_placeholder_shows_the_first_letter_capitalized() {
        assert_eq!(initial("octocat"), "O");
        assert_eq!(initial("-x"), "X");
        assert_eq!(initial(""), "?");
    }
}
