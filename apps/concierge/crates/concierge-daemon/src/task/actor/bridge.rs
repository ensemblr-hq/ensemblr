//! Messages from Ensemblr's agents in the Bridge Task (ADR 0124). One goes
//! as the user's message, its header in its text, when the Task is free.
//! While the Task works, waits for the user, or another Machine runs its
//! turn, it waits durably, shown with the held messages, and the
//! held ones go one per turn once the Task is free again. Stopping the
//! Task drops them with a notice; daemon shutdown preserves them.

use concierge_event::Recorded;
use concierge_protocol::{Failure, FailureKind, TaskStatus};

use super::held::quoted;
use super::sending::Outgoing;
use super::{Actor, Command, Slot};
use crate::store::StoreFailure;

/// Where an agent's own words start in what the Bridge Task is sent.
const BELOW_HEADER: &str = "\n---\n";

/// How many messages from Ensemblr a busy Task holds. Each one held is
/// shown, so the whole queue goes to every client on each change.
pub(crate) const HELD_MAX: usize = 100;

/// Refuses a message from Ensemblr when the Task holds [`HELD_MAX`]
/// already; Ensemblr hears why with its acknowledgement.
pub(crate) fn refuse_full(held: usize) -> Result<(), Failure> {
    if held < HELD_MAX {
        return Ok(());
    }
    Err(Failure::new(
        FailureKind::InvalidRequest,
        format!(
            "The Task holds {HELD_MAX} messages from Ensemblr already. Send it again once it \
             has taken some."
        ),
    ))
}

/// Checks `task` against the stored refusal boundary without waiting for its
/// actor, or for the reader a Task's history loads on. Returns admission or the
/// same refusal used by ordinary Task sends.
pub(crate) fn bridge_admission(
    shared: &std::sync::Arc<crate::registry::Shared>,
    task: concierge_core::TaskId,
) -> Result<(), Failure> {
    let machine = shared.store.machine();
    let (summary, sharing, unmapped) = shared
        .store
        .read_now(|reader| {
            let summary = reader.task(task)?;
            let unmapped = match &summary {
                Some(summary) => crate::sync::files::unmapped_in(reader, machine, &summary.task)?,
                None => Vec::new(),
            };
            Ok((summary, reader.sharing(task)?, unmapped))
        })
        .map_err(|error| {
            Failure::new(
                FailureKind::Internal,
                format!("Couldn't read this Task. ({})", super::describe(&error)),
            )
        })?;
    let summary = summary.ok_or_else(|| crate::registry::unknown_task(task))?;
    if summary.archived {
        return Err(super::sending::archived());
    }
    let home = shared.store.home_now(&concierge_store::Thing::Task(task));
    let me = shared.accounts.me_or_last(&shared.store, home);
    if super::sharing::view(&sharing, me).removed {
        let owner = sharing
            .owner
            .as_ref()
            .map_or_else(|| "Its owner".to_owned(), |owner| owner.email.to_string());
        return Err(super::sharing::removed_refusal(&owner));
    }
    let harness = summary.task.harness();
    if shared.lacks_harness(harness) {
        shared.look_for(harness);
        return Err(super::sharing::missing_harness_refusal(harness));
    }
    if !unmapped.is_empty() {
        return Err(super::remote::unmapped_refusal(&unmapped));
    }
    refuse_full(shared.ensemblr.messages.ids(task).len())
}

/// Failed Ensemblr calls and the single restart message for one running Harness.
#[derive(Debug, Default)]
pub(super) struct Restart {
    calls: std::collections::HashSet<String>,
    failed: bool,
    told: bool,
}

impl Restart {
    /// Clears the previous turn's calls and failures while retaining this Harness's notice latch.
    pub(super) fn begin_turn(&mut self) {
        *self = Self {
            told: self.told,
            ..Self::default()
        };
    }

    /// Whether this turn failed a call and `replaced`, the server the Harness was
    /// given isn't the one Ensemblr answers on now. A notice already sent to this
    /// Harness suppresses subsequent ones.
    fn needs_notice(&self, replaced: bool) -> bool {
        self.failed && !self.told && replaced
    }
}

/// The message a running Harness receives after its Ensemblr tools stop working.
const RESTART_MESSAGE: &str = "Ensemblr restarted, so its tools don't work for the rest of this turn. They come back with your next turn. Finish what you can without them and tell the user what is left.";

impl Actor {
    /// Schedules delivery for this Task when durable messages wait and it is free.
    pub(super) fn ensemblr_free(&mut self) {
        if !self.shared.ensemblr.messages.has_waiting(self.task.id())
            || self.bridge_release_due
            || self.busy_for_ensemblr()
        {
            return;
        }
        if let Some(me) = self.me.upgrade() {
            self.bridge_release_due = me.send(Command::ReleaseBridge).is_ok();
        }
    }

    /// Sends the oldest durable message when free, leaving busy Tasks' messages queued.
    pub(super) async fn release_bridge(&mut self) {
        self.bridge_release_due = false;
        self.held_changed();
        if self.busy_for_ensemblr() {
            return;
        }
        let Some(admission) = self.admit_held() else {
            return;
        };
        let Some((id, text)) = self.shared.ensemblr.messages.next(self.task.id()) else {
            return;
        };
        let mut outgoing = Outgoing::from_ensemblr(id, text);
        outgoing.admitted = Some(admission);
        self.send(outgoing).await;
        self.held_changed();
        self.refresh_held_work();
        self.ensemblr_free();
    }

    /// Settles this Task's durable messages with a drop notice, except during daemon shutdown.
    pub(super) async fn drop_held_bridge(&mut self) {
        if self.shared.is_stopping() {
            return;
        }
        let task = self.task.id();
        let recorded = self
            .shared
            .ensemblr
            .messages
            .settle_task(task, |held| {
                if held.is_empty() {
                    return Vec::new();
                }
                let notice = concierge_event::TaskActivity::Notice {
                    task,
                    text: dropped_notice(held),
                    remedy: None,
                };
                vec![notice.into()]
            })
            .await;
        let none_held = recorded.as_ref().is_ok_and(Vec::is_empty);
        self.take_settled(recorded).await;
        if !none_held {
            self.held_changed();
            self.refresh_held_work();
        }
    }

    /// Atomically settles `ids` with `events`, publishing their recorded history or logging failure.
    pub(super) async fn settle_bridge(
        &mut self,
        ids: &[String],
        events: Vec<concierge_event::Event>,
    ) {
        let recorded = self.shared.ensemblr.messages.settle(ids, events).await;
        self.take_settled(recorded).await;
    }

    /// Publishes what settling durable messages `recorded`, or logs why it failed.
    pub(super) async fn take_settled(&mut self, recorded: Result<Vec<Recorded>, StoreFailure>) {
        if let Err(error) = self.take_recorded(recorded).await {
            tracing::warn!(task = %self.task.id(), %error.message, "couldn't settle Ensemblr messages");
        }
    }

    /// Remembers Ensemblr tool call ids from `message` for failure correlation.
    pub(super) fn ensemblr_calls(&mut self, message: &ensemblr_harness::AssistantMessage) {
        for block in &message.message.content {
            if let ensemblr_harness::ContentBlock::ToolUse { id, name, .. } = block
                && is_ensemblr_tool(name)
            {
                self.ensemblr_restart.calls.insert(id.clone());
            }
        }
    }

    /// Records whether `message` reports a failed Ensemblr tool call.
    pub(super) fn ensemblr_results(&mut self, message: &ensemblr_harness::UserMessage) {
        for block in &message.message.content {
            if let ensemblr_harness::ContentBlock::ToolResult {
                tool_use_id,
                is_error,
                ..
            } = block
                && self.ensemblr_restart.calls.remove(tool_use_id)
                && *is_error
            {
                self.ensemblr_restart.failed = true;
            }
        }
    }

    /// Tells a working Harness once when a failed call coincides with another reachable server.
    pub(super) async fn tell_ensemblr_restart(&mut self) {
        let link = self.shared.ensemblr.link();
        let replaced = self
            .ensemblr
            .as_deref()
            .is_some_and(|attached| !attached.serves(&link));
        if self.shared.is_stopping()
            || !self.ensemblr_restart.needs_notice(replaced)
            || !self.has_turn()
            || !matches!(self.session, Slot::Running(_))
            || !matches!(link.state, concierge_protocol::EnsemblrState::Running)
        {
            return;
        }
        self.ensemblr_restart.told = true;
        self.notice("Ensemblr restarted. Its tools come back with the next turn.".into())
            .await;
        self.write_message(RESTART_MESSAGE).await;
    }

    /// Root protection narrows at once; endpoint changes wait for the turn.
    pub(super) async fn ensemblr_changed(&mut self) {
        let link = self.ensemblr_link.borrow_and_update().clone();
        let roots = self.shared.ensemblr.read_only_roots(&link);
        let narrowed = roots.iter().any(|root| {
            !self
                .ensemblr_roots
                .iter()
                .any(|before| root.starts_with(before))
        });
        let roots_changed = roots != self.ensemblr_roots;
        self.ensemblr_roots = roots;
        if narrowed {
            let stopped = self.stop_for_narrowing().await;
            self.narrowed(stopped, "Ensemblr's root protection changed")
                .await;
        } else if matches!(self.session, Slot::Running(_))
            && (roots_changed
                || self
                    .connectors
                    .ensemblr
                    .is_some_and(|started| started != link.generation))
        {
            self.stale.ensemblr = true;
        }
        self.tell_ensemblr_restart().await;
    }

    /// An explicit unknown or expired response to renewal leaves the
    /// running Harness's Task token unusable. It keeps a turn already in
    /// flight, but the actor replaces the Harness before another starts.
    /// So it does an idle Harness that got no token because asking for one
    /// failed.
    pub(super) fn ensemblr_lease_expired(&mut self) {
        let expired = self
            .ensemblr
            .as_deref()
            .is_some_and(crate::ensemblr::Attached::invalidated);
        let ask_again = self.connectors.ensemblr_retry
            && matches!(self.session, Slot::Running(_))
            && !self.is_working();
        if expired || ask_again {
            tracing::info!(task = %self.task.id(), expired, "the Harness has no usable Ensemblr token; it starts again before the next turn");
            self.stale.ensemblr = true;
        }
    }

    /// Whether a message from Ensemblr waits rather than starting a turn.
    fn busy_for_ensemblr(&self) -> bool {
        self.is_working()
            || self.preparing.is_some()
            || !self.held_remote.is_empty()
            || self.turn.stop_by.is_some()
            || self.stop_hold.winding_down()
            || self.status.awaits_user()
            || matches!(self.status, TaskStatus::Elsewhere { .. })
    }
}

/// Recognizes the Ensemblr server's tool `name`, including Codex's namespace collision suffix.
fn is_ensemblr_tool(name: &str) -> bool {
    let prefix = ensemblr_harness::mcp_tool_prefix(concierge_core::ENSEMBLR_CONNECTOR);
    let tool = name.strip_prefix(&prefix).or_else(|| {
        let stem = prefix.strip_suffix("__")?;
        let suffix = name.strip_prefix(stem)?.strip_prefix('_')?;
        let (hash, tool) = suffix.split_once("__")?;
        (hash.len() == 12 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(tool)
    });
    tool.is_some_and(|tool| !tool.is_empty() && !tool.contains("__"))
}

/// An agent's own words in `text`, without the header.
fn words(text: &str) -> &str {
    text.split_once(BELOW_HEADER)
        .map_or(text, |(_, words)| words)
}

/// What the Task's history says of messages from Ensemblr that were dropped.
fn dropped_notice(held: &[String]) -> String {
    let quotes: Vec<String> = held.iter().map(|text| quoted(words(text), 0)).collect();
    if held.len() == 1 {
        format!(
            "A message from Ensemblr was dropped: {}.",
            quotes.join(", ")
        )
    } else {
        format!(
            "{} messages from Ensemblr were dropped: {}.",
            held.len(),
            quotes.join(", ")
        )
    }
}

/// What the Task's history says of a held message from Ensemblr that
/// couldn't be sent, for `reason`.
pub(super) fn unsent_notice(text: &str, reason: &str) -> String {
    format!(
        "A message from Ensemblr wasn't sent: {reason} It said {}.",
        quoted(words(text), 0)
    )
}

#[cfg(test)]
mod tests {
    use super::{HELD_MAX, dropped_notice, refuse_full, unsent_notice};

    const SENT: &str = "Message from Ensemblr (reason: done)\n\
                        Workspace \"api\" (ws-1) in Project \"api\" · a terminal\n---\nAll green";

    #[test]
    fn a_new_turn_forgets_old_ensemblr_failures_without_rearming_its_harness_note() {
        for told in [false, true] {
            let mut restart = super::Restart {
                calls: ["previous-turn-call".to_owned()].into_iter().collect(),
                failed: true,
                told,
            };
            assert!(!restart.needs_notice(false));
            restart.begin_turn();
            assert!(!restart.needs_notice(true));
            assert!(restart.calls.is_empty());
            restart.failed = true;
            assert_eq!(restart.needs_notice(true), !told);
        }
    }

    #[test]
    fn ensemblr_tool_names_from_claude_codex_and_pi_are_recognized() {
        let prefix = ensemblr_harness::mcp_tool_prefix(concierge_core::ENSEMBLR_CONNECTOR);
        for name in [
            format!("{prefix}ensemblr_list_projects"),
            "mcp__ensemblr_a6b5c4d3e2f1__ensemblr_get_workspace".into(),
            "mcp__ensemblr__ensemblr_message_concierge".into(),
        ] {
            assert!(super::is_ensemblr_tool(&name), "{name}");
        }
        for name in [
            "mcp__other__ensemblr_list_projects",
            "mcp__ensemblr__other__write",
            "mcp__ensemblr__",
            "mcp__ensemblr_zzzzzzzzzzzz__ensemblr_get_workspace",
        ] {
            assert!(!super::is_ensemblr_tool(name), "{name}");
        }
    }

    #[test]
    fn a_busy_task_holds_messages_from_ensemblr_up_to_its_limit_and_refuses_the_next() {
        assert!(refuse_full(0).is_ok());
        assert!(refuse_full(HELD_MAX - 1).is_ok());
        assert!(refuse_full(HELD_MAX).is_err());
    }

    #[test]
    fn a_dropped_message_is_quoted_by_the_agents_words() {
        assert_eq!(
            dropped_notice(&[SENT.to_owned()]),
            "A message from Ensemblr was dropped: “All green”."
        );
        assert_eq!(
            dropped_notice(&[SENT.to_owned(), SENT.to_owned()]),
            "2 messages from Ensemblr were dropped: “All green”, “All green”."
        );
    }

    #[test]
    fn an_unsent_message_says_why_and_what_it_said() {
        assert_eq!(
            unsent_notice(SENT, "This Task is archived."),
            "A message from Ensemblr wasn't sent: This Task is archived. It said \
             “All green”."
        );
    }
}
