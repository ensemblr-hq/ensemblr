//! What the snapshot scenes seed that no daemon is there to answer: the
//! open popover, its selected task and the tail it read, and a move to the
//! background on its way.

use ensemblr_client::BackgroundOutput;
use gpui::Context;

use super::{ActivityPopover, SessionTimeline};

impl SessionTimeline {
    /// Shows the move of each of `calls` as asked for and unanswered.
    pub(crate) fn seed_moves(&mut self, calls: &[&str]) {
        let calls = calls.iter().map(|call| (*call).to_owned());
        self.activity.ui.moves.extend(calls);
    }

    /// Opens the background popover on `task` with its output shown: the
    /// tail `output` once read, or none while the first read is out.
    pub(crate) fn seed_background_detail(
        &mut self,
        task: &str,
        output: Option<BackgroundOutput>,
        cx: &mut Context<'_, Self>,
    ) {
        self.activity.selected_run = self.background_task(task).map(|row| row.run.clone());
        let ui = &mut self.activity.ui;
        ui.popover = Some(ActivityPopover::Background);
        ui.selected = Some(task.to_owned());
        ui.output_shown = true;
        ui.output = output;
        cx.notify();
    }
}
