//! Following a Task in the terminal: printing what it does and asking the
//! user about its permission requests and Claude's Questions.

use std::collections::{HashSet, VecDeque};
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;

use concierge_client::{
    Author, Client, ClientError, Entry, EntryId, EntryKind, FailureKind, HeldMessage,
    PermissionPrompt, QuestionAnswer, QuestionPrompt, TaskEvent, TaskState, TaskStatus,
    TaskSubscription, TurnOutcome, Update, turn_failed_notice,
};
use rustix::termios::QueueSelector;
use tokio::io::{AsyncBufReadExt, BufReader, Lines, Stdin};

use crate::questions::{self, Dialog, Step};
use crate::{CliError, out, project, render};

/// The exit code for a CLI that detached on Ctrl-C, as shells expect.
const DETACHED: u8 = 130;

/// The tool Claude Code asks its Questions with.
const ASK_TOOL: &str = "AskUserQuestion";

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
    /// Questions waiting for an answer.
    questions: VecDeque<QuestionPrompt>,
    /// The Questions the terminal is asking about now.
    dialog: Option<Dialog>,
    /// Calls of `AskUserQuestion`, whose entries the Questions block
    /// replaces.
    asked_calls: HashSet<String>,
    /// The request the terminal is asking about now.
    asking: Option<String>,
    /// The Subagents running, by the call that started each.
    subagents: Vec<String>,
    /// What following waits for before `chat` ends.
    awaiting: Awaiting,
    /// The terminal, while the user can answer requests on it.
    terminal: Option<Lines<BufReader<Stdin>>>,
    /// The notice the last entry printed was, while nothing else followed
    /// it.
    last_notice: Option<String>,
    /// Why the last turn failed, once that is said, until the status moves
    /// on: the Task's failed status then says nothing new.
    failure_said: Option<String>,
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
            questions: VecDeque::new(),
            dialog: None,
            asked_calls: HashSet::new(),
            asking: None,
            subagents: Vec::new(),
            awaiting: Awaiting::Turn,
            terminal,
            last_notice: None,
            failure_said: None,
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
        self.subagents.clone_from(&state.subagents);
        if let Some(partial) = &state.partial {
            self.text(partial);
        }
        for prompt in &state.prompts {
            self.prompt_arrived(prompt.clone());
        }
        for prompt in &state.questions {
            self.question_arrived(prompt.clone());
        }
        for note in elsewhere_notes(&state.task.status, &state.held) {
            self.end_line();
            eprintln!("{note}");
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
                line = next_line(&mut self.terminal), if self.asking.is_some() || self.dialog.is_some() => {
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
                self.questions.clear();
                self.dialog = None;
                self.show_history(&history);
                self.show_state(&state);
                self.end_line();
                if state.task.status == TaskStatus::Idle && self.waited_for(until) {
                    return Ok(Some(ExitCode::SUCCESS));
                }
                Ok(settled(&state, until))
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
            Update::QuestionAsked { prompt } => self.question_arrived(prompt),
            Update::QuestionResolved { request, .. } => {
                self.questions.retain(|prompt| prompt.request != request);
                if self.dialog.as_ref().map(Dialog::request) == Some(request.as_str()) {
                    self.dialog = None;
                    eprintln!("\n(answered elsewhere)");
                }
            }
            Update::SubagentsChanged { running } => self.subagents = running,
            Update::TurnFinished { outcome } => return self.turn_finished(outcome, until),
            Update::Status {
                status: TaskStatus::Idle,
            } if self.waited_for(until) => return Some(ExitCode::SUCCESS),
            Update::Status {
                status: TaskStatus::Failed { message },
            } => {
                if self.failure_said.as_ref() != Some(&message) {
                    self.end_line();
                    eprintln!("{}", render::visible(&message));
                }
                if until != Until::Detached {
                    return Some(ExitCode::FAILURE);
                }
            }
            // Nothing more comes for a Task that's gone, whatever `until` is.
            Update::TaskDeleted { .. } => {
                self.end_line();
                eprintln!("The Task was deleted.");
                return Some(ExitCode::FAILURE);
            }
            Update::Status { status } => {
                self.failure_said = None;
                if let TaskStatus::Elsewhere { machine, by } = &status {
                    self.end_line();
                    eprintln!("{}", at_work_note(machine, by.as_deref()));
                }
            }
            // Computer use reaches only an overlay host's subscription.
            Update::TaskChanged { .. }
            | Update::OptionsChanged { .. }
            | Update::ContextWindowChanged { .. }
            | Update::ComputerUseConsent { .. }
            | Update::ComputerUseConsentResolved { .. }
            | Update::ComputerUseOverlay { .. }
            | Update::ConnectorsChanged
            // The CLI lists Projects and Automations when asked.
            | Update::HeldChanged { .. }
            | Update::WaitingChanged { .. }
            // Who shares the Task and who types in it are for a window.
            | Update::SharingChanged { .. }
            | Update::TypingChanged { .. }
            | Update::ProjectsChanged
            | Update::AutomationsChanged => {}
        }
        None
    }

    /// Whether the Task going idle now is what following waits for: any
    /// idle Task for `attach`, and for `chat` one whose turn completed.
    fn waited_for(&self, until: Until) -> bool {
        match until {
            Until::Idle => true,
            Until::TurnEnds => self.awaiting == Awaiting::Idle,
            Until::Detached => false,
        }
    }

    /// A turn ended as `outcome`, and how to exit if following is over.
    /// A completed one ends following once the Task is idle: Subagents go
    /// on after Claude's turn, and Claude Code starts more turns to hand
    /// Claude their answers.
    fn turn_finished(&mut self, outcome: TurnOutcome, until: Until) -> Option<ExitCode> {
        self.end_line();
        let code = match outcome {
            TurnOutcome::Completed => {
                if !self.subagents.is_empty() {
                    eprintln!("({} still working…)", subagents(self.subagents.len()));
                }
                self.awaiting = Awaiting::Idle;
                return None;
            }
            TurnOutcome::Interrupted => {
                eprintln!("Interrupted.");
                ExitCode::FAILURE
            }
            // The daemon records why in a notice just before; one that
            // didn't is said here.
            TurnOutcome::Failed { message } => {
                if self.last_notice.as_deref() != Some(turn_failed_notice(&message).as_str()) {
                    eprintln!("Claude's turn failed: {}", render::visible(&message));
                }
                self.failure_said = Some(message);
                ExitCode::FAILURE
            }
        };
        (until != Until::Detached).then_some(code)
    }

    fn show_entry(&mut self, entry: &Entry) {
        if !self.shown.insert(entry.id) {
            return;
        }
        self.last_notice = None;
        if entry.subagent.is_some() {
            self.show_subagent_step(&entry.kind);
            return;
        }
        match &entry.kind {
            EntryKind::Message {
                author: Author::User,
                sender,
                text,
                attachments,
                ..
            } => self.show_user_message(sender.as_deref(), text, attachments),
            EntryKind::Message {
                author: Author::Claude,
                text,
                ..
            } => self.show_claude_message(text),
            EntryKind::ToolCall { call, tool, .. } if tool == ASK_TOOL => {
                self.asked_calls.insert(call.clone());
            }
            EntryKind::ToolResult { call, .. } if self.asked_calls.contains(call) => {}
            EntryKind::ToolCall { tool, input, .. } => {
                self.end_line();
                eprintln!("{}", render::tool_call(tool, input));
            }
            kind @ EntryKind::ToolResult { .. } => show_tool_result("", kind),
            kind => self.show_change(kind),
        }
    }

    /// What a Subagent said or did, set in under the call that started
    /// it, and never on stdout, which holds only Claude's answer.
    fn show_subagent_step(&mut self, kind: &EntryKind) {
        self.end_line();
        match kind {
            EntryKind::Message { text, .. } => {
                eprintln!("  ↳ {}", render::one_line(text));
            }
            EntryKind::ToolCall { tool, input, .. } => {
                eprintln!("  {}", render::tool_call(tool, input));
            }
            EntryKind::ToolResult { .. } => show_tool_result("  ", kind),
            _ => {}
        }
    }

    /// A user's message, with who sent it when another Account did.
    fn show_user_message(&mut self, sender: Option<&str>, text: &str, attachments: &[PathBuf]) {
        if self.quote_user || sender.is_some() {
            self.end_line();
            if let Some(sender) = sender {
                out(&format!("{}:\n", render::visible(sender)));
            }
            out(&format!("{}\n\n", render::user_message(text, attachments)));
        }
    }

    fn show_claude_message(&mut self, text: &str) {
        if self.streamed {
            self.streamed = false;
        } else {
            self.end_line();
            out(&render::visible(text));
            self.mid_line = !text.ends_with('\n');
        }
        self.end_line();
    }

    /// The entries that say something about the Task rather than the
    /// conversation: a setting changed, a note, a folder or Output.
    fn show_change(&mut self, kind: &EntryKind) {
        if let Some(line) = setting_line(kind) {
            self.end_line();
            eprintln!("({line})");
            return;
        }
        match kind {
            EntryKind::Notice { text, .. } => {
                self.end_line();
                eprintln!("({})", render::visible(text));
                self.last_notice = Some(text.clone());
            }
            // What the user asked for, so it goes where Claude's answers
            // go; the line naming the command is a note like the others.
            EntryKind::CommandOutput { command, text } => {
                self.end_line();
                match command {
                    Some(command) => eprintln!("(/{})", render::visible(command)),
                    None => eprintln!("(command output)"),
                }
                out(&render::visible(text));
                self.mid_line = !text.ends_with('\n');
                self.end_line();
            }
            // A Work file falls through and stays out, as in the app (ADR 0057).
            EntryKind::Output {
                path,
                change,
                work_file: false,
            } => {
                self.end_line();
                eprintln!("  {}", project::output_line(path, *change));
            }
            EntryKind::FolderAttached { .. }
            | EntryKind::FolderModeChanged { .. }
            | EntryKind::FolderDetached { .. } => {
                self.show_folder(kind);
            }
            EntryKind::Questions {
                questions,
                declined,
                ..
            } => {
                self.end_line();
                eprintln!("{}", questions::answered(questions, *declined));
            }
            EntryKind::Archived => eprintln!("(archived)"),
            EntryKind::Unarchived => eprintln!("(back from the archive)"),
            _ => {}
        }
    }

    fn show_folder(&mut self, kind: &EntryKind) {
        let (verb, path) = match kind {
            EntryKind::FolderAttached {
                path,
                read_only: true,
            } => ("attached, Read only:", path),
            EntryKind::FolderAttached { path, .. } => ("attached", path),
            EntryKind::FolderModeChanged {
                path,
                read_only: true,
            } => ("now Read only:", path),
            EntryKind::FolderModeChanged { path, .. } => ("now Read and write:", path),
            EntryKind::FolderDetached { path } => ("detached", path),
            _ => return,
        };
        self.end_line();
        eprintln!("({verb} {})", render::visible(&path.display().to_string()));
    }

    fn text(&mut self, text: &str) {
        out(&render::visible(text));
        self.streamed = true;
        self.mid_line = !text.ends_with('\n');
    }
}

/// Asking the user about permission requests and Claude's Questions.
impl Follow<'_> {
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

    fn question_arrived(&mut self, prompt: QuestionPrompt) {
        if self.terminal.is_none() {
            self.end_line();
            eprintln!(
                "{}\nWaiting for an answer: answer it in Concierge, or with `concierge attach {}` in a terminal.",
                questions::prompt(&prompt),
                self.subscription.task()
            );
        }
        self.questions.push_back(prompt);
    }

    /// Puts the oldest waiting request to the user, if nothing else is
    /// being asked.
    fn ask_next(&mut self) {
        if self.asking.is_some() || self.dialog.is_some() || self.terminal.is_none() {
            return;
        }
        let Some(prompt) = self.prompts.front().cloned() else {
            self.ask_next_question();
            return;
        };
        self.end_line();
        discard_typed_ahead();
        eprint!(
            "\n{}\n{}",
            render::prompt(&prompt),
            render::question(&prompt)
        );
        self.asking = Some(prompt.request);
    }

    /// Puts the oldest waiting Questions to the user.
    fn ask_next_question(&mut self) {
        let Some(prompt) = self.questions.pop_front() else {
            return;
        };
        self.end_line();
        discard_typed_ahead();
        let dialog = Dialog::new(prompt);
        eprint!("\n{}", dialog.opening());
        self.dialog = Some(dialog);
    }

    /// Feeds a line to the Questions being asked, and sends the answer once
    /// it's complete.
    async fn on_question_line(&mut self, line: io::Result<Option<String>>) -> Result<(), CliError> {
        let Some(mut dialog) = self.dialog.take() else {
            return Ok(());
        };
        let Ok(Some(line)) = line else {
            // No terminal to answer on any more; the Questions wait.
            self.terminal = None;
            eprintln!(
                "\nWaiting for an answer: answer it in Concierge, or with `concierge attach`."
            );
            self.questions.push_front(dialog.into_prompt());
            return Ok(());
        };
        match dialog.feed(&line) {
            Step::Ask(text) => {
                eprint!("{text}");
                self.dialog = Some(dialog);
                Ok(())
            }
            Step::Send(answer) => self.send_answer(dialog.into_prompt(), answer).await,
        }
    }

    /// Sends the answer. A refusal that leaves the Questions waiting puts
    /// them back in front, so the user can answer or decline again.
    async fn send_answer(
        &mut self,
        prompt: QuestionPrompt,
        answer: QuestionAnswer,
    ) -> Result<(), CliError> {
        let task = self.subscription.task();
        let request = prompt.request.clone();
        match self.client.answer_question(task, request, answer).await {
            Ok(()) => Ok(()),
            Err(ClientError::Daemon(failure)) if !questions::still_waits(failure.kind) => {
                eprintln!("Those questions no longer wait.");
                Ok(())
            }
            Err(ClientError::Daemon(failure)) => {
                eprintln!(
                    "The daemon refused the answer: {}",
                    render::visible(&failure.message)
                );
                self.questions.push_front(prompt);
                Ok(())
            }
            Err(error) => Err(error.into()),
        }
    }

    async fn on_answer(&mut self, line: io::Result<Option<String>>) -> Result<(), CliError> {
        if self.dialog.is_some() {
            return self.on_question_line(line).await;
        }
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
        let Some(prompt) = self.prompts.iter().find(|prompt| prompt.request == request) else {
            return Ok(());
        };
        // Only an explicit answer counts, not a stray line typed ahead.
        let Some(answer) = render::permission_answer(&line, prompt) else {
            eprint!(
                "Please answer with one of the letters shown. {}",
                render::question(prompt)
            );
            self.asking = Some(request);
            return Ok(());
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

/// What following says when another Machine runs a turn in the Task.
fn at_work_note(machine: &str, by: Option<&str>) -> String {
    format!("({})", render::at_work(machine, by))
}

/// What following says as it starts on a Task another Machine is at work
/// on: whose turn it is, and each message written here that waits for it.
fn elsewhere_notes(status: &TaskStatus, held: &[HeldMessage]) -> Vec<String> {
    let TaskStatus::Elsewhere { machine, by } = status else {
        return Vec::new();
    };
    std::iter::once(at_work_note(machine, by.as_deref()))
        .chain(held.iter().map(|held| {
            format!(
                "(waits for {} to finish: {}{})",
                render::visible(machine),
                render::visible(held.text.lines().next().unwrap_or_default()),
                files_note(held.attachments.len()),
            )
        }))
        .collect()
}

/// What follows a held message's first line when it carries files.
fn files_note(count: usize) -> String {
    match count {
        0 => String::new(),
        1 => " [1 file]".to_owned(),
        count => format!(" [{count} files]"),
    }
}

/// What a change to one of the Task's settings says, or `None` for an
/// entry that isn't one. A Grant switched on or off says so, not that the
/// Access level changed (ADR 0082).
fn setting_line(kind: &EntryKind) -> Option<String> {
    Some(match kind {
        EntryKind::ApprovalModeChanged { approval_mode } => {
            format!("Approval mode is now {approval_mode}")
        }
        EntryKind::ModelChanged { model } => {
            let model = model.as_deref().unwrap_or("Claude Code's default");
            format!("Model is now {}", render::visible(model))
        }
        EntryKind::ThinkingLevelChanged { level } => match level {
            Some(level) => format!("Thinking level is now {level}"),
            None => "Thinking level is now Claude Code's default".to_owned(),
        },
        EntryKind::AccessChanged { access, grants } => format!(
            "Access level is now {}{}",
            render::access_level(*access),
            render::grants_held(grants)
        ),
        EntryKind::GrantsChanged {
            switched_on,
            switched_off,
        } => render::grants_switched(switched_on, switched_off),
        EntryKind::PermissionAsked {
            tool,
            why,
            trigger,
            deleter,
            resolution,
            ..
        } => render::permission_asked(
            *why,
            trigger.as_deref(),
            deleter.as_deref(),
            tool,
            *resolution,
        ),
        _ => return None,
    })
}

/// Prints the tool result `kind` on one line, after `indent`; nothing for
/// any other entry.
fn show_tool_result(indent: &str, kind: &EntryKind) {
    if let EntryKind::ToolResult {
        output,
        failed,
        refused,
        ..
    } = kind
    {
        eprintln!("{indent}{}", render::tool_result(output, *failed, *refused));
    }
}

/// What `chat` waits for before it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Awaiting {
    /// The turn it started to complete.
    Turn,
    /// The Task to go idle once that turn completed: it stays at work
    /// while Subagents run and Claude Code hands Claude their reports.
    Idle,
}

/// "1 Subagent" or "`n` Subagents".
fn subagents(n: usize) -> String {
    if n == 1 {
        "1 Subagent".to_owned()
    } else {
        format!("{n} Subagents")
    }
}

/// How following ends after the subscription came back from a dropped
/// connection, given the Task's `state` then. A Task that went idle in
/// the meantime won't report the end of the turn the CLI waits for.
fn settled(state: &TaskState, until: Until) -> Option<ExitCode> {
    if until == Until::Detached {
        return None;
    }
    let task = state.task.id;
    match (&state.task.status, until) {
        (TaskStatus::Failed { message }, _) => {
            eprintln!("{}", render::visible(message));
            Some(ExitCode::FAILURE)
        }
        (TaskStatus::Idle, Until::Idle) => Some(ExitCode::SUCCESS),
        // Waiting for the end of a turn that already ended unseen.
        (TaskStatus::Idle, _) => {
            eprintln!(
                "The connection to the daemon dropped before Claude finished; `concierge attach {task}` shows what it wrote."
            );
            Some(ExitCode::FAILURE)
        }
        // Another Machine's turn isn't one this CLI waits for.
        (
            TaskStatus::Working
            | TaskStatus::AwaitingApproval
            | TaskStatus::AwaitingAnswer
            | TaskStatus::Elsewhere { .. },
            _,
        ) => None,
    }
}

/// The next line the user types, or nothing ever without a terminal.
async fn next_line(terminal: &mut Option<Lines<BufReader<Stdin>>>) -> io::Result<Option<String>> {
    match terminal {
        Some(lines) => lines.next_line().await,
        None => std::future::pending().await,
    }
}

/// Throws away what the user typed before the question appeared, so a `y`
/// meant for something else can't answer it.
fn discard_typed_ahead() {
    if let Err(error) = rustix::termios::tcflush(io::stdin(), QueueSelector::IFlush) {
        // Not fatal: the explicit y/n answer still guards the prompt.
        eprintln!("(couldn't clear typed-ahead input: {error})");
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::{EntryKind, HeldMessage, TaskStatus};
    use concierge_core::{AccessLevel, Grant};

    use super::{elsewhere_notes, setting_line};

    fn held(text: &str, files: &[&str]) -> HeldMessage {
        HeldMessage {
            text: text.to_owned(),
            attachments: files.iter().map(Into::into).collect(),
        }
    }

    #[test]
    fn a_task_at_work_elsewhere_says_whose_turn_it_is_and_what_waits_for_it() {
        let status = TaskStatus::Elsewhere {
            machine: "desktop".to_owned(),
            by: None,
        };

        assert_eq!(
            elsewhere_notes(
                &status,
                &[
                    held("Next", &[]),
                    held("More\nlines", &["/scratch/a.pdf"]),
                    held("", &["/scratch/a.pdf", "/scratch/b.pdf"]),
                ]
            ),
            [
                "(at work on desktop)",
                "(waits for desktop to finish: Next)",
                "(waits for desktop to finish: More [1 file])",
                "(waits for desktop to finish:  [2 files])",
            ]
        );
    }

    #[test]
    fn a_collaborators_turn_says_whose_it_is() {
        let status = TaskStatus::Elsewhere {
            machine: "Bo's laptop".to_owned(),
            by: Some("bo@example.com".to_owned()),
        };

        assert_eq!(
            elsewhere_notes(&status, &[]),
            ["(working on bo@example.com's message on Bo's laptop)"]
        );
    }

    #[test]
    fn a_grant_switched_on_says_so_and_a_new_level_names_the_level() {
        let switched = EntryKind::GrantsChanged {
            switched_on: vec![Grant::ComputerUse],
            switched_off: Vec::new(),
        };
        let level = EntryKind::AccessChanged {
            access: AccessLevel::FullAccess,
            grants: vec![Grant::ComputerUse],
        };

        assert_eq!(
            setting_line(&switched).as_deref(),
            Some("Computer use is now on")
        );
        assert_eq!(
            setting_line(&level).as_deref(),
            Some("Access level is now Full access, holding Computer use")
        );
        assert_eq!(setting_line(&EntryKind::Archived), None);
    }

    #[test]
    fn a_task_at_work_here_or_idle_has_nothing_to_say_about_another_machine() {
        let none = Vec::<String>::new();
        assert_eq!(
            elsewhere_notes(&TaskStatus::Working, &[held("Next", &[])]),
            none
        );
        assert_eq!(elsewhere_notes(&TaskStatus::Idle, &[]), none);
    }
}
