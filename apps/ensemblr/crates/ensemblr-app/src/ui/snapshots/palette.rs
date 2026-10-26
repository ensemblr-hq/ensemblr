//! Builder B's scenes: the palette (plan §3.6 #35–37), over the crowded
//! window, which the frame dims behind it.

use ensemblr_client::settings::{FilesIndex, Hit, MatchedOn, PaletteResults};
use ensemblr_client::{SessionSummary, WorkspacesEvent};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Matcher, Utf32Str};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::command::CommandId;
use crate::command::settings::{SettingsCommand, ThemeChoice};
use crate::model::palette::{Item, Pick};
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;
use crate::ui::palette;
use crate::ui::shortcuts::KeyStyle;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("palette-empty", palette_empty),
        scene("palette-query", palette_query),
        scene("palette-files", palette_files),
    ]
}

/// The crowded window with two chats named, the Workspaces opened lately
/// and Recent's picks; `query` typed and the daemon's `results` in.
fn with_palette(
    chrome: Chrome,
    query: &'static str,
    results: Option<PaletteResults>,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    cx.set_global(KeyStyle {
        mac: matches!(chrome, Chrome::Mac { .. }),
    });
    let mut state = crowded();
    state.fold(Feed::Event(WorkspacesEvent::SessionsChanged(
        named_sessions(&state),
    )));
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.palette_recent = vec![
                    Pick::of(&Item::Command(CommandId::Settings(
                        SettingsCommand::OpenSettingsPane(
                            ensemblr_core::setup::SettingsPane::Models,
                        ),
                    ))),
                    Pick::of(&Item::Workspace(workspace_id(3))),
                    Pick::of(&Item::Command(CommandId::Settings(
                        SettingsCommand::SetTheme(ThemeChoice::Dark),
                    ))),
                ];
            },
            cx,
        );
    });
    Prefs::offline(&app, cx);
    if let Some(palette) = Prefs::get(cx).map(|prefs| prefs.palette.clone()) {
        palette.update(cx, |palette, _| {
            for opened in [12, 7, 3, 1] {
                palette.opened_now(Some(workspace_id(opened)));
            }
        });
    }
    let main = cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
    window.defer(cx, move |window, cx| {
        let Some(shown) = Prefs::get(cx).map(|prefs| prefs.palette.clone()) else {
            return;
        };
        let view = palette::show(&app, &layout, &shown, window, cx);
        if !query.is_empty() {
            view.update(cx, |view, cx| view.type_query(query, window, cx));
        }
        if let Some(results) = results {
            feed(&shown, results, cx);
        }
    });
    main.into()
}

fn feed(palette: &Entity<crate::state::palette::Palette>, results: PaletteResults, cx: &mut App) {
    palette.update(cx, |palette, cx| palette.receive(results, cx));
}

/// Two of the crowded window's Sessions, named as their first message
/// would name them.
fn named_sessions(state: &AppState) -> Vec<SessionSummary> {
    state
        .store()
        .sessions
        .values()
        .take(2)
        .zip([
            "Set up the release checklist",
            "Settle the Board's drag offsets",
        ])
        .map(|(session, name)| SessionSummary {
            name: Some(name.to_owned()),
            ..session.clone()
        })
        .collect()
}

/// Recent, the Workspaces opened lately, then every command.
fn palette_empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with_palette(chrome, "", None, window, cx)
}

/// "set" over Workspaces, Projects, Chats and the commands, the matched
/// characters bold.
fn palette_query(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let query = "set";
    let mut state = crowded();
    state.fold(Feed::Event(WorkspacesEvent::SessionsChanged(
        named_sessions(&state),
    )));
    let store = state.store();
    // As the daemon matches them: a Workspace by the better of its name and
    // its branch.
    let mut workspaces = best(
        query,
        store.live().flat_map(|workspace| {
            [
                (workspace.id, workspace.name.to_string(), MatchedOn::Name),
                (
                    workspace.id,
                    workspace.branch.to_string(),
                    MatchedOn::Branch,
                ),
            ]
        }),
        usize::MAX,
    );
    let mut seen = Vec::new();
    workspaces.retain(|hit| {
        let first = !seen.contains(&hit.id);
        seen.push(hit.id);
        first
    });
    workspaces.truncate(8);
    let results = PaletteResults {
        seq: 0,
        workspaces,
        projects: best(
            query,
            store
                .projects()
                .map(|project| (project.id, project.name.to_string(), MatchedOn::Name)),
            8,
        ),
        sessions: best(
            query,
            store
                .sessions
                .values()
                .filter_map(|session| Some((session.id, session.name.clone()?, MatchedOn::Name))),
            8,
        ),
        files: Vec::new(),
        files_index: FilesIndex::Ready { count: 2_380 },
    };
    with_palette(chrome, query, Some(results), window, cx)
}

/// The `limit` best of `items` for `query`, as the daemon matches them:
/// best first, ties by text.
fn best<T>(
    query: &str,
    items: impl Iterator<Item = (T, String, MatchedOn)>,
    limit: usize,
) -> Vec<Hit<T>> {
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    let mut matcher = Matcher::new(nucleo_matcher::Config::DEFAULT);
    let mut chars = Vec::new();
    let mut scored: Vec<(String, Hit<T>)> = items
        .filter_map(|(id, text, on)| {
            let mut positions = Vec::new();
            let score = pattern.indices(
                Utf32Str::new(&text, &mut chars),
                &mut matcher,
                &mut positions,
            )?;
            positions.sort_unstable();
            positions.dedup();
            Some((
                text,
                Hit {
                    id,
                    score,
                    positions,
                    on,
                },
            ))
        })
        .collect();
    scored.sort_by(|(a, one), (b, two)| two.score.cmp(&one.score).then_with(|| a.cmp(b)));
    scored.into_iter().take(limit).map(|(_, hit)| hit).collect()
}

/// "mainrs" over a 10,000-file Workspace: the Files group first.
fn palette_files(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let results = PaletteResults {
        seq: 0,
        workspaces: Vec::new(),
        projects: Vec::new(),
        sessions: Vec::new(),
        files: best_files("mainrs", &ten_thousand_files(), 8),
        files_index: FilesIndex::Ready { count: 10_000 },
    };
    with_palette(chrome, "mainrs", Some(results), window, cx)
}

/// A 10,000-file tree: crates with sources, tests and benches.
fn ten_thousand_files() -> Vec<String> {
    let folders = [
        "src",
        "src/model",
        "src/state",
        "src/ui",
        "tests",
        "benches",
        "examples",
        "src/bin",
    ];
    let names = [
        "main.rs",
        "lib.rs",
        "mod.rs",
        "maintenance.rs",
        "domain.rs",
        "remains.rs",
        "chain.rs",
        "manifest.rs",
        "migrations.rs",
        "menus.rs",
    ];
    let mut paths = Vec::with_capacity(10_000);
    for krate in 0..125 {
        for folder in folders {
            for name in names {
                paths.push(format!("crates/crate-{krate:03}/{folder}/{name}"));
            }
        }
    }
    paths
}

/// The `limit` best of `paths` for `query`.
fn best_files(query: &str, paths: &[String], limit: usize) -> Vec<Hit<String>> {
    best(
        query,
        paths
            .iter()
            .map(|path| (path.clone(), path.clone(), MatchedOn::Path)),
        limit,
    )
}
