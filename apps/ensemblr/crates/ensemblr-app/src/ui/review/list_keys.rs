//! ↑ and ↓ in the review panel's file lists, All files and Changes: the
//! keyboard steps from the row it is on to the next row that takes it,
//! scrolled into view, and a file it lands on opens in the preview tab, so
//! the arrows page through files the way a click opens one. A click on a
//! file row gives the list the keyboard, so the arrows go on from there.
//!
//! The lists draw only what is on screen, so the step goes by the list's
//! rows rather than the window's next stop, which may not be drawn yet. A
//! row the list stops drawing (scrolled away by the wheel, the scrollbar or
//! a resize, pushed down by rows above) loses the keyboard: GPUI calls the
//! window's focus-lost listeners, and the list, still drawn around it, takes
//! the keyboard back on its own handle and goes on from that row. A move
//! the user makes is never a loss, so it always stands.
//!
//! A list names the rows the keyboard stops on with a `stop` function: a
//! [`Stop`], or `None` for a row it passes. A stop is a path (and whether it
//! is a file) or a folder's "N more" row.
//!
//! Shift+F10 on the row the keyboard is on opens that row's menu below it,
//! from the row's place, which the list derives from its scroll handle.

use std::collections::HashSet;

use ensemblr_core::RepoPath;
use gpui::{
    App, Bounds, Context, FocusHandle, KeyDownEvent, Pixels, Point, ScrollStrategy, Subscription,
    UniformListScrollHandle, Window, point, px, size,
};

use super::parts;
use crate::ui::focus_set::FocusSet;

/// A row the keyboard stops on, borrowed from the list's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop<'a> {
    /// A file or a folder, by path; `file` when landing on it opens it.
    Path {
        /// Where it sits in the tree.
        path: &'a RepoPath,
        /// Whether it is a file.
        file: bool,
    },
    /// A folder's "N more" row; `None` for the root's.
    More(Option<&'a RepoPath>),
}

/// Where a step landed: a file the list opens, or a row that opens nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Landed {
    /// A file, at this path.
    File(RepoPath),
    /// A folder or a "N more" row.
    Row,
}

/// The row the keyboard was last on, owned.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Key {
    /// A file or folder.
    Path(RepoPath),
    /// A folder's "N more" row; `None` for the root's.
    More(Option<RepoPath>),
}

impl Key {
    /// Whether `stop` is the row this key names.
    fn is(&self, stop: Stop<'_>) -> bool {
        match (self, stop) {
            (Self::Path(held), Stop::Path { path, .. }) => held == path,
            (Self::More(held), Stop::More(dir)) => held.as_ref() == dir,
            _ => false,
        }
    }
}

/// The keyboard in one list: its rows' handles and its own.
pub(super) struct ListKeys {
    /// The entries' handles, by path.
    rows: FocusSet<RepoPath>,
    /// The "N more" rows' handles, by folder.
    mores: FocusSet<Option<RepoPath>>,
    /// The list's handle, on the element around its rows: it holds the
    /// keyboard while the row that had it isn't drawn.
    list: FocusHandle,
    /// The row last drawn with the keyboard on it.
    held: Option<Key>,
    /// Hears the window lose the keyboard, once the list has a window.
    watching: Option<Subscription>,
}

impl ListKeys {
    /// A list's keys, with no row reached yet.
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            rows: FocusSet::default(),
            mores: FocusSet::default(),
            list: cx.focus_handle(),
            held: None,
            watching: None,
        }
    }

    /// The list's own handle, for the element around its rows.
    pub(super) const fn list(&self) -> &FocusHandle {
        &self.list
    }

    /// The handle of the row at `path`, made the first time it is drawn,
    /// noting the row as held when the keyboard is on it or on a control
    /// inside it.
    pub(super) fn row(&mut self, path: &RepoPath, window: &Window, cx: &mut App) -> FocusHandle {
        let handle = self.rows.of(path.clone(), cx);
        if handle.contains_focused(window, cx) {
            self.held = Some(Key::Path(path.clone()));
        }
        handle
    }

    /// The handle of the "N more" row of `dir`, made the first time it is
    /// drawn, noting the row as held when the keyboard is on it.
    pub(super) fn more_row(
        &mut self,
        dir: Option<&RepoPath>,
        window: &Window,
        cx: &mut App,
    ) -> FocusHandle {
        let handle = self.mores.of(dir.cloned(), cx);
        if handle.contains_focused(window, cx) {
            self.held = Some(Key::More(dir.cloned()));
        }
        handle
    }

    /// Whether the keyboard is on the "N more" row of `dir`.
    pub(super) fn on_more(&self, dir: Option<&RepoPath>, window: &Window, cx: &App) -> bool {
        self.mores
            .get(&dir.cloned())
            .is_some_and(|handle| handle.contains_focused(window, cx))
    }

    /// Puts the keyboard on the row at `path` and holds it, before the row
    /// is drawn with the keyboard on it.
    pub(super) fn focus(&mut self, path: &RepoPath, window: &mut Window, cx: &mut App) {
        self.held = Some(Key::Path(path.clone()));
        window.focus(&self.rows.of(path.clone(), cx), cx);
    }

    /// Puts the keyboard on `stop`'s row and holds it; the file `stop` is,
    /// if it is one, for the list to open.
    fn land(&mut self, stop: Stop<'_>, window: &mut Window, cx: &mut App) -> Landed {
        match stop {
            Stop::Path { path, file } => {
                self.focus(path, window, cx);
                if file {
                    Landed::File(path.clone())
                } else {
                    Landed::Row
                }
            }
            Stop::More(dir) => {
                self.held = Some(Key::More(dir.cloned()));
                window.focus(&self.mores.of(dir.cloned(), cx), cx);
                Landed::Row
            }
        }
    }

    /// Whether the list has the keyboard and is waiting for its first row.
    pub(super) fn waiting_for_rows(&self, window: &Window) -> bool {
        self.held.is_none() && self.list.is_focused(window)
    }

    /// Focuses the stop at `preferred` in `rows`, or the first stop, scrolling
    /// it into view. With no stop yet, keeps the keyboard on the list itself.
    pub(super) fn enter<'a, T>(
        &mut self,
        rows: &'a [T],
        preferred: Option<&RepoPath>,
        stop: impl Fn(&'a T) -> Option<Stop<'a>>,
        scroll: &UniformListScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut stops = rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| stop(row).map(|stop| (index, stop)));
        let first = stops.next();
        let wanted =
            |stop: &Stop<'_>| matches!(stop, Stop::Path { path, .. } if Some(*path) == preferred);
        let at = match first {
            Some((_, stop)) if preferred.is_some() && !wanted(&stop) => {
                stops.find(|(_, stop)| wanted(stop)).or(first)
            }
            _ => first,
        };
        if let Some((index, stop)) = at {
            scroll.scroll_to_item(index, ScrollStrategy::Nearest);
            self.land(stop, window, cx);
        } else {
            self.held = None;
            window.focus(&self.list, cx);
        }
    }

    /// Whether the keyboard is in the list: on a row, a control inside
    /// one, or the list itself.
    pub(super) fn within(&self, window: &Window, cx: &App) -> bool {
        self.list.contains_focused(window, cx)
    }

    /// From the first call on, in the window of the list's view `V`: when
    /// the window loses the keyboard because the element holding it wasn't
    /// drawn, and the nearest element around it still drawn is the list,
    /// the list takes the keyboard back. Later calls do nothing.
    ///
    /// GPUI calls focus-lost listeners in the order they came, after the
    /// Main window's own, which hands the keyboard to the window; this one
    /// runs later and wins. A move the user makes is never a loss.
    pub(super) fn watch<V: 'static>(&mut self, window: &mut Window, cx: &mut Context<'_, V>) {
        if self.watching.is_none() {
            let list = self.list.clone();
            self.watching = Some(cx.on_focus_lost(window, move |_, window, cx| {
                if window
                    .focus_lost_restore_target(cx)
                    .is_some_and(|target| target == list)
                {
                    window.focus(&list, cx);
                }
            }));
        }
    }

    /// The index in `rows` the keyboard steps from: the row holding it, or
    /// the held row while the list itself holds it; `None` when it is
    /// elsewhere.
    pub(super) fn from<'a, T>(
        &self,
        rows: &'a [T],
        stop: &impl Fn(&'a T) -> Option<Stop<'a>>,
        window: &Window,
        cx: &App,
    ) -> Option<usize> {
        if !self.within(window, cx) {
            return None;
        }
        let on_list = self.list.is_focused(window);
        rows.iter().position(|row| {
            stop(row).is_some_and(|stop| {
                if on_list {
                    self.held.as_ref().is_some_and(|held| held.is(stop))
                } else {
                    self.handle(stop)
                        .is_some_and(|handle| handle.contains_focused(window, cx))
                }
            })
        })
    }

    /// The handle of `stop`'s row, if it has one yet.
    fn handle(&self, stop: Stop<'_>) -> Option<&FocusHandle> {
        match stop {
            Stop::Path { path, .. } => self.rows.get(path),
            Stop::More(dir) => self.mores.get(&dir.cloned()),
        }
    }

    /// Where Shift+F10 opens a menu: the stop the keyboard is on and the
    /// bottom-left of its row, when `event` is that chord and the row is
    /// drawn. The chord is heard either way, so it never reaches the window.
    pub(super) fn menu_at<'a, T>(
        &self,
        event: &KeyDownEvent,
        rows: &'a [T],
        stop: impl Fn(&'a T) -> Option<Stop<'a>>,
        scroll: &UniformListScrollHandle,
        window: &Window,
        cx: &mut App,
    ) -> Option<(Stop<'a>, Point<Pixels>)> {
        if !parts::menu_key(&event.keystroke) {
            return None;
        }
        let from = self.from(rows, &stop, window, cx)?;
        cx.stop_propagation();
        let at = row_bounds(scroll, from)?.bottom_left();
        Some((rows.get(from).and_then(&stop)?, at))
    }

    /// Answers ↑ or ↓ in a list of `rows`: moves the keyboard from the row
    /// it steps from to the next row `stop` takes, and scrolls `scroll` to
    /// show it. Returns where it landed, for the list to open a file.
    ///
    /// At either end the key stops there and nothing moves. Any other key,
    /// or the keyboard outside the list, passes on untouched.
    pub(super) fn arrow<'a, T>(
        &mut self,
        event: &KeyDownEvent,
        rows: &'a [T],
        stop: impl Fn(&'a T) -> Option<Stop<'a>>,
        scroll: &UniformListScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Landed> {
        let forward = step(event)?;
        let from = self.from(rows, &stop, window, cx)?;
        cx.stop_propagation();
        let (at, landing) = next_stop(rows, from, forward, &stop)?;
        scroll.scroll_to_item(at, ScrollStrategy::Nearest);
        Some(self.land(landing, window, cx))
    }

    /// Forgets the handles of rows `rows`, as laid out now, no longer holds.
    pub(super) fn keep<'a, T>(&mut self, rows: &'a [T], stop: impl Fn(&'a T) -> Option<Stop<'a>>) {
        let mut paths: HashSet<&RepoPath> = HashSet::new();
        let mut mores: HashSet<Option<&RepoPath>> = HashSet::new();
        for stop in rows.iter().filter_map(stop) {
            match stop {
                Stop::Path { path, .. } => {
                    paths.insert(path);
                }
                Stop::More(dir) => {
                    mores.insert(dir);
                }
            }
        }
        self.rows.keep(|path| paths.contains(path));
        self.mores.keep(|dir| mores.contains(&dir.as_ref()));
    }
}

/// Which way `event` steps: `Some(true)` for a plain ↓, `Some(false)` for
/// a plain ↑, `None` for any other key or one held with a modifier, which
/// the list leaves to whoever hears it next.
fn step(event: &KeyDownEvent) -> Option<bool> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    match event.keystroke.key.as_str() {
        "down" => Some(true),
        "up" => Some(false),
        _ => None,
    }
}

/// The nearest row of `rows` past index `from`, down when `forward`, that
/// `stop` takes: its index and its stop.
fn next_stop<'a, T>(
    rows: &'a [T],
    from: usize,
    forward: bool,
    stop: impl Fn(&'a T) -> Option<Stop<'a>>,
) -> Option<(usize, Stop<'a>)> {
    let taken = |index: usize| rows.get(index).and_then(&stop).map(|stop| (index, stop));
    if forward {
        (from + 1..rows.len()).find_map(taken)
    } else {
        (0..from.min(rows.len())).rev().find_map(taken)
    }
}

/// Where the list drew its row `index`, derived from its scroll handle:
/// the list is `uniform_list`, whose rows have no bounds of their own. The
/// rows sit inside the padding the list's bounds and its viewport differ by
/// (the same on every side), `parts::ROW` tall, shifted by the scroll.
/// `None` before the first frame, and for a row outside the viewport.
fn row_bounds(scroll: &UniformListScrollHandle, index: usize) -> Option<Bounds<Pixels>> {
    let state = scroll.0.borrow();
    let viewport = state.last_item_size?.item;
    let list = state.base_handle.bounds();
    let padding = (list.size.height - viewport.height) / 2.;
    let top = list.top() + padding + state.base_handle.offset().y + px(parts::ROW) * index;
    let row = Bounds::new(
        point(list.left() + padding, top),
        size(viewport.width, px(parts::ROW)),
    );
    list.intersects(&row).then_some(row)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tree_tests;
