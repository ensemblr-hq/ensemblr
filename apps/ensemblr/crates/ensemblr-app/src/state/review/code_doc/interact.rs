//! What the user does in a document: opening a gap, moving between
//! changes, writing a comment, copying a line or a hunk, scrolling
//! sideways, and the changed words of the hunks near the viewport, asked
//! for once the scroll rests.

use std::ops::Range;
use std::time::Duration;

use ensemblr_client::{HunkWords, NewComment};
use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::rows::{FILE_MODE, GAP_STEP};
use ensemblr_ui::grow::GrowCap;
use ensemblr_ui::language::FollowsLanguage as _;
use gpui::{App, AppContext as _, Context, Entity, EntityId, Task, Window};
use gpui_component::input::TextareaState;

use super::{COMPOSER_LINE, CodeDoc, Composer, Content, slot_mut};
use crate::model::review::diff_rows::{self, DiffRow, Kind, Piece};
use crate::state::review::actions::toast;
use crate::strings::review::surface as words;

/// How long the scroll rests before the words near it are asked for.
const WORDS_AFTER: Duration = Duration::from_millis(60);

/// How a gap opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Open {
    /// 20 more lines from its top.
    Up,
    /// 20 more lines from its bottom.
    Down,
    /// All of it.
    All,
}

impl CodeDoc {
    /// Opens the gap `key` as `how` says: its rows splice in, app-side.
    pub(crate) fn open_gap(&mut self, key: u32, how: Open, cx: &mut Context<'_, Self>) {
        let opened = self.expanded.gaps.entry(key).or_default();
        match how {
            Open::Up => opened.above = opened.above.saturating_add(GAP_STEP),
            Open::Down => opened.below = opened.below.saturating_add(GAP_STEP),
            Open::All => opened.above = FILE_MODE,
        }
        self.relayout(cx);
    }

    /// Moves the keyboard to row `row`.
    pub(crate) fn set_cursor(&mut self, row: usize, cx: &mut Context<'_, Self>) {
        self.cursor = row.min(self.rows.len().saturating_sub(1));
        self.list.scroll_to_reveal_item(self.cursor);
        cx.notify();
    }

    /// Moves to the next change (F7), or the one before (⇧F7).
    pub(crate) fn step_change(&mut self, forward: bool, cx: &mut Context<'_, Self>) {
        let found = if forward {
            diff_rows::next_change(&self.rows, self.cursor)
        } else {
            diff_rows::previous_change(&self.rows, self.cursor)
        };
        if let Some(row) = found {
            self.set_cursor(row, cx);
        }
    }

    /// Where a comment on row `row` goes: its line and side; `None` on a
    /// side the daemon doesn't anchor comments to.
    pub(crate) fn line_of(&self, row: usize) -> Option<(Side, u32)> {
        self.line_at(row).filter(|(side, _)| self.anchors(*side))
    }

    /// Returns the first new-side row at or after the one-based `line`, or
    /// the last new-side row if the line is beyond the document.
    pub(super) fn row_of_line(&self, line: u32) -> Option<usize> {
        let index = line.saturating_sub(1);
        let mut last = None;
        for (row, _) in self.rows.iter().enumerate() {
            if let Some((Side::New, current)) = self.line_at(row) {
                if current >= index {
                    return Some(row);
                }
                last = Some(row);
            }
        }
        last
    }

    /// Row `row`'s line and side.
    fn line_at(&self, row: usize) -> Option<(Side, u32)> {
        match self.rows.get(row)? {
            DiffRow::Line {
                piece:
                    Piece {
                        kind: Kind::Removed,
                        line,
                        ..
                    },
                ..
            } => Some((Side::Old, *line)),
            DiffRow::Line { new: Some(new), .. } => Some((Side::New, *new)),
            DiffRow::Split {
                right: Some(piece), ..
            } => Some((Side::New, piece.line)),
            DiffRow::Split {
                left: Some(piece), ..
            } => Some((Side::Old, piece.line)),
            _ => None,
        }
    }

    /// Opens the composer on `at` (`None`: the whole file), with the
    /// keyboard in it (a gutter click, Enter on the row).
    pub(crate) fn start_comment(
        &mut self,
        at: Option<(Side, u32)>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.path().is_none()
            || matches!(self.content, Content::Loading | Content::Failed(_))
            || at.is_some_and(|(side, _)| !self.anchors(side))
        {
            return;
        }
        let (side, line) = at.map_or((Side::New, None), |(side, line)| (side, Some(line)));
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder_following(window, cx, || words::COMPOSER_PLACEHOLDER)
                .submit_on_enter(false)
                .auto_grow(1, GrowCap::for_window(window, COMPOSER_LINE).rows())
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        self.composer = Some(Composer {
            side,
            line,
            input,
            sending: false,
        });
        self.relayout(cx);
    }

    /// Closes the composer (Escape); the keyboard goes back to the rows.
    pub(crate) fn cancel_comment(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.composer.take().is_some() {
            window.focus(&self.focus, cx);
            self.relayout(cx);
        }
    }

    /// Sends the comment being written (⌘↵): it closes once the daemon
    /// took it, and stays with its text when it refused.
    pub(crate) fn submit_comment(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (Some(path), Some(composer)) = (self.path().cloned(), self.composer.as_mut()) else {
            return;
        };
        let body = composer.input.read(cx).value().trim().to_owned();
        if body.is_empty() || composer.sending {
            return;
        }
        composer.sending = true;
        // The answer goes to this composer alone: one opened since keeps
        // its draft.
        let field = composer.input.entity_id();
        let comment = NewComment {
            path,
            line: composer.line,
            side: composer.side,
            body,
        };
        let sent = self
            .review
            .update(cx, |review, cx| review.add_comment(comment, cx));
        let handle = window.window_handle();
        cx.notify();
        self.tasks.push(cx.spawn(async move |this, cx| {
            let sent = sent.await;
            let _gone = this.update(cx, |doc, cx| {
                #[cfg(test)]
                {
                    doc.answered += 1;
                }
                match sent {
                    Ok(_) => {
                        if doc.sending_from(field).is_some() {
                            doc.composer = None;
                            doc.relayout(cx);
                        }
                    }
                    Err(error) => {
                        if let Some(composer) = doc.sending_from(field) {
                            composer.sending = false;
                        }
                        toast(handle, crate::state::toast::refusal(&error), cx);
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// The open composer, when its field is `field`.
    fn sending_from(&mut self, field: EntityId) -> Option<&mut Composer> {
        self.composer
            .as_mut()
            .filter(|composer| composer.input.entity_id() == field)
    }

    /// The text of row `row`'s line.
    pub(crate) fn line_text(&self, row: usize) -> Option<String> {
        let (side, line) = self.line_at(row)?;
        Some(self.lines(side)?.line(line).to_owned())
    }

    /// The hunk row `row` is in, as patch text: its removed lines, then
    /// its added ones.
    pub(crate) fn hunk_text(&self, row: usize) -> Option<String> {
        // The marker text numbers its lines its own way: no hunk sits on it.
        let (Content::Diff { diff, .. }, false) = (&self.content, self.showing_markers) else {
            return None;
        };
        let (side, line) = self.line_at(row)?;
        let hunk = diff.hunks.iter().find(|hunk| match side {
            Side::Old => hunk.old.contains(&line),
            Side::New => hunk.new.contains(&line),
        })?;
        let mut text = String::new();
        let mut add =
            |sign: char, lines: Option<&crate::model::review::text::Lines>, range: Range<u32>| {
                let Some(lines) = lines else { return };
                for line in range {
                    text.push(sign);
                    text.push_str(lines.line(line));
                    text.push('\n');
                }
            };
        add('-', self.lines(Side::Old), hunk.old.clone());
        add('+', self.lines(Side::New), hunk.new.clone());
        Some(text)
    }

    /// Scrolls `slot`'s text ([`super::scroll_slot`]) sideways by
    /// `delta`, within `widest` pixels of text in an area `area` wide.
    pub(crate) fn scroll_x(
        &mut self,
        slot: usize,
        delta: f32,
        widest: f32,
        area: f32,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(current) = self.offset.get_mut(slot) else {
            return;
        };
        let most = (widest - area).max(0.);
        let offset = (*current - delta).clamp(0., most);
        if (offset - *current).abs() > f32::EPSILON {
            *current = offset;
            cx.notify();
        }
    }

    /// The rows `visible` of `doc` show now: once the scroll rests, the
    /// changed words of the hunks a screen either side are asked for. The
    /// task that asks, when there is one, goes to the caller, which drops it
    /// for a newer scroll's. It only reads `doc`: gpui-fast takes a wheel
    /// that updated an entity for a change, and draws the rows again
    /// rather than scrolling the ones it drew.
    pub(crate) fn scrolled(
        doc: &Entity<Self>,
        visible: Range<usize>,
        cx: &mut App,
    ) -> Option<Task<()>> {
        let state = doc.read(cx);
        let hunks = state.hunks_near(visible)?;
        let review = state.review.clone();
        let workspace = Some(state.workspace());
        let Content::Diff { diff, .. } = &state.content else {
            return None;
        };
        let key = diff.key;
        let this = doc.downgrade();
        let timer = cx.background_executor().timer(WORDS_AFTER);
        Some(cx.spawn(async move |cx| {
            timer.await;
            let wanted = hunks.clone();
            let asked = review.update(cx, |review, cx| {
                review.call_in(
                    workspace,
                    move |client, workspace| async move {
                        client.read_words(workspace, key, wanted).await
                    },
                    cx,
                )
            });
            // Marked only once here: a read dropped for a newer scroll's, or
            // refused, leaves its hunks to ask for again.
            let Ok(words) = asked.await else {
                return;
            };
            let _gone = this.update(cx, |doc, cx| {
                // A diff read again meanwhile has other hunks.
                if matches!(&doc.content, Content::Diff { diff, .. } if diff.key == key) {
                    doc.asked.extend(hunks);
                    doc.take_words(words, cx);
                }
            });
        }))
    }

    /// Takes in hunks' changed words.
    pub(crate) fn take_words(&mut self, words: Vec<HunkWords>, cx: &mut Context<'_, Self>) {
        for hunk in words {
            for (side, lines) in [(Side::Old, hunk.old), (Side::New, hunk.new)] {
                for line in lines {
                    let ranges = line
                        .ranges
                        .iter()
                        .map(|range| range.start as usize..range.end as usize)
                        .collect();
                    slot_mut(&mut self.words, side).insert(line.line, ranges);
                }
            }
        }
        cx.notify();
    }

    /// The hunks a screen either side of `visible` covers that weren't
    /// asked for yet, as one range of their indices.
    fn hunks_near(&self, visible: Range<usize>) -> Option<Range<u32>> {
        let Content::Diff { diff, .. } = &self.content else {
            return None;
        };
        let screen = visible.len().max(1);
        let from = visible.start.saturating_sub(screen);
        let to = (visible.end + screen).min(self.rows.len());
        let mut found: Option<Range<u32>> = None;
        for row in from..to {
            let Some((side, line)) = self.line_at(row) else {
                continue;
            };
            let hunk = diff.hunks.iter().position(|hunk| match side {
                Side::Old => hunk.old.contains(&line),
                Side::New => hunk.new.contains(&line),
            });
            let Some(hunk) = hunk.and_then(|hunk| u32::try_from(hunk).ok()) else {
                continue;
            };
            if self.asked.contains(&hunk) {
                continue;
            }
            found = Some(found.map_or(hunk..hunk + 1, |range| {
                range.start.min(hunk)..range.end.max(hunk + 1)
            }));
        }
        found
    }
}
