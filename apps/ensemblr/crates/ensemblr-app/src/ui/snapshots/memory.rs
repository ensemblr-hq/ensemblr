//! The Memory pages (ADR 0318): You → Memory and a repository's, nothing
//! remembered, the switch off, long names, a daemon that doesn't answer, and
//! each dialog.

use ensemblr_client::{MemoryGroup, MemoryInfo, MemoryList};
use ensemblr_core::config::resolve::Source;
use ensemblr_core::config::spec::SettingId as S;
use ensemblr_core::memory::{MemoryKind, MemoryPlace, SavedBy};
use ensemblr_core::{HarnessId, ProjectId};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use serde_json::json;

use super::Chromes;
use super::fixtures::crowded;
use super::repo_settings::PROJECT;
use super::settings::{on_settings, on_settings_in, snapshot, usual};
use super::surface::{Act, Surface};
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::project_id;
use crate::state::memory::Fixture;
use crate::strings::memory::UNANSWERED;

/// A description long enough to be cut.
const LONG: &str = "Cut every release from the main checkout, after an install there, because \
                    the bundler fails on a package that only the other worktrees have and says \
                    nothing about which one it was";

/// An Unfiled folder's long name.
const LONG_FOLDER: &str = "-Users-robin-Documents-clients-old-shop-rewrite-second-attempt-backup";

/// The text the Edit dialog reads.
const TEXT: &str = "Run the tests of the crate you changed, never the whole suite.\n\n\
                    Why: a full run stalls every other agent on this computer.\n\
                    How to apply: `cargo nextest run -p <crate>`.";

/// Returns the scenes, the dialogs' opened as a person does.
pub(super) fn surfaces() -> Vec<Surface> {
    let surface = |name, build, act| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act,
    };
    let add: Act = |driver| {
        driver.click("memory-add");
        driver.expect_dialog();
    };
    let open: Act = |driver| {
        driver.click("memory-row-note-1");
        driver.expect_dialog();
    };
    let unsorted: Act = |driver| {
        driver.click("memory-unsorted");
        driver.expect_dialog();
    };
    let opened: Act = |driver| {
        driver.click("memory-unsorted");
        driver.click("memory-open-folder");
    };
    let relocate: Act = |driver| {
        driver.click("memory-unsorted");
        driver.click("memory-move-folder");
    };
    let delete: Act = |driver| {
        driver.click("memory-row-more-note-1");
        driver.keys("down down enter");
        driver.expect_dialog();
    };
    vec![
        surface("settings-memory", usual_list, None),
        surface("settings-memory-empty", empty, None),
        surface("settings-memory-off", off, None),
        surface("settings-memory-long", long, None),
        surface("settings-memory-unanswered", unanswered, None),
        surface("settings-memory-loading", loading, None),
        surface("settings-repo-memory", repo, None),
        surface("settings-repo-memory-many", repo_many, None),
        surface("settings-repo-memory-off", repo_off, None),
        surface("settings-memory-empty-off", empty_off, None),
        surface("settings-memory-add", usual_list, Some(add)),
        surface("settings-memory-dialog", usual_list, Some(open)),
        surface("settings-memory-unsorted", usual_list, Some(unsorted)),
        surface("settings-memory-unsorted-open", usual_list, Some(opened)),
        surface("settings-memory-unsorted-long", long_unsorted, Some(opened)),
        surface(
            "settings-memory-unsorted-many",
            many_unsorted,
            Some(unsorted),
        ),
        surface("settings-memory-move", usual_list, Some(relocate)),
        surface("settings-memory-delete", usual_list, Some(delete)),
    ]
}

/// A repository's page, over the usual list.
fn repo(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let groups = groups(ensemblr_ui::clock::now_ms(cx));
    repo_page(true, groups, chrome, window, cx)
}

/// A repository's page with the switch off.
fn repo_off(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let groups = groups(ensemblr_ui::clock::now_ms(cx));
    repo_page(false, groups, chrome, window, cx)
}

/// A repository's page with 40 memories.
fn repo_many(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = many(0, 40, ensemblr_ui::clock::now_ms(cx));
    let shop = repository("example.com/acme/shop");
    let groups = vec![group(shop, vec![project_id(PROJECT)], rows)];
    repo_page(true, groups, chrome, window, cx)
}

/// `count` memories of mixed length from the `first` id on, the newest first,
/// seen at `now`.
fn many(first: u8, count: u8, now: u64) -> Vec<MemoryInfo> {
    const SAID: [&str; 5] = [
        "Releases are cut from the main checkout",
        "The staging dashboard lists every failed job",
        LONG,
        "Prices are stored in cents, never as decimals",
        "Ask before touching the payment provider's sandbox, since two teams share it",
    ];
    (1..=count)
        .map(|n| {
            let by = if n % 4 == 0 {
                SavedBy::Imported
            } else {
                agent(HarnessId::ClaudeCode, now, u64::from(n))
            };
            let said = SAID[usize::from(n) % SAID.len()];
            row(first + n, said, MemoryKind::Project, by)
        })
        .collect()
}

/// A repository's page with the switch `on`, over `groups`.
fn repo_page(
    on: bool,
    groups: Vec<MemoryGroup>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.set_global(Fixture {
        list: Some(MemoryList { groups }),
        text: TEXT,
        failure: None,
    });
    let mut set = usual();
    set.push((S::SharedMemory, json!(on), Source::Config, false));
    let app = cx.new(|_| crowded());
    let view = on_settings_in(
        &app,
        Pane::RepoMemory,
        snapshot(&set),
        |_, _| {},
        chrome,
        window,
        cx,
    );
    app.update(cx, |app, cx| {
        let route = Route {
            project: Some(project_id(PROJECT)),
            ..Route::to(Pane::RepoMemory)
        };
        app.show(View::Settings(route), cx);
    });
    view
}

/// The pane with the switch `on`, showing `fixture`.
fn pane(on: bool, fixture: Fixture, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(Fixture {
        text: TEXT,
        ..fixture
    });
    let mut set = usual();
    set.push((S::SharedMemory, json!(on), Source::Config, false));
    on_settings(Pane::Memory, snapshot(&set), |_, _| {}, chrome, window, cx)
}

/// The pane with the switch on and `groups` listed.
fn listed(groups: Vec<MemoryGroup>, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let fixture = Fixture {
        list: Some(MemoryList { groups }),
        ..Fixture::default()
    };
    pane(true, fixture, chrome, window, cx)
}

/// The usual list.
fn usual_list(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let groups = groups(ensemblr_ui::clock::now_ms(cx));
    listed(groups, chrome, window, cx)
}

/// Nothing remembered.
fn empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    listed(Vec::new(), chrome, window, cx)
}

/// Nothing remembered, and the switch off.
fn empty_off(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let fixture = Fixture {
        list: Some(MemoryList { groups: Vec::new() }),
        ..Fixture::default()
    };
    pane(false, fixture, chrome, window, cx)
}

/// The switch off, over the usual list.
fn off(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let fixture = Fixture {
        list: Some(MemoryList {
            groups: groups(ensemblr_ui::clock::now_ms(cx)),
        }),
        ..Fixture::default()
    };
    pane(false, fixture, chrome, window, cx)
}

/// The daemon doesn't answer.
fn unanswered(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let fixture = Fixture {
        failure: Some(UNANSWERED.get().into()),
        ..Fixture::default()
    };
    pane(true, fixture, chrome, window, cx)
}

/// Before the daemon answered.
fn loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    pane(true, Fixture::default(), chrome, window, cx)
}

/// Long descriptions, names and Machines.
fn long(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let now = ensemblr_ui::clock::now_ms(cx);
    let rows = (1..=8)
        .map(|n| {
            row(
                n,
                LONG,
                MemoryKind::Reference,
                agent(HarnessId::ClaudeCode, now, 40),
            )
        })
        .collect();
    let groups = vec![
        group(MemoryPlace::All, Vec::new(), rows),
        group(
            MemoryPlace::Unfiled {
                folder: LONG_FOLDER.to_owned(),
            },
            Vec::new(),
            vec![row(9, LONG, MemoryKind::User, SavedBy::Imported)],
        ),
    ];
    listed(groups, chrome, window, cx)
}

/// Eight long rows in one Unsorted folder, and nothing above them.
fn long_unsorted(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let now = ensemblr_ui::clock::now_ms(cx);
    let rows = (1..=8)
        .map(|n| {
            row(
                n,
                LONG,
                MemoryKind::Reference,
                agent(HarnessId::ClaudeCode, now, 40),
            )
        })
        .collect();
    let folder = MemoryPlace::Unfiled {
        folder: LONG_FOLDER.to_owned(),
    };
    listed(vec![group(folder, Vec::new(), rows)], chrome, window, cx)
}

/// 101 memories in 26 Unsorted folders.
fn many_unsorted(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let now = ensemblr_ui::clock::now_ms(cx);
    let groups = (0..26_u8)
        .map(|n| {
            let count = if n == 0 { 1 } else { 4 };
            let folder = MemoryPlace::Unfiled {
                folder: format!("-Users-robin-code-old-shop-{}", n + 1),
            };
            group(folder, Vec::new(), many(n * 4, count, now))
        })
        .collect();
    listed(groups, chrome, window, cx)
}

/// All repositories, a repository, a clone without `origin` and an Unfiled
/// folder, saved before `now`.
fn groups(now: u64) -> Vec<MemoryGroup> {
    vec![
        group(
            MemoryPlace::All,
            Vec::new(),
            vec![
                row(
                    1,
                    "Run only the changed crate's tests",
                    MemoryKind::Feedback,
                    agent(HarnessId::ClaudeCode, now, 2),
                ),
                row(
                    2,
                    "Prefers short answers with the command first",
                    MemoryKind::User,
                    SavedBy::User { at: ago(now, 9) },
                ),
            ],
        ),
        group(
            repository("example.com/acme/shop"),
            vec![project_id(PROJECT)],
            vec![
                row(
                    3,
                    "Releases are cut from the main checkout",
                    MemoryKind::Project,
                    SavedBy::Imported,
                ),
                row(
                    4,
                    "The staging dashboard lists every failed job",
                    MemoryKind::Reference,
                    agent(HarnessId::Codex, now, 12),
                ),
            ],
        ),
        group(
            repository("example.com/acme/retired-service"),
            Vec::new(),
            vec![row(
                5,
                "The retired service still owns the billing webhook",
                MemoryKind::Project,
                agent(HarnessId::Pi, now, 1),
            )],
        ),
        group(
            MemoryPlace::Unfiled {
                folder: "-Users-robin-code-old-shop".to_owned(),
            },
            Vec::new(),
            vec![row(
                6,
                "The old shop's images live in a second bucket",
                MemoryKind::Reference,
                SavedBy::Imported,
            )],
        ),
    ]
}

/// The `n`th id.
fn id<T: std::str::FromStr<Err: std::fmt::Debug>>(n: &str) -> T {
    format!("0190a000-0000-7000-8000-{n:0>12}")
        .parse()
        .unwrap_or_else(|error| unreachable!("a fixed id parses: {error:?}"))
}

/// The repository of `origin`.
fn repository(origin: &str) -> MemoryPlace {
    MemoryPlace::Repository {
        origin: origin.to_owned(),
    }
}

/// The group of `place`, held by `projects`.
fn group(place: MemoryPlace, projects: Vec<ProjectId>, rows: Vec<MemoryInfo>) -> MemoryGroup {
    MemoryGroup {
        place,
        projects,
        rows,
    }
}

/// The `n`th memory.
fn row(n: u8, description: &str, kind: MemoryKind, by: SavedBy) -> MemoryInfo {
    MemoryInfo {
        id: id(&n.to_string()),
        name: format!("note-{n}"),
        kind,
        description: description.to_owned(),
        by,
    }
}

/// `days` before `now`.
fn ago(now: u64, days: u64) -> i64 {
    i64::try_from(now.saturating_sub(days * 86_400_000)).unwrap_or(0)
}

/// An agent of `harness`, `days` before `now`.
fn agent(harness: HarnessId, now: u64, days: u64) -> SavedBy {
    SavedBy::Agent {
        harness,
        at: ago(now, days),
    }
}
