//! GitHub owners' avatars: the daemon fetches each into its cache and
//! answers a file (ADR 0105: the app fetches nothing itself), asked once
//! per owner for the app's run. Until the file is known, or when there is
//! none, a neutral square with the owner's initial stands in.

use std::collections::HashMap;
use std::path::PathBuf;

use ensemblr_client::ClientError;
use ensemblr_core::ProjectId;
use gpui::{
    AnyElement, App, Entity, FontWeight, Global, Hsla, IntoElement, ObjectFit, ParentElement as _,
    Pixels, Styled as _, StyledImage as _, div, hsla, img,
};
use gpui_component::ActiveTheme as _;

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
    if let Some(path) = avatar_file(app, owner, cx) {
        return picture(path, size);
    }
    // Until the picture comes, the owner's own tint, as a Project's mark
    // has, so owners tell apart before their pictures load.
    let (fill, ink) = tint_of(&owner.to_ascii_lowercase(), cx.theme().is_dark());
    div()
        .flex_none()
        .size(size)
        .rounded(size * 0.22)
        .bg(fill)
        .flex()
        .items_center()
        .justify_center()
        // Big enough to read as a letter at the sidebar's 14 px.
        .text_size(size * 0.64)
        .line_height(size)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(initial(owner))
        .into_any_element()
}

/// A Project's avatar: its GitHub owner's, from the remote (`owner/repo`)
/// it has, once the daemon has the picture; else its own mark.
pub(crate) fn project_avatar(
    app: &Entity<AppState>,
    id: ProjectId,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    let (name, owner) = app.read(cx).store().project(id).map_or_else(
        || (String::new(), None),
        |project| {
            let owner = project
                .remote
                .as_deref()
                .and_then(|remote| remote.split_once('/'))
                .map(|(owner, _)| owner.to_owned());
            (project.name.as_str().to_owned(), owner)
        },
    );
    match owner.and_then(|owner| avatar_file(app, &owner, cx)) {
        Some(path) => picture(path, size),
        None => project_mark(id, &name, size, cx),
    }
}

/// `owner`'s avatar as a file on this computer, once the daemon gave it;
/// asks for it the first time.
fn avatar_file(app: &Entity<AppState>, owner: &str, cx: &mut App) -> Option<PathBuf> {
    let key = owner.to_ascii_lowercase();
    let known = cx
        .try_global::<Avatars>()
        .and_then(|avatars| avatars.known.get(&key).cloned());
    if let Some(path) = known {
        return path;
    }
    ask(app, key, cx);
    None
}

/// The picture at `path`, `size` square with rounded corners.
fn picture(path: PathBuf, size: Pixels) -> AnyElement {
    img(ensemblr_ui::bounded_image::source(path))
        .flex_none()
        .size(size)
        .rounded(size * 0.22)
        .object_fit(ObjectFit::Cover)
        .into_any_element()
}

/// A Project's own mark: its initial on its own muted tint, for a Project
/// with no GitHub owner or until the owner's picture comes.
fn project_mark(id: ProjectId, name: &str, size: Pixels, cx: &App) -> AnyElement {
    let (fill, ink) = tint(id, cx.theme().is_dark());
    div()
        .flex_none()
        .size(size)
        .rounded(size * 0.22)
        .bg(fill)
        .flex()
        .items_center()
        .justify_center()
        .text_size(size * 0.64)
        .line_height(size)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .child(initial(name))
        .into_any_element()
}

/// The hues a Project's tint takes: none near the attention yellow, the
/// failure red or the accent blue, so a mark never reads as a state.
const HUES: [f32; 6] = [20., 150., 175., 265., 295., 330.];

/// `id`'s fill and ink, for a `dark` theme or a light one: the same hue
/// for as long as the Project lives, whatever it is called.
fn tint(id: ProjectId, dark: bool) -> (Hsla, Hsla) {
    tint_of(&id.to_string(), dark)
}

/// `key`'s fill and ink: one of [`HUES`], the same for the same key.
fn tint_of(key: &str, dark: bool) -> (Hsla, Hsla) {
    // FNV-1a over the key: stable across runs and builds.
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let at = usize::try_from(hash % HUES.len() as u64).unwrap_or_default();
    let hue = HUES.get(at).copied().unwrap_or_default() / 360.;
    if dark {
        (hsla(hue, 0.28, 0.27, 1.), hsla(hue, 0.55, 0.82, 1.))
    } else {
        (hsla(hue, 0.42, 0.87, 1.), hsla(hue, 0.5, 0.28, 1.))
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
    use ensemblr_core::ProjectId;
    use gpui::{TestAppContext, px};
    use serde_json::json;

    use super::{avatar_file, initial, project_avatar, tint};
    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::{FakeDaemon, wait_until};
    use crate::ui::chat::view::tests::{connected, fake};

    #[gpui::test]
    fn a_project_on_github_asks_for_its_owners_avatar_and_shows_it(cx: &mut TestAppContext) {
        FakeDaemon::allow(cx);
        let dir = tempfile::tempdir().unwrap();
        let picture = dir.path().join("you");
        std::fs::write(&picture, b"\x89PNG\r\n\x1a\n").unwrap();
        let answer = json!({"ok": {"type": "gh_avatar", "path": picture}});
        let fake = fake(Vec::new(), move |request| {
            (request["type"] == "gh_avatar").then(|| answer.clone())
        });
        let (app, _runtime) = connected(&fake, 0, cx);

        // Project 1's remote is `you/ensemblr`.
        cx.update(|cx| drop(project_avatar(&app, project_id(1), px(14.), cx)));
        wait_until(cx, |_| !fake.requests("gh_avatar").is_empty());
        wait_until(cx, |cx| {
            cx.update(|cx| avatar_file(&app, "You", cx)).is_some()
        });

        let asked = fake.requests("gh_avatar");
        assert_eq!(asked.len(), 1, "asked again: {asked:?}");
        assert_eq!(asked[0]["owner"], "you");
        assert_eq!(cx.update(|cx| avatar_file(&app, "you", cx)), Some(picture));
    }

    /// WCAG 2's contrast ratio between two colours.
    fn contrast(one: gpui::Hsla, other: gpui::Hsla) -> f32 {
        let luminance = |color: gpui::Hsla| {
            let rgb = color.to_rgb();
            let linear = |value: f32| {
                if value <= 0.040_45 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
        };
        let (one, other) = (luminance(one), luminance(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    #[test]
    fn every_project_mark_reads_and_keeps_its_tint() {
        let ids: Vec<ProjectId> = (0..24)
            .map(|at| {
                format!("0192f2a0-7c1e-7d3a-9b4e-{at:012x}")
                    .parse()
                    .unwrap()
            })
            .collect();
        for id in &ids {
            for dark in [false, true] {
                let (fill, ink) = tint(*id, dark);
                assert!(contrast(fill, ink) >= 4.5, "{id} dark {dark}");
                assert_eq!(tint(*id, dark), (fill, ink));
            }
        }
        let hues: std::collections::BTreeSet<u32> = ids
            .iter()
            .map(|id| tint(*id, false).0.h.to_bits())
            .collect();
        assert!(hues.len() > 1, "two dozen Projects took one tint");
    }

    #[test]
    fn the_placeholder_shows_the_first_letter_capitalized() {
        assert_eq!(initial("octocat"), "O");
        assert_eq!(initial("-x"), "X");
        assert_eq!(initial(""), "?");
    }
}
