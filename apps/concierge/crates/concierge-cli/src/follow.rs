//! Following a Task in the terminal: printing what it does and asking the
//! user about its permission requests and Claude's Questions.

use std::collections::{HashSet, VecDeque};
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use concierge_client::{
    Answer, AnswerId, Author, Client, ClientError, Entry, EntryId, EntryKind, FailureKind,
    HeldMessage, PermissionPrompt, QuestionAnswer, QuestionPrompt, TaskEvent, TaskState,
    TaskStatus, TaskSubscription, TurnOutcome, Update, turn_failed_notice,
};
use concierge_core::Harness;
use rustix::termios::QueueSelector;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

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

/// What of Claude's current answer is printed already, so none of it is
/// printed twice, a resubscription's snapshot included.
#[derive(Debug, Default)]
struct Streamed {
    /// Which answer it is, once the daemon said.
    answer: Option<AnswerId>,
    /// The text printed from its deltas that no entry has covered yet.
    text: String,
    /// The entries it became, while a history is read again and the daemon
    /// remembers the answer.
    entries: Option<Vec<EntryId>>,
}

impl Streamed {
    /// Starts `answer`: whatever was printed of another one is complete or was
    /// cut off, so it is forgotten.
    fn begin(&mut self, answer: AnswerId) {
        *self = Self {
            answer: Some(answer),
            ..Self::default()
        };
    }

    /// Records `delta` as printed.
    fn push(&mut self, delta: &str) {
        self.text.push_str(delta);
    }

    /// Prepares for a history read again after a reconnect, given `answers`,
    /// those the daemon remembers: only the entries of the answer on screen are
    /// matched against it, whatever else was written meanwhile.
    fn resume(&mut self, answers: &[Answer]) {
        self.entries = answers
            .iter()
            .find(|answer| Some(answer.id) == self.answer)
            .map(|answer| answer.entries.clone());
    }

    /// Takes `partial`, the answer being written as far as a snapshot has it,
    /// if one is, with `answers`, those the daemon remembers, that one last.
    /// Returns whether it goes on with what is on screen, and the part of it
    /// still to print, which it counts as printed.
    ///
    /// What was printed of any other answer has its entry or will get none, so
    /// it is forgotten.
    fn catch_up<'a>(&mut self, partial: Option<&'a str>, answers: &[Answer]) -> (bool, &'a str) {
        let printed = std::mem::take(self);
        let Some(partial) = partial else {
            return (false, "");
        };
        self.answer = answers.last().map(|answer| answer.id);
        partial.clone_into(&mut self.text);
        let rest = (self.answer.is_some() && self.answer == printed.answer)
            .then(|| partial.strip_prefix(printed.text.as_str()))
            .flatten();
        (rest.is_some(), rest.unwrap_or(partial))
    }

    /// Takes `text`, the finished entry `id`. Returns what [`Self::finish`]
    /// does, or `None` for an entry that a history read again shows is of
    /// another answer, which leaves what was printed of this one alone.
    fn finish_entry<'a>(&mut self, id: EntryId, text: &'a str) -> Option<&'a str> {
        let elsewhere = self
            .entries
            .as_ref()
            .is_some_and(|entries| !entries.contains(&id));
        if elsewhere { None } else { self.finish(text) }
    }

    /// Takes `text`, a finished entry of the message, and forgets what was
    /// printed of it. Returns `None` when none of it was, or else the part
    /// still to print.
    ///
    /// One message can have several entries, so what was printed past `text`
    /// is kept for the next one. A block of only whitespace streams but gets
    /// no entry, so what was printed may have some before `text`, whose own
    /// indentation stays part of it.
    fn finish<'a>(&mut self, text: &'a str) -> Option<&'a str> {
        let printed = std::mem::take(&mut self.text);
        readings(&printed).find_map(|on_screen| self.match_entry(on_screen, text))
    }

    /// Matches `printed`, what is on screen, against the entry `text`, keeping
    /// what was printed past it. Returns the part of `text` still to print, or
    /// `None` when the two don't match.
    fn match_entry<'a>(&mut self, printed: &str, text: &'a str) -> Option<&'a str> {
        if let Some(later) = printed.strip_prefix(text) {
            later.clone_into(&mut self.text);
            return Some("");
        }
        if let Some(rest) = text.strip_prefix(printed) {
            return Some(rest);
        }
        let (kept, omitted) = cut_entry(text)?;
        match printed.strip_prefix(kept)?.get(omitted..) {
            Some(later) => {
                later.clone_into(&mut self.text);
                Some("")
            }
            None => text.get(kept.len()..),
        }
    }

    /// Takes `entry` of a history read again before it is printed. Returns
    /// whether that made it forget what is on screen.
    ///
    /// It matters only for an answer the daemon no longer remembers, after a
    /// restart of its or many answers later. That one may have been interrupted,
    /// which leaves no mark in the history, so its text could pass for the start
    /// of the next answer: a prompt of the user's forgets it. A prompt sent while
    /// the answer was written reads the same way, and that answer is then printed
    /// whole: a repeated start beats a lost answer.
    fn replay(&mut self, entry: &Entry) -> bool {
        let prompt = matches!(
            entry.kind,
            EntryKind::Message {
                author: Author::User,
                ..
            }
        );
        let forgets =
            self.entries.is_none() && prompt && entry.subagent.is_none() && !self.text.is_empty();
        if forgets {
            self.clear();
        }
        forgets
    }

    /// Forgets what was printed of an answer that will get no entry.
    fn clear(&mut self) {
        self.text.clear();
    }
}

/// What `printed` may hold of the entry to come: all of it, then each shorter
/// rest that leaves out more of its leading whitespace, which can belong to a
/// block that got no entry. Returns them longest first, none of them empty.
fn readings(printed: &str) -> impl Iterator<Item = &str> {
    let blank = printed.len() - printed.trim_start().len();
    printed
        .char_indices()
        .take_while(move |(start, _)| *start <= blank)
        .filter_map(|(start, _)| printed.get(start..))
}

/// Splits `text`, an entry the daemon cut at its field limit, into what it
/// kept and how many bytes it left out. Returns `None` for a whole entry.
///
/// The note it reads is the one `capped` writes in `concierge-daemon`.
fn cut_entry(text: &str) -> Option<(&str, usize)> {
    let (kept, note) = text.rsplit_once("\n[… ")?;
    let omitted = note.strip_suffix(" more bytes]")?.parse().ok()?;
    Some((kept, omitted))
}

/// The entries of `history` after `seen`, or all of it without one.
///
/// `chat` prints nothing from before its own message, so a history read again
/// after a reconnect starts where its subscription did. Returns that tail.
fn entries_after(history: &[Entry], seen: Option<EntryId>) -> &[Entry] {
    let start = history
        .iter()
        .position(|entry| Some(entry.id) == seen)
        .map_or(0, |index| index + 1);
    history.get(start..).unwrap_or_default()
}

/// A Task being followed.
pub(crate) struct Follow<'a> {
    client: &'a Client,
    subscription: TaskSubscription,
    shown: HashSet<EntryId>,
    /// The last entry the Task had when following began.
    began_after: Option<EntryId>,
    /// What of Claude's current message is on screen.
    streamed: Streamed,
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
    /// The lines typed on the terminal, while the user can answer requests
    /// on it.
    terminal: Option<Typed>,
    /// The notice the last entry printed was, while nothing else followed
    /// it.
    last_notice: Option<String>,
    /// Why the last turn failed, once that is said, until the status moves
    /// on: the Task's failed status then says nothing new.
    failure_said: Option<String>,
}

impl<'a> Follow<'a> {
    /// Follows the Task of `subscription`, asking `client` for history, with
    /// nothing printed yet. Returns the follower.
    pub(crate) fn new(client: &'a Client, subscription: TaskSubscription) -> Self {
        let terminal = io::stdin().is_terminal().then(read_terminal);
        let began_after = subscription.state().last_entry;
        Self {
            client,
            subscription,
            shown: HashSet::new(),
            began_after,
            streamed: Streamed::default(),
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

    /// Who runs the Task: the name its messages use for the agent.
    fn agent(&self) -> &'static str {
        self.subscription.state().task.harness.agent()
    }

    /// Prints entries from the Task's history.
    ///
    /// `history` holds them oldest first; those already printed are skipped.
    pub(crate) fn show_history(&mut self, history: &[Entry]) {
        for entry in history {
            if !self.shown.contains(&entry.id) && self.streamed.replay(entry) {
                self.end_line();
            }
            self.show_entry(entry);
        }
    }

    /// Prints what of the answer being written isn't on screen yet, and the
    /// requests waiting, as of `state`.
    pub(crate) fn show_state(&mut self, state: &TaskState) {
        self.subagents.clone_from(&state.subagents);
        let (goes_on, rest) = self
            .streamed
            .catch_up(state.partial.as_deref(), &state.answers);
        if !goes_on {
            self.end_line();
        }
        self.print_answer(rest);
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

    /// Handles `event`. Returns how to exit if following is over under
    /// `until`.
    ///
    /// Under [`Until::TurnEnds`] a reconnect prints only the entries written
    /// since following began.
    ///
    /// # Errors
    ///
    /// The history can't be read after a resubscription.
    async fn on_event(
        &mut self,
        event: TaskEvent,
        until: Until,
    ) -> Result<Option<ExitCode>, CliError> {
        match event {
            TaskEvent::Update(update) => Ok(self.on_update(update, until)),
            TaskEvent::Disconnected => {
                if self.mid_line {
                    eprintln!();
                }
                eprintln!("Lost the connection to the daemon; reconnecting…");
                Ok(None)
            }
            TaskEvent::Resubscribed(state) => {
                let task = self.subscription.task();
                let history = self.client.history_until(task, state.last_entry).await?;
                eprintln!("Reconnected.");
                self.prompts.clear();
                self.asking = None;
                self.questions.clear();
                self.dialog = None;
                self.streamed.resume(&state.answers);
                self.show_history(match until {
                    Until::TurnEnds => entries_after(&history, self.began_after),
                    Until::Idle | Until::Detached => &history,
                });
                self.show_state(&state);
                if state.task.status == TaskStatus::Idle && self.waited_for(until) {
                    return Ok(Some(ExitCode::SUCCESS));
                }
                Ok(settled(&state, until))
            }
        }
    }

    /// Prints what `update` says happened. Returns how to exit if following is
    /// over under `until`; a deleted Task ends it whatever `until` is, as
    /// nothing more comes.
    ///
    /// Computer use reaches only an overlay host's subscription, the CLI lists
    /// Projects and Automations when asked, and who shares the Task and who
    /// types in it are for a window: those print nothing.
    fn on_update(&mut self, update: Update, until: Until) -> Option<ExitCode> {
        match update {
            Update::Entry { entry } => self.show_entry(&entry),
            Update::AnswerStarted { answer } => {
                self.end_line();
                self.streamed.begin(answer);
            }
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
            Update::TaskChanged { .. }
            | Update::OptionsChanged { .. }
            | Update::ContextWindowChanged { .. }
            | Update::ComputerUseConsent { .. }
            | Update::ComputerUseConsentResolved { .. }
            | Update::ComputerUseOverlay { .. }
            | Update::ConnectorsChanged
            | Update::HeldChanged { .. }
            | Update::WaitingChanged { .. }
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

    /// A turn ended as `outcome`. Returns how to exit if following is over
    /// under `until`.
    /// A completed one ends following once the Task is idle: Subagents go
    /// on after Claude's turn, and Claude Code starts more turns to hand
    /// Claude their answers.
    ///
    /// The daemon records why in a notice just before; one that didn't is said
    /// here.
    fn turn_finished(&mut self, outcome: TurnOutcome, until: Until) -> Option<ExitCode> {
        self.streamed.clear();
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
            TurnOutcome::Failed { message } => {
                if self.last_notice.as_deref() != Some(turn_failed_notice(&message).as_str()) {
                    eprintln!(
                        "{}'s turn failed: {}",
                        self.agent(),
                        render::visible(&message)
                    );
                }
                self.failure_said = Some(message);
                ExitCode::FAILURE
            }
        };
        (until != Until::Detached).then_some(code)
    }

    /// Prints `entry` of the Task's history, unless it was printed before.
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
            } => self.show_claude_message(entry.id, text),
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

    /// Prints `text`, the finished message of Claude's in the entry `id`, or
    /// what of it its deltas didn't.
    fn show_claude_message(&mut self, id: EntryId, text: &str) {
        if let Some(rest) = self.streamed.finish_entry(id, text) {
            self.print_answer(rest);
        } else {
            self.end_line();
            self.print_answer(text);
        }
        self.end_line();
    }

    /// The entries that say something about the Task rather than the
    /// conversation: a setting changed, a note, a folder or Output.
    fn show_change(&mut self, kind: &EntryKind) {
        if let Some(line) = setting_line(kind, self.subscription.state().task.harness) {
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
                eprintln!(
                    "{}",
                    questions::answered(questions, *declined, self.agent())
                );
            }
            EntryKind::Archived => eprintln!("(archived)"),
            EntryKind::Unarchived => eprintln!("(back from the archive)"),
            _ => {}
        }
    }

    fn show_folder(&mut self, kind: &EntryKind) {
        if let Some(line) = folder_line(kind) {
            self.end_line();
            eprintln!("{line}");
        }
    }

    /// Puts `text`, part of Claude's answer, on stdout.
    fn print_answer(&mut self, text: &str) {
        if !text.is_empty() {
            out(&render::visible(text));
            self.mid_line = !text.ends_with('\n');
        }
    }

    /// Prints `text`, a delta of the message being written.
    fn text(&mut self, text: &str) {
        self.streamed.push(text);
        self.print_answer(text);
    }
}

/// Asking the user about permission requests and Claude's Questions.
impl Follow<'_> {
    fn prompt_arrived(&mut self, prompt: PermissionPrompt) {
        if self.terminal.is_none() {
            self.end_line();
            eprintln!(
                "{}\nWaiting for approval: answer it in Concierge, or with `concierge attach {}` in a terminal.",
                render::prompt(&prompt, self.agent()),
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
                questions::prompt(&prompt, self.agent()),
                self.subscription.task()
            );
        }
        self.questions.push_back(prompt);
    }

    /// Throws away the lines read before the next prompt: one typed for a
    /// request answered elsewhere would otherwise answer it.
    fn drop_buffered_lines(&mut self) {
        if let Some(typed) = &mut self.terminal {
            drop_typed(typed);
        }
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
        self.drop_buffered_lines();
        eprint!(
            "\n{}\n{}",
            render::prompt(&prompt, self.agent()),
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
        self.drop_buffered_lines();
        let dialog = Dialog::new(prompt);
        eprint!("\n{}", dialog.opening(self.agent()));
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
/// Access level changed (ADR 0082). `harness` names whose default the model
/// or thinking level is when the change in `kind` cleared it.
fn setting_line(kind: &EntryKind, harness: Harness) -> Option<String> {
    Some(match kind {
        EntryKind::ApprovalModeChanged { approval_mode } => {
            format!("Approval mode is now {approval_mode}")
        }
        EntryKind::ModelChanged { model } => {
            let default = format!("{harness}'s default");
            let model = model.as_deref().unwrap_or(&default);
            format!("Model is now {}", render::visible(model))
        }
        EntryKind::ThinkingLevelChanged { level } => match level {
            Some(level) => format!("Thinking level is now {level}"),
            None => format!("Thinking level is now {harness}'s default"),
        },
        EntryKind::AccessChanged { access, grants } => format!(
            "Access level is now {}{}",
            access,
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
            let agent = state.task.harness.agent();
            eprintln!(
                "The connection to the daemon dropped before {agent} finished; `concierge attach {task}` shows what it wrote."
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

/// The lines one reader reads off stdin, `Ok(None)` at its end.
type Typed = UnboundedReceiver<io::Result<Option<String>>>;

/// Reads stdin on a thread of its own for the whole follow. A blocking
/// read can't be cancelled, so one reader that never goes away is the
/// only one whose lines can't be lost; the thread dies with the process.
fn read_terminal() -> Typed {
    let (sender, typed) = unbounded_channel();
    std::thread::spawn(move || {
        for line in io::stdin().lines() {
            let failed = line.is_err();
            if sender.send(line.map(Some)).is_err() || failed {
                return;
            }
        }
        let _closed = sender.send(Ok(None));
    });
    typed
}

/// Throws away the lines read so far.
fn drop_typed(typed: &mut Typed) {
    while typed.try_recv().is_ok() {}
}

/// The next line the user types, or nothing ever without a terminal.
async fn next_line(terminal: &mut Option<Typed>) -> io::Result<Option<String>> {
    match terminal {
        // A reader gone takes its end with it.
        Some(typed) => typed.recv().await.unwrap_or(Ok(None)),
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

/// A Folder's row in the history as `follow` prints it, for example
/// "(attached /path, read only)" or "(made /path read and write)".
fn folder_line(kind: &EntryKind) -> Option<String> {
    let line = |verb: &str, path: &Path, after: &str| {
        let path = render::visible(&path.display().to_string());
        format!("({verb} {path}{after})")
    };
    let mode = |read_only: bool| {
        if read_only {
            " read only"
        } else {
            " read and write"
        }
    };
    Some(match kind {
        EntryKind::FolderAttached { path, read_only } => line(
            "attached",
            path,
            if *read_only { ", read only" } else { "" },
        ),
        EntryKind::FolderModeChanged { path, read_only } => line("made", path, mode(*read_only)),
        EntryKind::FolderDetached { path } => line("detached", path, ""),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
