//! The avatars against a fake daemon.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use ensemblr_core::ProjectId;
use ensemblr_ui::bounded_image::Bounded;
use gpui::{TestAppContext, px};
use serde_json::{Value, json};

use super::{
    Avatars, Forge, RECHECK_AFTER, REFRESH_AFTER, Settled, Subject, avatar_file, initial,
    owner_avatar, project_avatar, tint,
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
        cx.update(|cx| avatar_file(&app, &Subject::github("You"), cx))
            .is_some()
    });

    let asked = fake.requests("gh_avatar");
    assert_eq!(asked.len(), 1, "asked again: {asked:?}");
    assert_eq!(asked[0]["owner"], "you");
    assert_eq!(
        cx.update(|cx| avatar_file(&app, &Subject::github("you"), cx)),
        Some(picture)
    );
}

/// Makes project 1 a GitLab Project on `gitlab.example`, as the daemon
/// would decide it from its `origin`.
fn on_gitlab(app: &gpui::Entity<crate::state::app::AppState>, cx: &mut TestAppContext) {
    use ensemblr_client::{ForgeInfo, WorkspacesEvent};
    use ensemblr_core::forge::ForgeCapabilities;

    use crate::state::app::Feed;

    cx.update(|cx| {
        app.update(cx, |app, _| {
            let mut project = app.store().project(project_id(1)).cloned().unwrap();
            project.remote = None;
            project.forge = Some(ForgeInfo {
                forge: Forge::Gitlab,
                host: "gitlab.example".to_owned(),
                path: "team/sub/ensemblr".to_owned(),
                web_url: "https://gitlab.example/team/sub/ensemblr".to_owned(),
                capabilities: ForgeCapabilities::default(),
            });
            app.fold(Feed::Event(WorkspacesEvent::ProjectChanged(project)));
        });
    });
}

/// A fake daemon answering every kind of avatar request with `picture`.
fn answering_all(picture: &Path) -> FakeDaemon {
    let answer = json!({"ok": {"type": "gh_avatar", "path": picture}});
    fake(Vec::new(), move |request| {
        ["gh_avatar", "forge_avatar", "forge_project_avatar"]
            .contains(&request["type"].as_str().unwrap_or_default())
            .then(|| answer.clone())
    })
}

#[gpui::test]
fn a_project_on_gitlab_asks_for_its_own_avatar_by_host_and_path(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let dir = tempfile::tempdir().unwrap();
    let picture = dir.path().join("project");
    std::fs::write(&picture, b"\x89PNG\r\n\x1a\n").unwrap();
    let fake = answering_all(&picture);
    let (app, _runtime) = connected(&fake, 0, cx);
    on_gitlab(&app, cx);

    cx.update(|cx| drop(project_avatar(&app, project_id(1), px(14.), cx)));
    wait_until(cx, |_| !fake.requests("forge_project_avatar").is_empty());
    let subject = Subject::GitlabProject {
        host: "gitlab.example".to_owned(),
        path: "team/sub/ensemblr".to_owned(),
    };
    wait_until(cx, |cx| {
        cx.update(|cx| avatar_file(&app, &subject, cx)).is_some()
    });

    let asked = fake.requests("forge_project_avatar");
    assert_eq!(asked.len(), 1, "asked again: {asked:?}");
    assert_eq!(asked[0]["forge"], "gitlab");
    assert_eq!(asked[0]["host"], "gitlab.example");
    assert_eq!(asked[0]["path"], "team/sub/ensemblr");
    assert_eq!(fake.requests("gh_avatar").len(), 0);
    assert_eq!(fake.requests("forge_avatar").len(), 0);
}

#[gpui::test]
fn a_gitlab_owner_asks_for_the_forge_avatar_and_a_repository_row_for_its_project(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let dir = tempfile::tempdir().unwrap();
    let picture = dir.path().join("picture");
    std::fs::write(&picture, b"\x89PNG\r\n\x1a\n").unwrap();
    let fake = answering_all(&picture);
    let (app, _runtime) = connected(&fake, 0, cx);

    cx.update(|cx| {
        drop(owner_avatar(
            &app,
            Forge::Gitlab,
            "gitlab.example",
            "team/sub",
            px(20.),
            cx,
        ));
        drop(super::repository_avatar(
            &app,
            Forge::Gitlab,
            "gitlab.example",
            "team/sub/ensemblr",
            px(20.),
            cx,
        ));
        drop(super::repository_avatar(
            &app,
            Forge::Github,
            "github.com",
            "Octo/hello",
            px(20.),
            cx,
        ));
    });
    wait_until(cx, |_| {
        !fake.requests("forge_avatar").is_empty()
            && !fake.requests("forge_project_avatar").is_empty()
            && !fake.requests("gh_avatar").is_empty()
    });

    let owner = &fake.requests("forge_avatar")[0];
    assert_eq!(
        (owner["host"].as_str(), owner["owner"].as_str()),
        (Some("gitlab.example"), Some("team/sub"))
    );
    let project = &fake.requests("forge_project_avatar")[0];
    assert_eq!(project["path"], "team/sub/ensemblr");
    assert_eq!(fake.requests("gh_avatar")[0]["owner"], "octo");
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
    avatars.settle(&Subject::github("you"), Some(path.clone()), Some(old));
    assert_eq!(
        avatars.settle(&Subject::github("you"), Some(path.clone()), None),
        Settled::default()
    );
    assert_eq!(
        avatars.settle(&Subject::github("you"), Some(path.clone()), Some(new)),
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
    avatars.settle(
        &Subject::github("you"),
        Some(PathBuf::from("/cache/one")),
        Some(old),
    );
    avatars.settle(
        &Subject::github("you"),
        Some(PathBuf::from("/cache/two")),
        None,
    );
    assert_eq!(
        avatars.settle(
            &Subject::github("you"),
            Some(PathBuf::from("/cache/two")),
            Some(new)
        ),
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
    cx.update(|cx| drop(owner_avatar(app, Forge::Github, "", "you", px(14.), cx)));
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
fn the_known_picture_stays_through_a_failed_repeat(cx: &mut TestAppContext) {
    let rig = drawn_once(true, cx);
    let Rig {
        path,
        answer,
        fake,
        app,
        ..
    } = &rig;
    let drawn = redraws(cx);

    *answer.lock().unwrap() = None;
    cx.executor()
        .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
    let during = cx.update(|cx| avatar_file(app, &Subject::github("you"), cx));
    assert_eq!(during, Some(path.clone()), "dropped while asking");
    wait_asked(fake, 2, cx);
    let after = cx.update(|cx| avatar_file(app, &Subject::github("you"), cx));
    assert_eq!(after, Some(path.clone()), "dropped by the failure");
    assert_eq!(redraws(cx), drawn, "a repeat that changed nothing redrew");
}

#[gpui::test]
fn an_empty_answer_drops_the_known_picture_and_redraws(cx: &mut TestAppContext) {
    let rig = drawn_once(true, cx);
    let Rig {
        path,
        answer,
        fake,
        app,
        ..
    } = &rig;
    let drawn = redraws(cx);

    *answer.lock().unwrap() = Some(Value::Null);
    cx.executor()
        .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
    let during = cx.update(|cx| avatar_file(app, &Subject::github("you"), cx));
    assert_eq!(during, Some(path.clone()), "dropped while asking");
    wait_asked(fake, 2, cx);

    let after = cx.update(|cx| avatar_file(app, &Subject::github("you"), cx));
    assert_eq!(after, None, "kept after the daemon said it has none");
    assert!(redraws(cx) > drawn, "the initial wasn't drawn again");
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
    assert_eq!(
        cx.update(|cx| avatar_file(app, &Subject::github("you"), cx)),
        None
    );

    *answer.lock().unwrap() = Some(json!(path));
    cx.executor()
        .advance_clock(RECHECK_AFTER + Duration::from_secs(60));
    wait_asked(fake, 2, cx);
    assert_eq!(
        cx.update(|cx| avatar_file(app, &Subject::github("you"), cx)),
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
