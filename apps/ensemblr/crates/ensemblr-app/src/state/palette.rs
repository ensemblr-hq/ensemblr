//! The command palette in the app (phase 15, Builder B): [`Palette`] keeps
//! the query, its number and one request in flight; an answer to an older
//! number is dropped, the commands are matched here and merged in, and the
//! last five picks are kept in the layout file.
//!
//! There is no debounce: every keystroke matches the commands at once and
//! asks the daemon, which answers within the frame for a 10,000-file
//! Workspace (ADR 0108, the plan's §1.8). The lines are worked out when
//! something changes, never in `render`.

use std::rc::Rc;

use ensemblr_client::settings::{FilesIndex, PaletteResults};
use ensemblr_core::WorkspaceId;
use gpui::{Context, Entity, Subscription};

use crate::command::Ctx;
use crate::model::palette::{self, LIMIT, Line, Pick, Requests, Row, Scorer, Sources};
use crate::runtime::Io;
use crate::state::app::AppState;

/// How many opened Workspaces the palette remembers.
const OPENED: usize = palette::GROUP_ROWS + palette::RECENT;

/// The palette's state.
pub(crate) struct Palette {
    app: Entity<AppState>,
    io: Option<Io>,
    requests: Requests,
    query: String,
    scorer: Scorer,
    commands: Vec<(u32, Row)>,
    results: Option<PaletteResults>,
    recent: Vec<Pick>,
    /// The Workspaces opened while the app ran, newest first.
    opened: Vec<WorkspaceId>,
    lines: Rc<[Line]>,
    _app: Subscription,
}

impl std::fmt::Debug for Palette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Palette")
            .field("query", &self.query)
            .field("latest", &self.requests.latest())
            .finish_non_exhaustive()
    }
}

impl Palette {
    /// Asks the daemon through `app`'s client on `io`; with no `io`, it
    /// shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let watching = cx.observe(&app, |this, app, cx| {
            let selected = app.read(cx).selected();
            this.opened_now(selected);
        });
        let selected = app.read(cx).selected();
        let mut palette = Self {
            app,
            io,
            requests: Requests::default(),
            query: String::new(),
            scorer: Scorer::default(),
            commands: Vec::new(),
            results: None,
            recent: Vec::new(),
            opened: Vec::new(),
            lines: Rc::from(Vec::new()),
            _app: watching,
        };
        palette.opened_now(selected);
        palette
    }

    /// `selected` shows: it goes first among the opened ones.
    pub(crate) fn opened_now(&mut self, selected: Option<WorkspaceId>) {
        let Some(selected) = selected else {
            return;
        };
        if self.opened.first() == Some(&selected) {
            return;
        }
        self.opened.retain(|opened| *opened != selected);
        self.opened.insert(0, selected);
        self.opened.truncate(OPENED);
    }

    /// The palette opens, empty, with `recent` from the layout file.
    pub(crate) fn begin(&mut self, recent: Vec<Pick>, ctx: &Ctx, cx: &mut Context<'_, Self>) {
        self.recent = recent;
        self.results = None;
        self.set_query(String::new(), ctx, cx);
    }

    /// What the user typed now: the commands match at once, and the daemon
    /// is asked unless a request is in flight, which this one then waits
    /// behind, replacing any that waited before.
    pub(crate) fn set_query(&mut self, query: String, ctx: &Ctx, cx: &mut Context<'_, Self>) {
        self.commands = palette::match_commands(&query, ctx, &mut self.scorer);
        if let Some((seq, asked)) = self.requests.ask(&query) {
            self.send(seq, asked, cx);
        }
        // Another query's matches would stay selectable until this one's
        // answer, or for good when it fails.
        if query != self.query || query.trim().is_empty() {
            self.results = None;
        }
        self.query = query;
        self.relayout(cx);
    }

    /// The lines to show.
    pub(crate) fn lines(&self) -> Rc<[Line]> {
        Rc::clone(&self.lines)
    }

    /// The Workspace's files are still being listed: a file may match
    /// once they are.
    pub(crate) fn indexing(&self) -> bool {
        self.results
            .as_ref()
            .is_some_and(|results| results.files_index == FilesIndex::Building)
    }

    /// The daemon's answer for the latest query, as fixtures give it.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn receive(&mut self, mut results: PaletteResults, cx: &mut Context<'_, Self>) {
        results.seq = self.requests.latest();
        self.results = Some(results);
        self.relayout(cx);
    }

    /// Asks the daemon for query `seq`; with no client to ask, `seq` is
    /// answered at once, so it never holds the queries behind it.
    fn send(&mut self, seq: u32, query: String, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), &self.io) else {
            self.answered(seq, None, cx);
            return;
        };
        let workspace = files_of(app);
        let asked =
            io.run(async move { client.palette_search(seq, query, workspace, LIMIT).await });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.and_then(Result::ok);
            let _gone = this.update(cx, |this, cx| this.answered(seq, answer, cx));
        })
        .detach();
    }

    /// The answer to `seq`, or none when it failed: shown if it is the
    /// latest's, and the query waiting behind it sent.
    fn answered(&mut self, seq: u32, answer: Option<PaletteResults>, cx: &mut Context<'_, Self>) {
        let (show, next) = self.requests.answered(seq);
        if let Some((next, query)) = next {
            self.send(next, query, cx);
        }
        if show && let Some(results) = answer {
            self.results = Some(results);
            self.relayout(cx);
        }
    }

    /// Works the lines out again.
    fn relayout(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let lines = palette::lines(&Sources {
            query: &self.query,
            commands: &self.commands,
            results: self.results.as_ref(),
            store: app.store(),
            files_of: app.selected(),
            recent: &self.recent,
            opened: &self.opened,
        });
        if *self.lines != lines {
            self.lines = Rc::from(lines);
        }
        cx.notify();
    }
}

/// The Workspace whose files the search lists: the selected one while this
/// Machine's daemon, the only one asked, holds it. Another's id would be
/// refused and take every group with it.
fn files_of(app: &AppState) -> Option<WorkspaceId> {
    let own = app.environments.own_key();
    app.selected().filter(|&id| app.key(id).env == own)
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::Palette;

    #[gpui::test]
    fn a_workspace_on_another_environment_is_not_sent_to_this_machine_s_daemon(
        cx: &mut TestAppContext,
    ) {
        use ensemblr_client::WorkspacesEvent;
        use ensemblr_core::EnvironmentId;

        use crate::model::workspaces::Everything;
        use crate::model::workspaces::testing::{project, workspace, workspace_id};
        use crate::state::app::Feed;

        let env = |n| EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
        let mut state = AppState::offline();
        state.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![project(1, "r")],
            workspaces: vec![workspace(1, 1, "mine")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        let state = state.with_own_environment(env(1)).with_ready_environment(
            env(2),
            "Studio",
            Everything {
                projects: vec![project(101, "r")],
                workspaces: vec![workspace(101, 101, "theirs")],
                ..Everything::default()
            },
        );
        let app = cx.new(|_| state);
        app.update(cx, |app, cx| {
            app.select(workspace_id(101), cx);
            assert_eq!(super::files_of(app), None, "Studio's Workspace stays out");
            app.select(workspace_id(1), cx);
            assert_eq!(super::files_of(app), Some(workspace_id(1)));
        });
    }
    use crate::command::Ctx;
    use crate::state::app::AppState;
    use crate::state::layout::SavedLayout;

    #[gpui::test]
    fn a_query_with_no_daemon_to_ask_holds_no_later_query(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let palette = cx.new(|cx| Palette::new(app, None, cx));
        palette.update(cx, |palette, cx| {
            let ctx = Ctx::for_model_test(&AppState::offline(), &SavedLayout::default(), true);
            palette.set_query("foo".to_owned(), &ctx, cx);
            assert!(palette.requests.ask("food").is_some());
        });
    }

    #[gpui::test]
    fn a_changed_query_drops_the_last_query_s_matches(cx: &mut TestAppContext) {
        use ensemblr_client::settings::{FilesIndex, PaletteResults};

        let app = cx.new(|_| AppState::offline());
        let palette = cx.new(|cx| Palette::new(app, None, cx));
        palette.update(cx, |palette, cx| {
            let ctx = Ctx::for_model_test(&AppState::offline(), &SavedLayout::default(), true);
            palette.set_query("payments".to_owned(), &ctx, cx);
            palette.receive(
                PaletteResults {
                    seq: 0,
                    workspaces: Vec::new(),
                    projects: Vec::new(),
                    sessions: Vec::new(),
                    files: Vec::new(),
                    files_index: FilesIndex::NoWorkspace,
                },
                cx,
            );
            palette.set_query("payments".to_owned(), &ctx, cx);
            assert!(palette.results.is_some(), "the same query keeps its answer");
            palette.set_query("billing".to_owned(), &ctx, cx);
            assert!(
                palette.results.is_none(),
                "payments' matches aren't billing's"
            );
        });
    }
}
