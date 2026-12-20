//! `ensemblr session list|open|send|stop|close|log|branch|approve|deny`,
//! `ensemblr harness list` and `ensemblr model list` (phase 6, plan §3.16).
//! A Session is named by its tab's name, its id, or the start of its id.

use std::fmt::Write as _;
use std::path::PathBuf;

use clap::Subcommand;
use ensemblr_client::{
    AttachmentSource, Client, ClientError, Failure, HarnessInfo, NewSession, Readiness,
    SessionChange, SessionEvent, SessionState, SessionSubscription, SessionSummary, SessionView,
    TimelinePage,
};
use ensemblr_core::attachment::Attachment;
use ensemblr_core::catalogue::Catalogue;
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::ApprovalAnswer;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};
use ensemblr_core::{SessionId, ThinkingLevel};

use crate::refs::{SessionRef, WorkspaceRef};
use crate::render::visible;
use crate::{CliError, json, out};

/// What to do with Sessions.
#[derive(Debug, Subcommand)]
pub(crate) enum SessionCommand {
    /// List every Session.
    List {
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Open a Session in a live Workspace. The model picks its Harness.
    Open {
        /// The Workspace: a name, an id, or the start of an id.
        workspace: WorkspaceRef,
        /// The model, as `ensemblr model list` names it; config.json's
        /// default without it.
        #[arg(long)]
        model: Option<String>,
        /// The thinking level: low, medium, high, xhigh or max.
        #[arg(long, value_parser = thinking)]
        thinking: Option<ThinkingLevel>,
        /// The first message.
        #[arg(short = 'm', long = "message", value_name = "TEXT")]
        message: Option<String>,
        /// Open the Session in AFK mode, before its first turn.
        #[arg(long, conflicts_with = "plan")]
        afk: bool,
        /// Open the Session in Plan Mode, before its first turn.
        #[arg(long)]
        plan: bool,
        /// Print the Session as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Send a Session a message. While a turn runs it Steers, waits in the
    /// queue or is refused, as config.json says.
    Send {
        /// The Session.
        session: SessionRef,
        /// The message.
        text: String,
        /// Send it into the turn that runs, whatever config.json says.
        #[arg(long)]
        steer: bool,
        /// Print what the Session says until its turn ends.
        #[arg(long)]
        wait: bool,
        /// Attach a file or folder, pinned before the message: one of the
        /// Workspace's is referenced, any other file stored. Repeatable.
        #[arg(long, value_name = "PATH")]
        attach: Vec<PathBuf>,
    },
    /// Stop the turn a Session runs; its queue is held.
    Stop {
        /// The Session.
        session: SessionRef,
    },
    /// Close a Session: its Harness stops and its queue is dropped.
    Close {
        /// The Session.
        session: SessionRef,
    },
    /// Print a Session's timeline, newest last.
    Log {
        /// The Session.
        session: SessionRef,
        /// Only entries before this one.
        #[arg(long, value_name = "SEQ")]
        before: Option<u64>,
        /// The most entries.
        #[arg(long, default_value_t = 100)]
        limit: u32,
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Branch a Session at one of its prompts: a new Session that keeps
    /// everything before it.
    Branch {
        /// The Session.
        session: SessionRef,
        /// The prompt's entry, as `ensemblr session log` numbers it.
        seq: u64,
    },
    /// Allow a permission request.
    Approve {
        /// The Session.
        session: SessionRef,
        /// The request, as the Session names it.
        request: String,
        /// Allow calls like it for the rest of the Session.
        #[arg(long)]
        for_session: bool,
    },
    /// Deny a permission request.
    Deny {
        /// The Session.
        session: SessionRef,
        /// The request.
        request: String,
    },
}

/// A thinking level from its word.
fn thinking(word: &str) -> Result<ThinkingLevel, String> {
    ThinkingLevel::from_word(word)
        .ok_or_else(|| format!("{word:?} isn't one of low, medium, high, xhigh, max"))
}

/// Carries out a `session` command.
///
/// # Arguments
///
/// * `client` - the connected daemon client.
/// * `command` - the selected `session` subcommand.
///
/// # Returns
///
/// `Ok(())` after the command's output is written.
///
/// # Errors
///
/// A [`CliError`] when the Session or Workspace lookup fails, the daemon
/// refuses or can't be reached, or the output can't be written.
pub(crate) async fn session(client: &Client, command: SessionCommand) -> Result<(), CliError> {
    match command {
        SessionCommand::List { json } => {
            let subscription = client.subscribe_workspaces().await?;
            let sessions = subscription.sessions();
            if json {
                out(&json::pretty(&sessions)?)
            } else {
                out(&session_table(sessions))
            }
        }
        SessionCommand::Open {
            workspace,
            model,
            thinking,
            message,
            afk,
            plan,
            json,
        } => {
            let new = NewSession {
                prompt_id: None,
                id: None,
                workspace: workspace.resolve(client).await?,
                model,
                thinking,
                prompt: message.map(Message::text),
                modes: opening_modes(afk, plan),
                linked: Vec::new(),
                worktree: None,
            };
            let summary = client.open_session(new).await?;
            if json {
                out(&json::pretty(&summary)?)
            } else {
                out(&session_line(&summary))
            }
        }
        SessionCommand::Send {
            session,
            text,
            steer,
            wait,
            attach,
        } => {
            let id = session.resolve(client).await?;
            let message = Message {
                tray: attached(client, id, attach).await?,
                ..Message::text(text)
            };
            send(client, id, message, steer, wait).await
        }
        SessionCommand::Log {
            session,
            before,
            limit,
            json,
        } => log(client, session, before, limit, json).await,
        command => act(client, command).await,
    }
}

/// Prints one page of a Session's timeline.
///
/// # Arguments
///
/// * `client` - The connected daemon client.
/// * `session` - The Session to read.
/// * `before` - Only entries older than this sequence number, or `None` for the newest.
/// * `limit` - How many entries at most.
/// * `json` - Print the page as JSON instead of one line per entry.
///
/// # Errors
///
/// Returns the daemon's refusal, or any failure writing the page.
async fn log(
    client: &Client,
    session: SessionRef,
    before: Option<u64>,
    limit: u32,
    json: bool,
) -> Result<(), CliError> {
    let id = session.resolve(client).await?;
    let page = client
        .read_timeline(id, before.map(TimelineSeq), limit)
        .await?;
    if json {
        out(&json::pretty(&page)?)
    } else {
        out(&page.entries.iter().map(entry_line).collect::<String>())
    }
}

/// The modes a Session opens in: none unless `--afk` or `--plan` asked for one.
const fn opening_modes(afk: bool, plan: bool) -> Option<SessionModes> {
    if afk || plan {
        Some(SessionModes { plan, afk })
    } else {
        None
    }
}

/// Stops, closes, branches or answers, and says so on standard error.
async fn act(client: &Client, command: SessionCommand) -> Result<(), CliError> {
    match command {
        SessionCommand::Stop { session } => {
            client
                .interrupt_session(session.resolve(client).await?)
                .await?;
            eprintln!("Stopped the turn; the queue is held.");
        }
        SessionCommand::Close { session } => {
            let dropped = client.close_session(session.resolve(client).await?).await?;
            eprintln!("Closed the Session; {dropped} queued messages went with it.");
        }
        SessionCommand::Branch { session, seq } => {
            let id = session.resolve(client).await?;
            let branch = client.branch_session(id, TimelineSeq(seq)).await?;
            out(&session_line(&branch))?;
        }
        SessionCommand::Approve {
            session,
            request,
            for_session,
        } => {
            let answer = if for_session {
                ApprovalAnswer::AllowForSession
            } else {
                ApprovalAnswer::Allow
            };
            let id = session.resolve(client).await?;
            client.answer_approval(id, &request, answer).await?;
            eprintln!("Allowed.");
        }
        SessionCommand::Deny { session, request } => {
            let id = session.resolve(client).await?;
            client
                .answer_approval(id, &request, ApprovalAnswer::Deny)
                .await?;
            eprintln!("Denied.");
        }
        SessionCommand::List { .. }
        | SessionCommand::Open { .. }
        | SessionCommand::Send { .. }
        | SessionCommand::Log { .. } => {}
    }
    Ok(())
}

/// Sends a message, and with `wait` prints what the Session says until
/// its turn ends, or it waits for an answer.
async fn send(
    client: &Client,
    id: SessionId,
    message: Message,
    steer: bool,
    wait: bool,
) -> Result<(), CliError> {
    let mut subscription = if wait {
        Some(client.subscribe_session(id).await?)
    } else {
        None
    };
    // Read before sending, so the prompt comes after it.
    let printed = match &subscription {
        Some(subscription) => last_before(client, id, subscription.view()).await?,
        None => None,
    };
    let how = if steer { SendHow::Steer } else { SendHow::Auto };
    let disposition = client.send(id, message, how).await?;
    eprintln!("{}", disposition_text(disposition));
    match subscription.as_mut() {
        Some(subscription) if disposition != Disposition::Queue => {
            print_turn(client, id, subscription, printed).await
        }
        _ => Ok(()),
    }
}

/// The Session's last entry: the view's, or the store's when its tail is
/// empty but older entries are there (a daemon restarted, a tail let go).
async fn last_before(
    client: &Client,
    id: SessionId,
    view: &SessionView,
) -> Result<Option<TimelineSeq>, CliError> {
    if let Some(entry) = view.entries.last() {
        return Ok(Some(entry.seq));
    }
    if !view.earlier {
        return Ok(None);
    }
    let latest = client.read_timeline(id, None, 1).await?;
    Ok(latest.entries.last().map(|entry| entry.seq))
}

/// `paths`, attached for `session`'s Workspace: a path of its worktree is
/// referenced where it is; the daemon refuses any other as a Workspace
/// path, and then stores it or references it as a file from outside.
async fn attached(
    client: &Client,
    session: SessionId,
    paths: Vec<PathBuf>,
) -> Result<Vec<Attachment>, CliError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let summaries = client.subscribe_workspaces().await?;
    let workspace = summaries
        .sessions()
        .iter()
        .find(|summary| summary.id == session)
        .map(|summary| summary.workspace)
        .ok_or_else(|| CliError::Usage("that Session has gone".to_owned()))?;
    let mut tray = Vec::with_capacity(paths.len());
    for path in paths {
        let path = std::path::absolute(&path).map_err(|source| CliError::Path { path, source })?;
        let attachment = match client.attach_path(workspace, path.clone()).await {
            Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "path" => {
                let source = AttachmentSource::External {
                    path,
                    remove_after: false,
                };
                client.store_attachment(workspace, source).await?
            }
            attached => attached?,
        };
        tray.push(attachment);
    }
    Ok(tray)
}

/// Prints what the Session says until its turn ends, or it waits for an
/// answer.
async fn print_turn(
    client: &Client,
    id: SessionId,
    subscription: &mut SessionSubscription,
    printed: Option<TimelineSeq>,
) -> Result<(), CliError> {
    let mut turn = Turn {
        printed,
        ..Turn::default()
    };
    loop {
        match subscription.next().await? {
            SessionEvent::Changes(changes) => {
                for change in changes {
                    if let Some(state) = turn.change(change)? {
                        return turn.result(state);
                    }
                }
            }
            // A feed that fell behind lost its changes; the view holds the
            // newest entries they carried, the store the ones before.
            SessionEvent::Resync(view) | SessionEvent::Resubscribed(view) => {
                if view.earlier {
                    let until = view.entries.first().map(|entry| entry.seq);
                    catch_up(&mut turn, until, |after| {
                        client.read_timeline_after(id, after, CATCH_UP_PAGE)
                    })
                    .await?;
                }
                for entry in view.entries {
                    turn.entry(&entry)?;
                }
                if stops_waiting(view.summary.state, turn.started) {
                    return turn.result(view.summary.state);
                }
            }
            SessionEvent::Disconnected => {}
        }
    }
}

/// Prints the entries after the last one printed and before `until`, the
/// first of a resync's view, which keeps only the newest: those after it
/// come with the updates after the view, beside the state they lead to.
async fn catch_up<Read, Page>(
    turn: &mut Turn,
    until: Option<TimelineSeq>,
    mut read: Read,
) -> Result<(), CliError>
where
    Read: FnMut(TimelineSeq) -> Page,
    Page: Future<Output = Result<TimelinePage, ClientError>>,
{
    let before_until = |entry: &&TimelineEntry| until.is_none_or(|until| entry.seq < until);
    loop {
        // Seqs start at 1: nothing printed reads from the first.
        let after = turn.printed.unwrap_or(TimelineSeq(0));
        let page = read(after).await?;
        for entry in page.entries.iter().take_while(before_until) {
            turn.entry(entry)?;
        }
        let reached = page.entries.iter().any(|entry| !before_until(&entry));
        if reached || !page.more_after || turn.printed <= Some(after) {
            return Ok(());
        }
    }
}

/// The entries one page of [`catch_up`] asks for.
const CATCH_UP_PAGE: u32 = 256;

/// What `--wait` has seen of the turn.
#[derive(Debug, Default)]
struct Turn {
    /// It began: an entry other than the prompt, or a state not idle.
    started: bool,
    /// It ended in a failure entry: an interrupted turn idles all the same.
    failed: bool,
    /// The last entry printed, or the last one before the wait.
    printed: Option<TimelineSeq>,
}

impl Turn {
    /// Prints `change` if it is an entry. `Some(state)` is the state
    /// `--wait` ended in; `None` means it goes on.
    fn change(&mut self, change: SessionChange) -> Result<Option<SessionState>, CliError> {
        match change {
            SessionChange::Entry { entry, .. } => {
                self.entry(&entry)?;
                Ok(None)
            }
            SessionChange::Summary { summary } => {
                self.started |= !waits_for_nothing(summary.state);
                Ok(stops_waiting(summary.state, self.started).then_some(summary.state))
            }
            _ => Ok(None),
        }
    }

    /// Prints `entry`, unless it was printed or came before the wait.
    fn entry(&mut self, entry: &TimelineEntry) -> Result<(), CliError> {
        if self.printed.is_some_and(|printed| entry.seq <= printed) {
            return Ok(());
        }
        self.printed = Some(entry.seq);
        self.started |= !matches!(entry.kind, EntryKind::UserPrompt { .. });
        self.failed |= matches!(entry.kind, EntryKind::Failure { .. });
        match &entry.kind {
            EntryKind::Text { text, .. } => out(&format!("{}\n", visible(text))),
            _ => out(&entry_line(entry)),
        }
    }

    /// How `--wait` ended: a failed or stopped turn, or a Session closed
    /// under it, is a failed command, exit 1.
    fn result(&self, state: SessionState) -> Result<(), CliError> {
        if self.failed || matches!(state, SessionState::Failed { .. } | SessionState::Closed) {
            Err(CliError::Failed(
                "the Session's turn failed or was stopped".to_owned(),
            ))
        } else {
            Ok(())
        }
    }
}

/// `ensemblr harness list`.
pub(crate) async fn harnesses(client: &Client, json: bool) -> Result<(), CliError> {
    let harnesses = client.list_harnesses().await?;
    if json {
        out(&json::pretty(&harnesses)?)
    } else {
        out(&harness_table(&harnesses))
    }
}

/// `ensemblr model list`.
pub(crate) async fn models(client: &Client, json: bool) -> Result<(), CliError> {
    let catalogue = client.list_models().await?;
    if json {
        out(&json::pretty(&catalogue)?)
    } else {
        out(&model_table(&catalogue))
    }
}

/// Whether a Session in `state` runs no turn.
const fn waits_for_nothing(state: SessionState) -> bool {
    matches!(
        state,
        SessionState::Idle | SessionState::Failed { .. } | SessionState::Closed
    )
}

/// Whether `--wait` is done: the turn that `started` ended, it waits for
/// the user, who answers with another command, or the Session closed and
/// runs no turn again.
const fn stops_waiting(state: SessionState, started: bool) -> bool {
    matches!(
        state,
        SessionState::AwaitingApproval
            | SessionState::AwaitingAnswer
            | SessionState::AwaitingPlanReview
            | SessionState::Closed
    ) || (started && waits_for_nothing(state))
}

fn disposition_text(disposition: Disposition) -> &'static str {
    match disposition {
        Disposition::Start => "Sent; a turn started.",
        Disposition::Steer => "Sent into the turn that runs.",
        Disposition::Queue => "Queued for the next turn.",
        Disposition::Refuse => "Refused: a turn runs.",
    }
}

/// One Session's line: id, Harness, model, state, name.
fn session_line(session: &SessionSummary) -> String {
    format!(
        "{}  {}  {}  {}  {}\n",
        session.id,
        session.harness.word(),
        visible(session.model.as_deref().unwrap_or("default")),
        state_word(session.state),
        visible(session.name.as_deref().unwrap_or_default()),
    )
}

fn session_table(sessions: &[SessionSummary]) -> String {
    if sessions.is_empty() {
        return "No Sessions yet. Open one with `ensemblr session open <WORKSPACE>`.\n".to_owned();
    }
    sessions.iter().map(session_line).collect()
}

const fn state_word(state: SessionState) -> &'static str {
    match state {
        SessionState::Starting => "starting",
        SessionState::Running => "running",
        SessionState::AwaitingApproval => "awaiting-approval",
        SessionState::AwaitingAnswer => "awaiting-answer",
        SessionState::AwaitingPlanReview => "awaiting-plan-review",
        SessionState::Idle => "idle",
        SessionState::Failed { .. } => "failed",
        SessionState::Closed => "closed",
    }
}

/// One entry's line: its place, its turn, and what it says, cut short.
fn entry_line(entry: &TimelineEntry) -> String {
    let said = match &entry.kind {
        EntryKind::UserPrompt { text, .. } => format!("you: {text}"),
        EntryKind::Text { text, .. } => text.clone(),
        EntryKind::Thinking { .. } => "(thinking)".to_owned(),
        EntryKind::ToolCall { tool, .. } => format!("{tool} …"),
        EntryKind::ToolResult { is_error, .. } => {
            (if *is_error { "→ failed" } else { "→ done" }).to_owned()
        }
        EntryKind::ApprovalRequested { request, tool, .. } => {
            format!("asks to run {tool}: `ensemblr session approve <SESSION> {request}`")
        }
        EntryKind::QuestionAsked { request, .. } => format!("asks Questions ({request})"),
        EntryKind::Failure { failure, .. } => format!("failed: {failure:?}"),
        other => other.code().replace('_', " "),
    };
    let first = said.lines().next().unwrap_or_default();
    format!(
        "{:>5}  {:>3}  {}\n",
        entry.seq.0,
        entry.turn,
        visible(first)
    )
}

/// `harness list`: each Harness and whether it runs.
fn harness_table(harnesses: &[HarnessInfo]) -> String {
    harnesses.iter().fold(String::new(), |mut table, info| {
        let readiness = match &info.readiness {
            Readiness::Ready { version, .. } => format!("ready {}", visible(version)),
            other => format!("{other:?}"),
        };
        let program = info
            .program
            .as_ref()
            .map(|path| visible(&path.display().to_string()))
            .unwrap_or_default();
        // Writing to a String can't fail.
        let _infallible = writeln!(table, "{}  {readiness}  {program}", info.harness.word());
        table
    })
}

/// `model list`: each model by provider.
fn model_table(catalogue: &Catalogue) -> String {
    let lines = catalogue
        .groups
        .iter()
        .flat_map(|group| group.models.iter())
        .fold(String::new(), |mut lines, model| {
            let default = if model.is_default { "  (default)" } else { "" };
            // Writing to a String can't fail.
            let _infallible = writeln!(
                lines,
                "{}  {}  {}{default}",
                visible(&model.provider),
                visible(&model.id),
                visible(&model.display_name)
            );
            lines
        });
    if lines.is_empty() {
        "No Harness offers a model yet; see `ensemblr harness list`.\n".to_owned()
    } else {
        lines
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{ClientError, SessionState, TimelinePage};
    use ensemblr_core::timeline::{EntryKind, TimelineEntry, TimelineSeq};

    use super::{Turn, catch_up, entry_line, stops_waiting, thinking};

    #[test]
    fn a_thinking_level_reads_from_its_word() {
        assert!(thinking("high").is_ok());
        assert!(thinking("ultra").is_err());
    }

    #[test]
    fn waiting_ends_with_the_turn_or_a_question_for_the_user() {
        assert!(!stops_waiting(SessionState::Idle, false));
        assert!(stops_waiting(SessionState::Idle, true));
        assert!(stops_waiting(SessionState::AwaitingApproval, false));
        assert!(!stops_waiting(SessionState::Running, true));
        assert!(stops_waiting(SessionState::Closed, false));
    }

    fn text(seq: u64) -> TimelineEntry {
        TimelineEntry {
            seq: TimelineSeq(seq),
            turn: 2,
            at: 0,
            parent_call: None,
            kind: EntryKind::Text {
                text: "Done.".to_owned(),
                incomplete: false,
            },
        }
    }

    /// Pages of `seqs` each; every page but the last says more follow.
    fn pages(seqs: &[&[u64]]) -> Vec<TimelinePage> {
        seqs.iter()
            .enumerate()
            .map(|(at, page)| TimelinePage {
                entries: page.iter().copied().map(text).collect(),
                more: true,
                more_after: at + 1 < seqs.len(),
            })
            .collect()
    }

    /// Runs [`catch_up`] over `pages`, and the seqs it read after.
    async fn caught_up(
        turn: &mut Turn,
        until: Option<TimelineSeq>,
        pages: Vec<TimelinePage>,
    ) -> Vec<u64> {
        let (mut pages, mut reads) = (pages.into_iter(), Vec::new());
        catch_up(turn, until, |after| {
            reads.push(after.0);
            std::future::ready(pages.next().ok_or(ClientError::Unexpected))
        })
        .await
        .unwrap();
        reads
    }

    #[tokio::test]
    async fn a_resync_pages_the_store_from_the_last_entry_printed() {
        let mut turn = Turn {
            printed: Some(TimelineSeq(3)),
            ..Turn::default()
        };

        let reads = caught_up(&mut turn, Some(TimelineSeq(7)), pages(&[&[4, 5], &[6]])).await;

        assert_eq!(reads, [3, 5]);
        assert_eq!(turn.printed, Some(TimelineSeq(6)));
        for seq in 5..=7 {
            turn.entry(&text(seq)).unwrap();
        }
        assert_eq!(turn.printed, Some(TimelineSeq(7)));
    }

    #[tokio::test]
    async fn a_resync_reads_no_entry_newer_than_its_view() {
        let mut turn = Turn {
            printed: Some(TimelineSeq(3)),
            ..Turn::default()
        };

        let reads = caught_up(
            &mut turn,
            Some(TimelineSeq(6)),
            pages(&[&[4, 5, 6, 7], &[8]]),
        )
        .await;

        assert_eq!(reads, [3]);
        assert_eq!(turn.printed, Some(TimelineSeq(5)));
    }

    #[test]
    fn a_wait_that_ends_failed_is_a_failed_command() {
        let failed = SessionState::Failed {
            failure: ensemblr_core::timeline::TurnFailure::Billing,
        };
        assert!(Turn::default().result(failed).is_err());
        assert!(Turn::default().result(SessionState::Closed).is_err());
        assert!(Turn::default().result(SessionState::Idle).is_ok());
    }

    #[test]
    fn a_turn_stopped_elsewhere_idles_but_fails_the_wait() {
        let mut turn = Turn::default();
        let stopped = TimelineEntry {
            seq: TimelineSeq(7),
            turn: 2,
            at: 0,
            parent_call: None,
            kind: EntryKind::Failure {
                failure: ensemblr_core::timeline::TurnFailure::Interrupted,
                detail: None,
            },
        };

        turn.entry(&stopped).unwrap();

        assert!(turn.started);
        assert!(turn.result(SessionState::Idle).is_err());
    }

    #[test]
    fn a_resync_prints_only_the_entries_after_those_printed() {
        let mut turn = Turn {
            printed: Some(TimelineSeq(7)),
            ..Turn::default()
        };
        let entry = |seq| TimelineEntry {
            seq: TimelineSeq(seq),
            turn: 2,
            at: 0,
            parent_call: None,
            kind: EntryKind::Text {
                text: "Done.".to_owned(),
                incomplete: false,
            },
        };

        turn.entry(&entry(7)).unwrap();
        assert!(!turn.started);
        turn.entry(&entry(8)).unwrap();
        assert!(turn.started);
        assert_eq!(turn.printed, Some(TimelineSeq(8)));
    }

    #[test]
    fn an_entry_is_one_visible_line() {
        let entry = TimelineEntry {
            seq: TimelineSeq(12),
            turn: 2,
            at: 0,
            parent_call: None,
            kind: EntryKind::Text {
                text: "Done.\u{1b}[2J\nmore".to_owned(),
                incomplete: false,
            },
        };

        assert_eq!(entry_line(&entry), "   12    2  Done.\\u{1b}[2J\n");
    }
}
