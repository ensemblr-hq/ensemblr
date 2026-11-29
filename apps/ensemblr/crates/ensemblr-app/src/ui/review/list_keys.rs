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
//! row's path and whether it is a file, or `None` for a row it passes.

use std::collections::HashSet;

use ensemblr_core::RepoPath;
use gpui::{
    App, Context, FocusHandle, KeyDownEvent, ScrollStrategy, Subscription, UniformListScrollHandle,
    Window,
};

use crate::ui::focus_set::FocusSet;

/// The keyboard in one list: its rows' handles and its own.
pub(super) struct ListKeys {
    /// The rows' handles, by path.
    rows: FocusSet<RepoPath>,
    /// The list's handle, on the element around its rows: it holds the
    /// keyboard while the row that had it isn't drawn.
    list: FocusHandle,
    /// The row last drawn with the keyboard on it.
    held: Option<RepoPath>,
    /// Hears the window lose the keyboard, once the list has a window.
    watching: Option<Subscription>,
}

impl ListKeys {
    /// A list's keys, with no row reached yet.
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            rows: FocusSet::default(),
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
            self.held = Some(path.clone());
        }
        handle
    }

    /// Puts the keyboard on the row at `path` and holds it, before the row
    /// is drawn with the keyboard on it.
    pub(super) fn focus(&mut self, path: &RepoPath, window: &mut Window, cx: &mut App) {
        self.held = Some(path.clone());
        window.focus(&self.rows.of(path.clone(), cx), cx);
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
        stop: impl Fn(&'a T) -> Option<(&'a RepoPath, bool)>,
        scroll: &UniformListScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut stops = rows
            .iter()
            .enumerate()
            .filter_map(|(index, row)| stop(row).map(|(path, _)| (index, path)));
        let first = stops.next();
        let at = match (first, preferred) {
            (Some((_, path)), Some(wanted)) if path != wanted => {
                stops.find(|(_, path)| *path == wanted).or(first)
            }
            _ => first,
        };
        if let Some((index, path)) = at {
            scroll.scroll_to_item(index, ScrollStrategy::Nearest);
            self.focus(path, window, cx);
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
    fn from<'a, T>(
        &self,
        rows: &'a [T],
        stop: &impl Fn(&'a T) -> Option<(&'a RepoPath, bool)>,
        window: &Window,
        cx: &App,
    ) -> Option<usize> {
        if !self.within(window, cx) {
            return None;
        }
        let on_list = self.list.is_focused(window);
        rows.iter().position(|row| {
            stop(row).is_some_and(|(path, _)| {
                if on_list {
                    self.held.as_ref() == Some(path)
                } else {
                    self.rows
                        .get(path)
                        .is_some_and(|handle| handle.contains_focused(window, cx))
                }
            })
        })
    }

    /// Answers ↑ or ↓ in a list of `rows`: moves the keyboard from the row
    /// it steps from to the next row `stop` takes, and scrolls `scroll` to
    /// show it. Returns the landing row's path and whether it is a file,
    /// for the list to open.
    ///
    /// At either end the key stops there and nothing moves. Any other key,
    /// or the keyboard outside the list, passes on untouched.
    pub(super) fn arrow<'a, T>(
        &mut self,
        event: &KeyDownEvent,
        rows: &'a [T],
        stop: impl Fn(&'a T) -> Option<(&'a RepoPath, bool)>,
        scroll: &UniformListScrollHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(RepoPath, bool)> {
        let forward = step(event)?;
        let from = self.from(rows, &stop, window, cx)?;
        cx.stop_propagation();
        let (at, path, file) = next_stop(rows, from, forward, &stop)?;
        scroll.scroll_to_item(at, ScrollStrategy::Nearest);
        let path = path.clone();
        self.focus(&path, window, cx);
        Some((path, file))
    }

    /// Forgets the handles of rows `rows`, as laid out now, no longer holds.
    pub(super) fn keep<'a, T>(
        &mut self,
        rows: &'a [T],
        stop: impl Fn(&'a T) -> Option<(&'a RepoPath, bool)>,
    ) {
        let listed: HashSet<&RepoPath> =
            rows.iter().filter_map(stop).map(|(path, _)| path).collect();
        self.rows.keep(|path| listed.contains(path));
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
/// `stop` takes: its index, its path and whether it is a file.
fn next_stop<'a, T>(
    rows: &'a [T],
    from: usize,
    forward: bool,
    stop: impl Fn(&'a T) -> Option<(&'a RepoPath, bool)>,
) -> Option<(usize, &'a RepoPath, bool)> {
    let taken = |index: usize| {
        rows.get(index)
            .and_then(&stop)
            .map(|(path, file)| (index, path, file))
    };
    if forward {
        (from + 1..rows.len()).find_map(taken)
    } else {
        (0..from.min(rows.len())).rev().find_map(taken)
    }
}

#[cfg(test)]
mod tests;
