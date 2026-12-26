//! The room the composer takes and leaves: what it measured, what it tells
//! the Main window to keep, and what is free above it.

use gpui::Context;

use super::{ABOVE, ComposerHeight, ComposerView, parts};
use crate::model::chat::TabKey;
use crate::ui::chat::timeline::empty;

impl ComposerView {
    /// Says how tall it drew, when that changed.
    pub(super) fn measured(&mut self, height: f32, width: f32, cx: &mut Context<'_, Self>) {
        if (self.width - width).abs() > 0.5 {
            self.width = width;
            cx.notify();
        }
        self.height = height;
        self.report(cx);
    }

    /// Tells the Main window the room to keep, when that changed: the
    /// composer's own. Its popups float over the timeline.
    fn report(&mut self, cx: &mut Context<'_, Self>) {
        let now = ComposerHeight {
            height: self.height,
        };
        let same = self
            .reported
            .is_some_and(|was| (was.height - now.height).abs() <= 0.5);
        if !same {
            self.reported = Some(now);
            cx.emit(now);
        }
    }

    /// The room the tray has now.
    pub(super) const fn tray_room(&self) -> parts::TrayRoom {
        parts::TrayRoom {
            width: self.width,
            open: self.tray_open,
        }
    }

    /// Shows every tray card, or the first two rows again.
    pub(super) fn toggle_tray(&mut self, cx: &mut Context<'_, Self>) {
        self.tray_open = !self.tray_open;
        cx.notify();
    }

    /// Keeps the column's height, for the popup, when that changed.
    pub(super) fn column_measured(&mut self, height: f32, cx: &mut Context<'_, Self>) {
        if (self.column - height).abs() > 0.5 {
            self.column = height;
            cx.notify();
        }
    }

    /// The room between the top of the chat's column and the composer: 0
    /// until both were measured. Over a draft's centred heading, the
    /// popup may cover the heading.
    pub(super) fn room_above(&self) -> f32 {
        if self.column <= 0. || self.height <= 0. {
            return 0.;
        }
        let below = self.column - (self.height - ABOVE);
        match self.heading_room() {
            Some(heading) => centred_room(below, heading),
            None => below,
        }
    }

    /// The heading's room, when the composer centres a draft tab's heading
    /// over itself: a draft tab, and room for the pair. Measured first.
    pub(super) fn heading_room(&self) -> Option<f32> {
        let draft = matches!(self.tab, TabKey::Draft(_));
        let fits = self.column > 0.
            && self.height > 0.
            && self.height - ABOVE + empty::HEADING_ROOM <= self.column;
        (draft && fits).then_some(empty::HEADING_ROOM)
    }
}

/// The room above a composer centred with a heading of `heading` px over
/// it, where `free` px of the column are left once the composer drew: half
/// the free room around the pair, and the heading's.
fn centred_room(free: f32, heading: f32) -> f32 {
    (free - heading) / 2. + heading
}
