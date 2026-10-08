//! Following a Task in the terminal: printing what it does and asking the
//! user about its permission requests.

use std::collections::{HashSet, VecDeque};
use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;

use concierge_client::{
    Author, Client, ClientError, Entry, EntryId, EntryKind, FailureKind, PermissionAnswer,
    PermissionPrompt, TaskEvent, TaskState, TaskStatus, TaskSubscription, TurnOutcome, Update,
};
use concierge_core::ApprovalMode;
use tokio::io::{AsyncBufReadExt, BufReader, Lines, Stdin};

use crate::{CliError, render};

/// The exit code for a CLI that detached on Ctrl-C, as shells expect.
const DETACHED: u8 = 130;

/// When following stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Until {
    /// When the turn the CLI started ends. The user's own message isn't
    /// printed, so stdout holds only the answer.
    TurnEnds,
    /// When the Task goes idle.
    Idle,
    /// Only when the user presses Ctrl-C.
    Detached,
}

/// A Task being followed.
pub(crate) struct Follow<'a> {
    client: &'a Client,
    subscription: TaskSubscription,
    shown: HashSet<EntryId>,
    /// Text deltas of Claude's current message are on screen.
    streamed: bool,
    /// The cursor isn't at the start of a line on stdout.
    mid_line: bool,
    /// Whether the user's own messages are printed.
    quote_user: bool,
    prompts: VecDeque<PermissionPrompt>,
    /// The request the terminal is asking about now.
    asking: Option<String>,
    /// The terminal, while the user can answer requests on it.
    terminal: Option<Lines<BufReader<Stdin>>>,
}

impl<'a> Follow<'a> {
    pub(crate) fn new(client: &'a Client, subscription: TaskSubscription) -> Self {
        let terminal = io::stdin()
            .is_terminal()
            .then(|| BufReader::new(tokio::io::stdin()).lines());
        Self {
            client,
            subscription,
            shown: HashSet::new(),
            streamed: false,
            mid_line: false,
            quote_user: true,
            prompts: VecDeque::new(),
            asking: None,
            terminal,
        }
    }

    /// Prints entries from the Task's history.
    pub(crate) fn show_history(&mut self, history: &[Entry]) {
        for entry in history {
            self.show_entry(entry);
        }
    }

    /// Prints the answer being written and the requests waiting, as of
    /// `state`.
    pub(crate) fn show_state(&mut self, state: &TaskState) {
        if let Some(partial) = &state.partial {
            self.text(partial);
        }
        for prompt in &state.prompts {
            self.prompt_arrived(prompt.clone());
        }
    }

    /// Follows the Task until `until`. Ctrl-C detaches, leaving the Task
    /// running.
    pub(crate) async fn run(mut self, until: Until) -> Result<ExitCode, CliError> {
        self.quote_user = until != Until::TurnEnds;
        let task = self.subscription.task();
        loop {
            self.ask_next();
            tokio::select! {
                event = self.subscription.next() => {
                    if let Some(code) = self.on_event(event?, until).await? {
                        self.end_line();
                        return Ok(code);
                    }
                }
                line = next_line(&mut self.terminal), if self.asking.is_some() => {
                    self.on_answer(line).await?;
                }
                _ = tokio::signal::ctrl_c() => {
                    self.end_line();
                    eprintln!("Detached. The Task carries on; `concierge attach {task}` picks it up again.");
                    return Ok(ExitCode::from(DETACHED));
                }
            }
        }
    }

    /// Handles one event, and says how to exit if following is over.
    async fn on_event(
        &mut self,
        event: TaskEvent,
        until: Until,
    ) -> Result<Option<ExitCode>, CliError> {
        match event {
            TaskEvent::Update(update) => Ok(self.on_update(update, until)),
            TaskEvent::Disconnected => {
                self.end_line();
                eprintln!("Lost the connection to the daemon; reconnecting…");
                Ok(None)
            }
            TaskEvent::Resubscribed(state) => {
                let task = self.subscription.task();
                let history = self.client.history_until(task, state.last_entry).await?;
                eprintln!("Reconnected.");
                self.streamed = false;
                self.prompts.clear();
                self.asking = None;
                self.show_history(&history);
                self.show_state(&state);
                if until == Until::Idle && state.task.status == TaskStatus::Idle {
                    return Ok(Some(ExitCode::SUCCESS));
                }
                Ok(None)
            }
        }
    }

    fn on_update(&mut self, update: Update, until: Until) -> Option<ExitCode> {
        match update {
            Update::Entry { entry } => self.show_entry(&entry),
            Update::Text { delta } => self.text(&delta),
            Update::PermissionRequested { prompt } => self.prompt_arrived(prompt),
            Update::PermissionResolved { request, .. } => {
                self.prompts.retain(|prompt| prompt.request != request);
                if self.asking.as_deref() == Some(request.as_str()) {
                    self.asking = None;
                    eprintln!("\n(answered elsewhere)");
                }
            }
            Update::TurnFinished { outcome } => {
                self.end_line();
                let code = match outcome {
                    TurnOutcome::Completed => ExitCode::SUCCESS,
                    TurnOutcome::Interrupted => {
                        eprintln!("Interrupted.");
                        ExitCode::SUCCESS
                    }
                    TurnOutcome::Failed { message } => {
                        eprintln!("Claude's turn failed: {message}");
                        ExitCode::FAILURE
                    }
                };
                if until != Until::Detached {
                    return Some(code);
                }
            }
            Update::Status {
                status: TaskStatus::Failed { message },
            } => {
                self.end_line();
                eprintln!("{message}");
                if until != Until::Detached {
                    return Some(ExitCode::FAILURE);
                }
            }
            Update::Status { .. } | Update::TaskChanged { .. } => {}
        }
        None
    }

    fn show_entry(&mut self, entry: &Entry) {
        if !self.shown.insert(entry.id) {
            return;
        }
        match &entry.kind {
            EntryKind::Message {
                author: Author::User,
                text,
            } => {
                if self.quote_user {
                    self.end_line();
                    out(&format!("{}\n\n", render::user_message(text)));
                }
            }
            EntryKind::Message {
                author: Author::Claude,
                text,
            } => {
                if self.streamed {
                    self.streamed = false;
                } else {
                    self.end_line();
                    out(text);
                    self.mid_line = !text.ends_with('\n');
                }
                self.end_line();
            }
            EntryKind::ToolCall { tool, input, .. } => {
                self.end_line();
                eprintln!("{}", render::tool_call(tool, input));
            }
            EntryKind::ToolResult { output, failed, .. } => {
                eprintln!("{}", render::tool_result(output, *failed));
            }
            EntryKind::ApprovalModeChanged { approval_mode } => {
                let mode = match approval_mode {
                    ApprovalMode::Ask => "Ask",
                    ApprovalMode::Auto => "Auto",
                };
                eprintln!("(Approval mode is now {mode})");
            }
            EntryKind::Archived => eprintln!("(archived)"),
            EntryKind::Unarchived => eprintln!("(back from the archive)"),
            _ => {}
        }
    }

    fn text(&mut self, text: &str) {
        out(text);
        self.streamed = true;
        self.mid_line = !text.ends_with('\n');
    }

    fn prompt_arrived(&mut self, prompt: PermissionPrompt) {
        if self.terminal.is_none() {
            self.end_line();
            eprintln!(
                "{}\nWaiting for approval: answer it in Concierge, or with `concierge attach {}` in a terminal.",
                render::prompt(&prompt),
                self.subscription.task()
            );
        }
        self.prompts.push_back(prompt);
    }

    /// Puts the oldest waiting request to the user, if nothing else is
    /// being asked.
    fn ask_next(&mut self) {
        if self.asking.is_some() || self.terminal.is_none() {
            return;
        }
        let Some(prompt) = self.prompts.front().cloned() else {
            return;
        };
        self.end_line();
        eprint!("\n{}\nAllow? [y/N] ", render::prompt(&prompt));
        self.asking = Some(prompt.request);
    }

    async fn on_answer(&mut self, line: io::Result<Option<String>>) -> Result<(), CliError> {
        let Some(request) = self.asking.take() else {
            return Ok(());
        };
        let Ok(Some(line)) = line else {
            // No terminal to answer on any more; the request waits.
            self.terminal = None;
            eprintln!(
                "\nWaiting for approval: answer it in Concierge, or with `concierge attach`."
            );
            return Ok(());
        };
        let answer = if matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
            PermissionAnswer::Allow
        } else {
            PermissionAnswer::Deny { message: None }
        };
        self.prompts.retain(|prompt| prompt.request != request);
        let task = self.subscription.task();
        match self.client.answer_permission(task, request, answer).await {
            Ok(()) => Ok(()),
            Err(ClientError::Daemon(failure))
                if failure.kind == FailureKind::UnknownPermissionRequest =>
            {
                eprintln!("That request no longer waits.");
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    fn end_line(&mut self) {
        if self.mid_line {
            out("\n");
            self.mid_line = false;
        }
    }
}

/// The next line the user types, or nothing ever without a terminal.
async fn next_line(terminal: &mut Option<Lines<BufReader<Stdin>>>) -> io::Result<Option<String>> {
    match terminal {
        Some(lines) => lines.next_line().await,
        None => std::future::pending().await,
    }
}

/// Writes to stdout at once. A closed stdout, as when piped into `head`,
/// isn't worth a panic.
fn out(text: &str) {
    let mut stdout = io::stdout().lock();
    let _closed = stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush());
}
