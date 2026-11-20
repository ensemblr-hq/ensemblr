//! Every prompt of the timeline's Session, past its window too
//! (`ReadPrompts`): read when the feed opens or catches up, and again
//! whenever a new prompt is recorded, for the rail to tick. A jump to a
//! prompt the window doesn't hold opens the window at it, a page from it
//! on, and scrolls it to the top once that page is in.

use ensemblr_client::{SessionChange, TimelinePrompt};
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use gpui::Context;

use super::{Asked, SessionTimeline, TimelineFeed};

impl SessionTimeline {
    /// Every prompt of its Session the daemon told of, oldest first.
    pub(crate) fn prompts(&self) -> &[TimelinePrompt] {
        &self.prompts
    }

    /// Takes `prompts` as the daemon's list.
    pub(super) fn take_prompts(&mut self, prompts: Vec<TimelinePrompt>) {
        if prompts != self.prompts {
            self.prompts = prompts;
            self.revision += 1;
        }
    }

    /// The rail's jump to the prompt `seq`: scrolls to its row when the
    /// window holds it, else opens the window at it.
    pub(crate) fn open_at(&mut self, seq: TimelineSeq, cx: &mut Context<'_, Self>) {
        if let Some(row) = self.row_index(seq) {
            self.scroll_to_row(row, cx);
            return;
        }
        self.read(Asked::At(seq), cx);
        cx.notify();
    }

    /// After a page opened the window at a prompt: scrolls it to the top.
    pub(super) fn land(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(row) = self.landing.take().and_then(|seq| self.row_index(seq)) {
            self.scroll_to_row(row, cx);
        }
    }

    /// Reads its Session's prompts again, when `feed` may have changed
    /// them; without a client (a test's timeline) it reads nothing.
    pub(super) fn read_prompts_for(&mut self, feed: &TimelineFeed, cx: &mut Context<'_, Self>) {
        if !brings_prompts(feed) {
            return;
        }
        let (Some(client), Some(io)) = (self.client.clone(), self.io.as_ref()) else {
            return;
        };
        let session = self.session;
        let read = io.run(async move { client.read_prompts(session).await });
        self.reading_prompts = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _gone = this.update(cx, |timeline, cx| {
                timeline.reading_prompts = None;
                match read {
                    Some(Ok(prompts)) => {
                        timeline.take_prompts(prompts);
                        cx.notify();
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, session = %timeline.session, "the timeline's prompts couldn't be read");
                    }
                    None => {}
                }
            });
        }));
    }
}

/// Whether `feed` may change the Session's prompts: the feed opened or
/// caught up, or a prompt was recorded.
fn brings_prompts(feed: &TimelineFeed) -> bool {
    match feed {
        TimelineFeed::View(_) => true,
        TimelineFeed::Changes(changes) => changes.iter().any(|change| {
            matches!(
                change,
                SessionChange::Entry { entry, .. }
                    if entry.parent_call.is_none()
                        && matches!(entry.kind, EntryKind::UserPrompt { .. })
            )
        }),
        TimelineFeed::Page(_) | TimelineFeed::Failed(_) | TimelineFeed::PageFailed(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ClientError, SessionChange};
    use ensemblr_core::timeline::TimelineEntry;

    use super::super::TimelineFeed;
    use super::super::tests::{prompt, text, view};
    use super::brings_prompts;

    fn changes(entries: Vec<TimelineEntry>) -> TimelineFeed {
        TimelineFeed::Changes(
            entries
                .into_iter()
                .map(|entry| SessionChange::Entry {
                    entry,
                    completes: None,
                })
                .collect(),
        )
    }

    #[test]
    fn the_prompts_are_read_again_on_a_view_or_a_new_top_level_prompt_only() {
        assert!(brings_prompts(&view(Vec::new(), Vec::new(), false)));
        assert!(brings_prompts(&changes(vec![
            text(1, "hi"),
            prompt(2, "go")
        ])));
        let sub_agents = TimelineEntry {
            parent_call: Some("call-1".to_owned()),
            ..prompt(3, "a sub-agent's brief")
        };
        assert!(!brings_prompts(&changes(vec![sub_agents])));
        assert!(!brings_prompts(&changes(vec![text(4, "an answer")])));
        assert!(!brings_prompts(&TimelineFeed::Failed(
            ClientError::Disconnected
        )));
    }
}
