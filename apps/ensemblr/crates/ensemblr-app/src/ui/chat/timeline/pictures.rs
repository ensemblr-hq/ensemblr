//! The pictures image reads show (ADR 0132): an opened read's line asks
//! the shared [`ReadPictures`] for its picture, which finds it through the
//! timeline's resolver, so the daemon decides what may show. Each read's
//! raw Details open under its picture here.

use std::collections::HashSet;

use ensemblr_ui::timeline::read_pictures::shown_when_open;
use ensemblr_ui::timeline::{CallState, Entry, Id, Line, ReadPictures};
use gpui::{App, AppContext as _, Context, Entity, SharedString, Subscription};

use super::TimelineView;
use crate::state::chat::timeline::SessionTimeline;

/// What a timeline's image reads show.
pub(super) struct Pictures {
    found: Option<(Entity<ReadPictures>, Subscription)>,
    /// The reads whose raw Details are open, by line.
    details: HashSet<SharedString>,
    /// Counts each picture found and each Details opened or folded, so
    /// the lines are laid out again.
    pub(super) revision: u64,
}

impl Pictures {
    /// The pictures of `timeline`'s reads, through its resolver; none
    /// without one, where each read keeps its quiet line.
    pub(super) fn new(
        timeline: &Entity<SessionTimeline>,
        cx: &mut Context<'_, TimelineView>,
    ) -> Self {
        let found = timeline.read(cx).media().map(|media| {
            let pictures = cx.new(|cx| ReadPictures::new(media, cx));
            let watch = cx.observe(&pictures, |view, _, cx| {
                view.pictures.revision += 1;
                cx.notify();
            });
            (pictures, watch)
        });
        Self {
            found,
            details: HashSet::new(),
            revision: 0,
        }
    }

    /// Opens or folds the raw Details of the read on line `id`.
    pub(super) fn toggle_details(&mut self, id: &Id) {
        if !self.details.remove(&id.key) {
            self.details.insert(id.key.clone());
        }
        self.revision += 1;
    }

    /// `lines` with each image read's picture: found once its line is
    /// open and the read finished, and its Details as the user left them.
    pub(super) fn show(&self, lines: Vec<Line>, cx: &mut App) -> Vec<Line> {
        let Some((pictures, _)) = &self.found else {
            return lines;
        };
        lines
            .into_iter()
            .map(|line| {
                let Line {
                    id,
                    step,
                    compact,
                    entry,
                } = line;
                let entry = match entry {
                    Entry::Tool(mut call) => {
                        if let (Some(image), Some(file)) = (call.image.as_mut(), &call.file) {
                            let open = call.open && call.state == CallState::Done;
                            image.shown = shown_when_open(pictures, (&id.key, file), open, cx);
                            image.details_open = self.details.contains(&id.key);
                        }
                        Entry::Tool(call)
                    }
                    entry => entry,
                };
                Line {
                    id,
                    step,
                    compact,
                    entry,
                }
            })
            .collect()
    }
}
