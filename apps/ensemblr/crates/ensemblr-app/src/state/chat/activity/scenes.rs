//! What the snapshot scenes seed that no daemon is there to answer: the
//! open popover, its selected task and the tail it read.

use ensemblr_client::BackgroundOutput;
use gpui::Context;

use super::{ActivityPopover, SessionTimeline};

impl SessionTimeline {
    /// Opens the background popover on `task` with its output shown: the
    /// tail `output` once read, or none while the first read is out.
    pub(crate) fn seed_background_detail(
        &mut self,
        task: &str,
        output: Option<BackgroundOutput>,
        cx: &mut Context<'_, Self>,
    ) {
        let ui = &mut self.activity.ui;
        ui.popover = Some(ActivityPopover::Background);
        ui.selected = Some(task.to_owned());
        ui.output_shown = true;
        ui.output = output;
        cx.notify();
    }

    /// Keeps what the tasks `named` were called, as the Started and Ended
    /// rows name them after the tasks left the list.
    pub(crate) fn seed_background_titles(&mut self, named: &[(&str, &str)]) {
        for (id, title) in named {
            self.activity
                .titles
                .insert((*id).to_owned(), (*title).to_owned());
        }
    }
}
