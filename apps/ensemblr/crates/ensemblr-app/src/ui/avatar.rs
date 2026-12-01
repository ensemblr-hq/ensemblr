//! GitHub owners' avatars: the daemon fetches each into its cache and
//! answers a file (ADR 0105: the app fetches nothing itself). The app asks
//! again for an owner at most once an hour, when something draws the owner
//! or a timer all owners share fires, so an avatar the daemon replaced
//! under the same path reaches an idle window too. The file's modification
//! time, read off the main thread, says whether it changed: only then does
//! the old decoded picture leave GPUI's image cache and the windows draw
//! again. The known picture stays through a repeat that fails, comes back
//! empty or finds no connection. Until a file is known, or when there is
//! none, a neutral square with the owner's initial stands in.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use ensemblr_client::ClientError;
use ensemblr_core::ProjectId;
use gpui::{
    AnyElement, App, Entity, FontWeight, Global, Hsla, IntoElement, ObjectFit, ParentElement as _,
    Pixels, Styled as _, StyledImage as _, div, hsla, img,
};
use gpui_component::ActiveTheme as _;

use crate::state::app::AppState;

/// What the app knows of one owner's avatar.
#[derive(Debug, Default)]
struct Owner {
    /// The avatar's file on this computer; `None` while the daemon has none.
    path: Option<PathBuf>,
    /// The file's modification time when last read, to tell a replacement.
    modified: Option<SystemTime>,
    /// When the daemon was last asked, on the executor's clock.
    asked_at: Option<Instant>,
    /// A request is on its way: never a second one for the owner.
    in_flight: bool,
}

/// What the app knows of each owner's avatar, by lowercased name.
#[derive(Debug, Default)]
struct Avatars {
    owners: HashMap<String, Owner>,
    /// A refresh for answers that just landed is on its way.
    refresh_pending: bool,
    /// The one timer that revisits every owner is running.
    ticking: bool,
    /// How many times the windows were told to draw again.
    #[cfg(test)]
    redraws: u32,
}

/// What an answer changed, for the caller to act on.
#[derive(Debug, Default, PartialEq, Eq)]
struct Settled {
    /// The file whose decoded picture is out of date.
    stale: Option<PathBuf>,
    /// What is on screen has to change.
    redraw: bool,
}

/// How long answers gather before the windows draw them.
const REFRESH_AFTER: Duration = Duration::from_millis(60);

/// The least time between two requests for one owner.
const RECHECK_AFTER: Duration = Duration::from_hours(1);

/// How often the shared timer looks for owners due again: often enough that
/// an owner waits little past [`RECHECK_AFTER`], rare enough to cost nothing.
const TICK: Duration = Duration::from_mins(10);

impl Global for Avatars {}

/// `owner`'s avatar, `size` square with rounded corners. The first call
/// for an owner asks the daemon; the windows draw again once it answers.
/// Until the picture comes, the owner's own tint stands in, as a Project's
/// mark has, so owners tell apart before their pictures load; its letter is
/// sized to read at the sidebar's 14 px.
///
/// # Parameters
/// - `app`: the app state, whose client asks the daemon.
/// - `owner`: the GitHub owner's name.
/// - `size`: the side of the square.
/// - `cx`: the app context.
///
/// # Returns
/// The picture, or the tinted initial.
pub(crate) fn owner_avatar(
    app: &Entity<AppState>,
    owner: &str,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    if let Some(path) = avatar_file(app, owner, cx) {
        return picture(path, size);
    }
    let (fill, ink) = tint_of(&owner.to_ascii_lowercase(), cx.theme().is_dark());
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
        .child(initial(owner))
        .into_any_element()
}

/// A Project's avatar: its GitHub owner's, from the remote (`owner/repo`)
/// it has, once the daemon has the picture; else its own mark.
///
/// # Parameters
/// - `app`: the app state, which holds the Project and asks the daemon.
/// - `id`: the Project.
/// - `size`: the side of the square.
/// - `cx`: the app context.
///
/// # Returns
/// The owner's picture or the Project's mark.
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

/// `owner`'s avatar as a file on this computer, once the daemon gave it.
/// Every call lets [`ask`] decide whether the daemon is due another look.
///
/// # Parameters
/// - `app`: the app state, whose client asks the daemon.
/// - `owner`: the GitHub owner's name, in any case.
/// - `cx`: the app context.
///
/// # Returns
/// The file's path, or `None` until the daemon names one.
fn avatar_file(app: &Entity<AppState>, owner: &str, cx: &mut App) -> Option<PathBuf> {
    let key = owner.to_ascii_lowercase();
    ask(app, &key, cx);
    cx.try_global::<Avatars>()
        .and_then(|avatars| avatars.owners.get(&key))
        .and_then(|owner| owner.path.clone())
}

/// The picture at `path`, `size` square with rounded corners.
///
/// # Parameters
/// - `path`: the avatar file.
/// - `size`: the side of the square.
///
/// # Returns
/// The image element.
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
///
/// # Parameters
/// - `id`: the Project, whose tint it takes.
/// - `name`: the Project's name, for its initial.
/// - `size`: the side of the square.
/// - `cx`: the app context, for the theme.
///
/// # Returns
/// The mark element.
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
///
/// # Parameters
/// - `id`: the Project.
/// - `dark`: whether the theme is dark.
///
/// # Returns
/// The fill and the ink.
fn tint(id: ProjectId, dark: bool) -> (Hsla, Hsla) {
    tint_of(&id.to_string(), dark)
}

/// `key`'s fill and ink: one of [`HUES`], the same for the same key. The hue
/// comes from an FNV-1a hash of the key, stable across runs and builds.
///
/// # Parameters
/// - `key`: what the tint is kept for.
/// - `dark`: whether the theme is dark.
///
/// # Returns
/// The fill and the ink.
fn tint_of(key: &str, dark: bool) -> (Hsla, Hsla) {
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
///
/// # Parameters
/// - `owner`: the owner's name.
///
/// # Returns
/// The letter, as text.
fn initial(owner: &str) -> String {
    owner
        .chars()
        .find(char::is_ascii_alphanumeric)
        .map_or_else(|| "?".to_owned(), |c| c.to_ascii_uppercase().to_string())
}

impl Avatars {
    /// Folds in an answer for `key`: `path` is the file the daemon named and
    /// `modified` its modification time, when it named one. An empty answer
    /// keeps the known picture, and a file whose time couldn't be read keeps
    /// the last time read for the same path, so a replacement after the failed
    /// read still shows; a new path starts with the time it came with.
    ///
    /// # Parameters
    /// - `key`: the owner, lowercased.
    /// - `path`: the avatar file the daemon named, if it did.
    /// - `modified`: the file's modification time, if it could be read.
    ///
    /// # Returns
    /// Which decoded picture to drop and whether to draw again; an
    /// unchanged file asks for neither.
    fn settle(
        &mut self,
        key: &str,
        path: Option<PathBuf>,
        modified: Option<SystemTime>,
    ) -> Settled {
        let owner = self.owners.entry(key.to_owned()).or_default();
        owner.in_flight = false;
        let Some(path) = path else {
            return Settled::default();
        };
        let touched = owner.path.as_ref() == Some(&path)
            && matches!((owner.modified, modified), (Some(was), Some(now)) if was != now);
        let moved = owner.path.as_ref().is_some_and(|was| *was != path);
        let appeared = owner.path.is_none();
        let stale = if touched || moved {
            owner.path.clone()
        } else {
            None
        };
        owner.modified = if owner.path.as_ref() == Some(&path) {
            modified.or(owner.modified)
        } else {
            modified
        };
        owner.path = Some(path);
        Settled {
            redraw: appeared || stale.is_some(),
            stale,
        }
    }
}

/// Asks the daemon for `key`'s avatar unless a request is on its way or the
/// last one is under [`RECHECK_AFTER`] old. Without a connection nothing is
/// asked, so a later draw asks again. The answer's file is stat-ed on a
/// background thread, never while drawing.
///
/// # Parameters
/// - `app`: the app state, whose client and I/O handle the request needs.
/// - `key`: the owner, lowercased.
/// - `cx`: the app context.
fn ask(app: &Entity<AppState>, key: &str, cx: &mut App) {
    let now = cx.background_executor().now();
    let due = cx
        .try_global::<Avatars>()
        .and_then(|avatars| avatars.owners.get(key))
        .is_none_or(|owner| {
            !owner.in_flight
                && owner
                    .asked_at
                    .is_none_or(|at| now.saturating_duration_since(at) >= RECHECK_AFTER)
        });
    if !due {
        return;
    }
    let state = app.read(cx);
    let (Some(client), Some(io)) = (state.client().cloned(), state.io().cloned()) else {
        return;
    };
    let avatars = cx.default_global::<Avatars>();
    let owner = avatars.owners.entry(key.to_owned()).or_default();
    owner.in_flight = true;
    owner.asked_at = Some(now);
    start_ticker(app, cx);
    let key = key.to_owned();
    let name = key.clone();
    let asked = io.run(async move { client.gh_avatar(name).await });
    cx.spawn(async move |cx| {
        let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
        if matches!(answer, Err(ClientError::Disconnected)) {
            cx.update(|cx| {
                let owner = cx
                    .default_global::<Avatars>()
                    .owners
                    .entry(key)
                    .or_default();
                owner.in_flight = false;
                owner.asked_at = None;
            });
            return;
        }
        let path = answer
            .inspect_err(|error| tracing::debug!(%error, "no avatar"))
            .ok()
            .flatten();
        let modified = match path.clone() {
            Some(path) => {
                cx.background_executor()
                    .spawn(async move { modified_at(&path) })
                    .await
            }
            None => None,
        };
        cx.update(|cx| {
            let settled = cx.default_global::<Avatars>().settle(&key, path, modified);
            if let Some(stale) = settled.stale {
                ensemblr_ui::bounded_image::evict(&Arc::<Path>::from(stale), cx);
            }
            if settled.redraw {
                refresh_soon(cx);
            }
        });
    })
    .detach();
}

/// When the file at `path` was last written.
///
/// # Parameters
/// - `path`: the avatar file.
///
/// # Returns
/// The modification time, or `None` when it can't be read.
fn modified_at(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .inspect_err(|error| tracing::debug!(%error, "no avatar file times"))
        .ok()
}

/// Starts the one timer that, every [`TICK`], lets [`ask`] revisit each
/// owner, so an idle window picks up a new avatar without a draw. It ends
/// with the app's state.
///
/// # Parameters
/// - `app`: the app state the timer watches, weakly.
/// - `cx`: the app context.
fn start_ticker(app: &Entity<AppState>, cx: &mut App) {
    let avatars = cx.default_global::<Avatars>();
    if avatars.ticking {
        return;
    }
    avatars.ticking = true;
    let app = app.downgrade();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            let alive = cx.update(|cx| {
                let Some(app) = app.upgrade() else {
                    cx.default_global::<Avatars>().ticking = false;
                    return false;
                };
                let keys: Vec<String> = cx
                    .default_global::<Avatars>()
                    .owners
                    .keys()
                    .cloned()
                    .collect();
                for key in keys {
                    ask(&app, &key, cx);
                }
                true
            });
            if !alive {
                break;
            }
        }
    })
    .detach();
}

/// Draws every window again shortly, once for the answers that land
/// together: cached views draw again only on a refresh, and a sidebar of
/// fifteen owners shouldn't cost fifteen.
///
/// # Parameters
/// - `cx`: the app context.
fn refresh_soon(cx: &mut App) {
    let avatars = cx.default_global::<Avatars>();
    if avatars.refresh_pending {
        return;
    }
    avatars.refresh_pending = true;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(REFRESH_AFTER).await;
        cx.update(|cx| {
            let avatars = cx.default_global::<Avatars>();
            avatars.refresh_pending = false;
            #[cfg(test)]
            {
                avatars.redraws += 1;
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime};

    use ensemblr_core::ProjectId;
    use ensemblr_ui::bounded_image::Bounded;
    use gpui::{TestAppContext, px};
    use serde_json::{Value, json};

    use super::{
        Avatars, RECHECK_AFTER, REFRESH_AFTER, Settled, avatar_file, initial, owner_avatar,
        project_avatar, tint,
    };
    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::{FakeDaemon, wait_until};
    use crate::ui::chat::view::tests::{connected, fake};

    /// Project 1's remote is `you/ensemblr`.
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
    ///
    /// # Parameters
    /// - `one`: the first colour.
    /// - `other`: the second colour.
    ///
    /// # Returns
    /// The ratio, at least 1.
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
    fn a_failed_read_between_two_times_still_evicts_the_replaced_picture() {
        let mut avatars = Avatars::default();
        let path = PathBuf::from("/cache/you");
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
        let new = old + Duration::from_secs(10);
        avatars.settle("you", Some(path.clone()), Some(old));
        assert_eq!(
            avatars.settle("you", Some(path.clone()), None),
            Settled::default()
        );
        assert_eq!(
            avatars.settle("you", Some(path.clone()), Some(new)),
            Settled {
                stale: Some(path),
                redraw: true
            }
        );
    }

    #[test]
    fn the_time_of_a_replaced_path_does_not_carry_over_to_the_new_one() {
        let mut avatars = Avatars::default();
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(10);
        let new = old + Duration::from_secs(10);
        avatars.settle("you", Some(PathBuf::from("/cache/one")), Some(old));
        avatars.settle("you", Some(PathBuf::from("/cache/two")), None);
        assert_eq!(
            avatars.settle("you", Some(PathBuf::from("/cache/two")), Some(new)),
            Settled::default()
        );
    }

    #[test]
    fn the_placeholder_shows_the_first_letter_capitalized() {
        assert_eq!(initial("octocat"), "O");
        assert_eq!(initial("-x"), "X");
        assert_eq!(initial(""), "?");
    }

    /// What the fake daemon answers `gh_avatar` with: a file's path, `null`
    /// for none, or nothing at all, which is a failure.
    type Answer = Arc<Mutex<Option<Value>>>;

    /// A fake daemon answering `gh_avatar` with what `answer` holds.
    ///
    /// # Parameters
    /// - `answer`: what to answer with; read at each request.
    ///
    /// # Returns
    /// The fake daemon.
    fn daemon(answer: &Answer) -> FakeDaemon {
        let answer = answer.clone();
        fake(Vec::new(), move |request| {
            if request["type"] != "gh_avatar" {
                return None;
            }
            let held = answer.lock().unwrap().clone()?;
            Some(json!({"ok": {"type": "gh_avatar", "path": held}}))
        })
    }

    /// A one-owner avatar file in `dir`.
    ///
    /// # Parameters
    /// - `dir`: where to write it.
    ///
    /// # Returns
    /// The file's path.
    fn avatar_in(dir: &Path) -> PathBuf {
        let path = dir.join("you");
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n").unwrap();
        path
    }

    /// Draws `you`'s avatar once, as a view would.
    ///
    /// # Parameters
    /// - `app`: the app state.
    /// - `cx`: the test context.
    fn draw(app: &gpui::Entity<crate::state::app::AppState>, cx: &mut TestAppContext) {
        cx.update(|cx| drop(owner_avatar(app, "you", px(14.), cx)));
    }

    /// Lets the daemon's answers and the draws they cause settle.
    ///
    /// # Parameters
    /// - `cx`: the test context.
    fn settle(cx: &mut TestAppContext) {
        cx.run_until_parked();
        cx.executor().advance_clock(REFRESH_AFTER * 2);
        cx.run_until_parked();
    }

    /// How many `gh_avatar` requests the daemon has seen.
    ///
    /// # Parameters
    /// - `fake`: the fake daemon.
    ///
    /// # Returns
    /// The count.
    fn asked(fake: &FakeDaemon) -> usize {
        fake.requests("gh_avatar").len()
    }

    /// How many times the windows were told to draw again.
    ///
    /// # Parameters
    /// - `cx`: the test context.
    ///
    /// # Returns
    /// The count.
    fn redraws(cx: &mut TestAppContext) -> u32 {
        cx.update(|cx| cx.default_global::<Avatars>().redraws)
    }

    /// Waits for `fake` to have seen `count` requests and the app to have
    /// taken their answers in, then lets the draws they cause settle.
    ///
    /// # Parameters
    /// - `fake`: the fake daemon.
    /// - `count`: how many requests to wait for.
    /// - `cx`: the test context.
    fn wait_asked(fake: &FakeDaemon, count: usize, cx: &mut TestAppContext) {
        wait_until(cx, |_| asked(fake) >= count);
        wait_until(cx, |cx| {
            cx.update(|cx| {
                !cx.default_global::<Avatars>()
                    .owners
                    .values()
                    .any(|owner| owner.in_flight)
            })
        });
        settle(cx);
    }

    /// A running app, its fake daemon and the one avatar file the daemon
    /// may answer with.
    struct Rig {
        _dir: tempfile::TempDir,
        _runtime: tokio::runtime::Runtime,
        path: PathBuf,
        answer: Answer,
        fake: FakeDaemon,
        app: gpui::Entity<crate::state::app::AppState>,
    }

    /// Starts an app on a fake daemon, draws `you`'s avatar once and waits for
    /// the daemon's first answer.
    ///
    /// `with_picture` makes that answer the avatar file's path; otherwise the
    /// daemon first answers `null`, no picture.
    ///
    /// # Parameters
    /// - `with_picture`: what the first answer holds.
    /// - `cx`: the test context.
    ///
    /// # Returns
    /// The running [`Rig`].
    fn drawn_once(with_picture: bool, cx: &mut TestAppContext) -> Rig {
        FakeDaemon::allow(cx);
        let dir = tempfile::tempdir().unwrap();
        let path = avatar_in(dir.path());
        let first = if with_picture {
            json!(path)
        } else {
            Value::Null
        };
        let answer: Answer = Arc::new(Mutex::new(Some(first)));
        let fake = daemon(&answer);
        let (app, runtime) = connected(&fake, 0, cx);
        draw(&app, cx);
        wait_asked(&fake, 1, cx);
        Rig {
            _dir: dir,
            _runtime: runtime,
            path,
            answer,
            fake,
            app,
        }
    }

    #[gpui::test]
    fn an_owner_is_asked_again_after_an_hour_and_not_before(cx: &mut TestAppContext) {
        let rig = drawn_once(true, cx);
        let Rig { fake, app, .. } = &rig;
        cx.executor()
            .advance_clock(RECHECK_AFTER.saturating_sub(Duration::from_mins(1)));
        draw(app, cx);
        settle(cx);
        assert_eq!(asked(fake), 1, "asked again within the hour");

        cx.executor().advance_clock(Duration::from_secs(120));
        draw(app, cx);
        wait_asked(fake, 2, cx);
    }

    #[gpui::test]
    fn an_idle_window_asks_again_through_the_shared_timer(cx: &mut TestAppContext) {
        let rig = drawn_once(true, cx);
        let Rig { fake, .. } = &rig;
        cx.executor()
            .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
        wait_asked(fake, 2, cx);
    }

    #[gpui::test]
    fn the_known_picture_stays_through_a_failed_or_empty_repeat(cx: &mut TestAppContext) {
        let rig = drawn_once(true, cx);
        let Rig {
            path,
            answer,
            fake,
            app,
            ..
        } = &rig;
        let drawn = redraws(cx);

        for (round, held) in [None, Some(Value::Null)].into_iter().enumerate() {
            *answer.lock().unwrap() = held;
            cx.executor()
                .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
            let during = cx.update(|cx| avatar_file(app, "you", cx));
            assert_eq!(
                during,
                Some(path.clone()),
                "round {round}: dropped while asking"
            );
            wait_asked(fake, round + 2, cx);
            let after = cx.update(|cx| avatar_file(app, "you", cx));
            assert_eq!(
                after,
                Some(path.clone()),
                "round {round}: dropped by the answer"
            );
        }
        assert_eq!(redraws(cx), drawn, "a repeat that changed nothing redrew");
    }

    #[gpui::test]
    fn an_owner_first_answered_with_none_is_asked_again(cx: &mut TestAppContext) {
        let rig = drawn_once(false, cx);
        let Rig {
            path,
            answer,
            fake,
            app,
            ..
        } = &rig;
        assert_eq!(cx.update(|cx| avatar_file(app, "you", cx)), None);

        *answer.lock().unwrap() = Some(json!(path));
        cx.executor()
            .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
        wait_asked(fake, 2, cx);
        assert_eq!(
            cx.update(|cx| avatar_file(app, "you", cx)),
            Some(path.clone())
        );
    }

    /// Has GPUI load and cache `path`'s picture, as a drawn `img` would.
    ///
    /// # Parameters
    /// - `path`: the avatar file.
    /// - `cx`: the test context.
    ///
    /// # Returns
    /// The path, as the cache keys it.
    fn cache_picture(path: &Path, cx: &mut TestAppContext) -> Arc<Path> {
        let path: Arc<Path> = Arc::from(path);
        cx.update(|cx| drop(cx.fetch_asset::<Bounded>(&path)));
        cx.run_until_parked();
        assert!(cx.update(|cx| cx.has_asset::<Bounded>(&path)));
        path
    }

    #[gpui::test]
    fn a_changed_modification_time_evicts_the_picture_and_redraws(cx: &mut TestAppContext) {
        let rig = drawn_once(true, cx);
        let Rig {
            path, fake, app, ..
        } = &rig;
        let cached = cache_picture(path, cx);
        let drawn = redraws(cx);

        let later = SystemTime::now() + Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(later)
            .unwrap();
        cx.executor()
            .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
        draw(app, cx);
        wait_asked(fake, 2, cx);

        assert!(
            !cx.update(|cx| cx.has_asset::<Bounded>(&cached)),
            "still cached"
        );
        assert_eq!(redraws(cx), drawn + 1);
    }

    #[gpui::test]
    fn an_unchanged_modification_time_neither_evicts_nor_redraws(cx: &mut TestAppContext) {
        let rig = drawn_once(true, cx);
        let Rig {
            path, fake, app, ..
        } = &rig;
        let cached = cache_picture(path, cx);
        let drawn = redraws(cx);

        cx.executor()
            .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
        draw(app, cx);
        wait_asked(fake, 2, cx);

        assert!(cx.update(|cx| cx.has_asset::<Bounded>(&cached)), "evicted");
        assert_eq!(redraws(cx), drawn);
    }
}
