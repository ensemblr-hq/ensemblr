//! Owners' and Projects' avatars, GitHub's and GitLab's: the daemon fetches
//! each into its cache and answers a file (ADR 0105: the app fetches nothing
//! itself; ADR 0246). The app asks again for a subject at most once an hour, when something draws the owner
//! or a timer all subjects share fires, so an avatar the daemon replaced
//! under the same path reaches an idle window too. The file's modification
//! time, read off the main thread, says whether it changed: only then does
//! the old decoded picture leave GPUI's image cache and the windows draw
//! again. The known picture stays through a repeat that fails or finds no
//! connection, and goes when the daemon answers it has none (it deleted the
//! file). Until a file is known, or when there is none, a neutral square with the owner's initial stands in. A Project's
//! avatar carries a small badge with its forge's icon.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use ensemblr_client::ClientError;
use ensemblr_core::ProjectId;
use ensemblr_core::forge::Forge;
use gpui::{
    AnyElement, App, Entity, FontWeight, Global, Hsla, IntoElement, ObjectFit, ParentElement as _,
    Pixels, Styled as _, StyledImage as _, div, hsla, img,
};
use gpui_component::ActiveTheme as _;

use crate::state::app::AppState;
use crate::ui::forge_mark::forge_icon;

/// What an avatar is of: the daemon's cache keeps one picture per subject.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Subject {
    /// A GitHub user or organization, by lowercased login.
    GithubOwner(String),
    /// A GitLab group or user on `host`.
    GitlabOwner {
        /// The GitLab host.
        host: String,
        /// The owner's path.
        path: String,
    },
    /// A GitLab Project on `host`: its own picture, else its namespace's.
    GitlabProject {
        /// The GitLab host.
        host: String,
        /// The Project's path.
        path: String,
    },
}

impl Subject {
    /// A GitHub owner's subject; logins ignore case.
    ///
    /// # Parameters
    /// - `owner`: the login, in any case.
    ///
    /// # Returns
    /// The subject, keyed by the lowercased login.
    fn github(owner: &str) -> Self {
        Self::GithubOwner(owner.to_ascii_lowercase())
    }

    /// The subject of `owner` on `forge`.
    ///
    /// # Parameters
    /// - `forge`: the forge the owner is on.
    /// - `host`: the forge's host; GitHub's owners don't need it.
    /// - `owner`: the owner's login or path.
    ///
    /// # Returns
    /// The subject.
    fn owner(forge: Forge, host: &str, owner: &str) -> Self {
        match forge {
            Forge::Github => Self::github(owner),
            Forge::Gitlab => Self::GitlabOwner {
                host: host.to_owned(),
                path: owner.to_owned(),
            },
        }
    }

    /// The subject of the repository at `path` on `forge`: GitHub's has its
    /// owner's avatar, the path's first segment.
    ///
    /// # Parameters
    /// - `forge`: the forge the repository is on.
    /// - `host`: the forge's host.
    /// - `path`: the repository's path, every namespace segment included.
    ///
    /// # Returns
    /// The subject.
    fn repository(forge: Forge, host: &str, path: &str) -> Self {
        match forge {
            Forge::Github => Self::github(path.split('/').next().unwrap_or_default()),
            Forge::Gitlab => Self::GitlabProject {
                host: host.to_owned(),
                path: path.to_owned(),
            },
        }
    }
}

/// What the app knows of one subject's avatar.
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

/// What the app knows of each subject's avatar.
#[derive(Debug, Default)]
struct Avatars {
    owners: HashMap<Subject, Owner>,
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

/// `owner`'s avatar on `forge`, `size` square with rounded corners. The
/// first call for an owner asks the daemon; the windows draw again once it
/// answers. Until the picture comes, the owner's own tint stands in, as a
/// Project's mark has, so owners tell apart before their pictures load; its
/// letter is sized to read at the sidebar's 14 px.
///
/// # Parameters
/// - `app`: the app state, whose client asks the daemon.
/// - `forge`: the forge the owner is on.
/// - `host`: the forge's host; GitHub's owners don't need it.
/// - `owner`: the owner's name or path.
/// - `size`: the side of the square.
/// - `cx`: the app context.
///
/// # Returns
/// The picture, or the tinted initial.
pub(crate) fn owner_avatar(
    app: &Entity<AppState>,
    forge: Forge,
    host: &str,
    owner: &str,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    tinted_avatar(app, &Subject::owner(forge, host, owner), owner, size, cx)
}

/// The avatar of the repository at `path` on `forge`, as a list of
/// repositories draws it: GitHub's shows its owner's picture, GitLab's its
/// own, else its namespace's. The tinted initial of the path's first segment
/// stands in until a picture comes.
///
/// # Parameters
/// - `app`: the app state, whose client asks the daemon.
/// - `forge`: the forge the repository is on.
/// - `host`: the forge's host.
/// - `path`: the repository's path, every namespace segment included.
/// - `size`: the side of the square.
/// - `cx`: the app context.
///
/// # Returns
/// The picture, or the tinted initial.
pub(crate) fn repository_avatar(
    app: &Entity<AppState>,
    forge: Forge,
    host: &str,
    path: &str,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    let first = path.split('/').next().unwrap_or_default();
    tinted_avatar(
        app,
        &Subject::repository(forge, host, path),
        first,
        size,
        cx,
    )
}

/// `subject`'s picture once the daemon has it; else `name`'s tinted initial.
///
/// # Parameters
/// - `app`: the app state, whose client asks the daemon.
/// - `subject`: what the avatar is of.
/// - `name`: whose initial and tint stand in.
/// - `size`: the side of the square.
/// - `cx`: the app context.
///
/// # Returns
/// The picture or the tinted initial.
fn tinted_avatar(
    app: &Entity<AppState>,
    subject: &Subject,
    name: &str,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    if let Some(path) = avatar_file(app, subject, cx) {
        return picture(path, size);
    }
    let (fill, ink) = tint_of(&name.to_ascii_lowercase(), cx.theme().is_dark());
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

/// A Project's avatar: its GitLab picture (its own, else its namespace's) or
/// its GitHub owner's, from the remote (`owner/repo`) it has, once the
/// daemon has the picture; else its own mark. A Project whose forge is
/// decided carries that forge's badge in the avatar's bottom-right corner.
///
/// # Parameters
/// - `app`: the app state, which holds the Project and asks the daemon.
/// - `id`: the Project.
/// - `size`: the side of the square.
/// - `cx`: the app context.
///
/// # Returns
/// The picture or the Project's mark, badged.
pub(crate) fn project_avatar(
    app: &Entity<AppState>,
    id: ProjectId,
    size: Pixels,
    cx: &mut App,
) -> AnyElement {
    let state = app.read(cx);
    let held = state.store().project(id).or_else(|| {
        state
            .store_for(state.project_key(id).env)
            .and_then(|store| store.project(id))
    });
    let (name, subject, forge) = held.map_or_else(
        || (String::new(), None, None),
        |project| {
            let forged = project.forge.as_ref();
            let subject = match forged {
                Some(info) if info.forge == Forge::Gitlab => Some(Subject::GitlabProject {
                    host: info.host.clone(),
                    path: info.path.clone(),
                }),
                _ => project
                    .remote
                    .as_deref()
                    .and_then(|remote| remote.split_once('/'))
                    .map(|(owner, _)| Subject::github(owner)),
            };
            (
                project.name.as_str().to_owned(),
                subject,
                forged.map(|info| info.forge),
            )
        },
    );
    let shown = match subject.and_then(|subject| avatar_file(app, &subject, cx)) {
        Some(path) => picture(path, size),
        None => project_mark(id, &name, size, cx),
    };
    badged(shown, forge, size, cx)
}

/// `avatar` with `forge`'s icon on a small round plate in its bottom-right
/// corner, inside the avatar's own box so no parent clips it; `avatar`
/// itself when there is no forge.
///
/// # Parameters
/// - `avatar`: the picture or mark, `size` square.
/// - `forge`: the Project's forge, if decided.
/// - `size`: the side of the avatar.
/// - `cx`: the app context, for the theme.
///
/// # Returns
/// The avatar, badged.
fn badged(avatar: AnyElement, forge: Option<Forge>, size: Pixels, cx: &App) -> AnyElement {
    let Some(forge) = forge else {
        return avatar;
    };
    let theme = cx.theme();
    let plate = size * BADGE_SHARE;
    div()
        .relative()
        .flex_none()
        .size(size)
        .child(avatar)
        .child(
            div()
                .absolute()
                .right_0()
                .bottom_0()
                .size(plate)
                .rounded_full()
                .bg(theme.background)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    forge_icon(Some(forge))
                        .size(plate * BADGE_ICON_SHARE)
                        .text_color(theme.foreground),
                ),
        )
        .into_any_element()
}

/// The badge's plate, as a share of the avatar's side: big enough to read at
/// the sidebar's 14 px.
const BADGE_SHARE: f32 = 0.58;

/// The forge's icon, as a share of the badge's plate.
const BADGE_ICON_SHARE: f32 = 0.78;

/// `subject`'s avatar as a file on this computer, once the daemon gave it.
/// Every call lets [`ask`] decide whether the daemon is due another look.
///
/// # Parameters
/// - `app`: the app state, whose client asks the daemon.
/// - `subject`: what the avatar is of.
/// - `cx`: the app context.
///
/// # Returns
/// The file's path, or `None` until the daemon names one.
fn avatar_file(app: &Entity<AppState>, subject: &Subject, cx: &mut App) -> Option<PathBuf> {
    ask(app, subject, cx);
    cx.try_global::<Avatars>()
        .and_then(|avatars| avatars.owners.get(subject))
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
    /// Folds in an answer for `subject`: `path` is the file the daemon named and
    /// `modified` its modification time, when it named one. A failed request
    /// keeps the known picture, and a file whose time couldn't be read keeps
    /// the last time read for the same path, so a replacement after the failed
    /// read still shows; a new path starts with the time it came with.
    ///
    /// # Parameters
    /// - `subject`: what the avatar is of.
    /// - `path`: the avatar file the daemon named, if it did.
    /// - `modified`: the file's modification time, if it could be read.
    ///
    /// # Returns
    /// Which decoded picture to drop and whether to draw again; an
    /// unchanged file asks for neither.
    fn settle(
        &mut self,
        subject: &Subject,
        path: Option<PathBuf>,
        modified: Option<SystemTime>,
    ) -> Settled {
        let owner = self.owners.entry(subject.clone()).or_default();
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

    /// Folds in an answer that says the daemon has no picture for `subject`
    /// (it deleted the file): the known picture goes, and the windows draw the
    /// initial again.
    ///
    /// # Parameters
    /// - `subject`: what the avatar is of.
    ///
    /// # Returns
    /// The dropped file's decoded picture to evict, and a redraw when there
    /// was a picture.
    fn drop_picture(&mut self, subject: &Subject) -> Settled {
        let owner = self.owners.entry(subject.clone()).or_default();
        owner.in_flight = false;
        owner.modified = None;
        let stale = owner.path.take();
        Settled {
            redraw: stale.is_some(),
            stale,
        }
    }
}

/// Asks the daemon for `subject`'s avatar unless a request is on its way or the
/// last one is under [`RECHECK_AFTER`] old. Without a connection nothing is
/// asked, so a later draw asks again. The answer's file is stat-ed on a
/// background thread, never while drawing.
///
/// # Parameters
/// - `app`: the app state, whose client and I/O handle the request needs.
/// - `subject`: what the avatar is of.
/// - `cx`: the app context.
fn ask(app: &Entity<AppState>, subject: &Subject, cx: &mut App) {
    let now = cx.background_executor().now();
    let due = cx
        .try_global::<Avatars>()
        .and_then(|avatars| avatars.owners.get(subject))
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
    let owner = avatars.owners.entry(subject.clone()).or_default();
    owner.in_flight = true;
    owner.asked_at = Some(now);
    start_ticker(app, cx);
    let key = subject.clone();
    let wanted = subject.clone();
    let asked = io.run(async move {
        match wanted {
            Subject::GithubOwner(owner) => client.gh_avatar(owner).await,
            Subject::GitlabOwner { host, path } => {
                client.forge_avatar(Forge::Gitlab, host, path).await
            }
            Subject::GitlabProject { host, path } => {
                client.forge_project_avatar(Forge::Gitlab, host, path).await
            }
        }
    });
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
        let none = matches!(answer, Ok(None));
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
            let avatars = cx.default_global::<Avatars>();
            let settled = if none {
                avatars.drop_picture(&key)
            } else {
                avatars.settle(&key, path, modified)
            };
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
                let keys: Vec<Subject> = cx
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
mod tests;
