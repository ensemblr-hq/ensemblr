//! Carries pure history changes to the view's scroller.

use gpui::{App, Context, Entity};

use super::{TICK, TaskView};
use crate::model::outputs::{self, OutputList};
use crate::model::rows::{Change, Edit, Facts, Fold, Measure, Row};
use crate::state::{presence::Presence, task::TaskModel};

/// Borrows the layout inputs from `model` and `presence` in `cx`.
fn facts<'a>(model: &Entity<TaskModel>, presence: &Entity<Presence>, cx: &'a App) -> Facts<'a> {
    let model = model.read(cx);
    let presence = presence.read(cx);
    Facts {
        timeline: model.timeline(),
        gone: presence.gone(),
        elsewhere: model.elsewhere_files(),
        files_revision: model.elsewhere_reads() + presence.flips(),
        shared: model.sharing().is_shared(),
        live: model.is_on_a_turn(),
        working: model.is_working(),
        language: ensemblr_ui::language::epoch(cx),
    }
}

impl TaskView {
    /// Follows the current Task in `cx`, applies its change, and redraws.
    pub(super) fn follow(&mut self, cx: &mut Context<'_, Self>) {
        let change = self.history.follow(&facts(&self.model, &self.presence, cx));
        let moved = change.moved;
        self.apply(change, cx);
        if moved {
            self.list_files(cx);
            self.tick_clock(cx);
        }
        cx.notify();
    }
    /// Flips `fold`, applies the resulting list change in `cx`, and redraws.
    pub(crate) fn toggle(&mut self, fold: Fold<'static>, cx: &mut Context<'_, Self>) {
        let change = self
            .history
            .toggle(fold, &facts(&self.model, &self.presence, cx));
        self.apply(change, cx);
        cx.notify();
    }
    /// Applies `change` to the scroller and cached message state in `cx`.
    fn apply(&mut self, change: Change, cx: &mut Context<'_, Self>) {
        if matches!(change.edit, Some(Edit::Reset(_))) {
            self.messages.clear();
            self.pointed.set(None);
            self.copied = None;
        }
        let edited = change.edit.is_some();
        self.rows.update(cx, |rows, cx| {
            match change.edit {
                Some(Edit::Reset(count)) => rows.reset(count, cx),
                Some(Edit::Splice(range, count)) => {
                    rows.splice(range, count, cx);
                }
                None => {}
            }
            match change.measure {
                Some(Measure::Row(index)) => {
                    rows.remeasure_items(index..index + 1, cx);
                }
                Some(Measure::All) => rows.remeasure(cx),
                None => {}
            }
        });
        if edited {
            self.tick_prompts(cx);
        }
    }
    /// Measures the rows selected by `shows` again in `cx`.
    pub(super) fn measure(&self, shows: fn(&Row) -> bool, cx: &mut Context<'_, Self>) {
        self.rows.update(cx, |rows, cx| {
            for (index, row) in self.history.rows().iter().enumerate() {
                if shows(row) {
                    rows.remeasure_items(index..index + 1, cx);
                }
            }
        });
    }
    /// Refreshes the Outputs and watched files from the Task in `cx`.
    fn list_files(&mut self, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
        let watched = outputs::watched(model.timeline(), model.elsewhere_files());
        let touches = outputs::touches(model.timeline());
        let listed = OutputList::of(
            model.timeline(),
            self.presence.read(cx).gone(),
            model.elsewhere_files(),
        );
        self.list_outputs(listed);
        self.presence
            .update(cx, |presence, cx| presence.watch(watched, touches, cx));
    }
    /// Keeps the working row's clock running only while the Task works in `cx`.
    fn tick_clock(&mut self, cx: &mut Context<'_, Self>) {
        let working = self.model.read(cx).is_working();
        if !working {
            self.ticking = None;
        } else if self.ticking.is_none() {
            self.ticking = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }));
        }
    }
}
