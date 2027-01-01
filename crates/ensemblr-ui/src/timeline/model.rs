//! The timeline's view-model: plain data, one [`Line`] per row of the
//! column. Each app maps its own events into it (ADR 0131) and the
//! components in [`super::draw`] draw it. Nothing here knows a Task, a
//! Session or a client.

mod background;
mod cards;
mod changes;
mod tool;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui::{RenderImage, SharedString};

use crate::harness_mark::Mark;

pub use self::background::BackgroundEnd;
pub use self::cards::{
    Answered, Approval, ApprovalCard, ApprovalOutcome, Asked, Choice, ChoiceStyle, Questions, Why,
    WhyTone,
};
pub use self::changes::{
    Changes, ChipLabel, DiffLine, DiffSide, FileDiff, FileLines, FileTile, TileChange, TileKind,
    chip_labels,
};
pub use self::tool::{
    CallInput, CallState, ChatTab, ControlIcon, ImageShown, OUTPUT_HEAD, ReadImage, RichResult,
    TestRun, ToBackground, ToolCall, ToolKind, cut,
};

/// Who a line is, to the app and to GPUI.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Id {
    /// Stable across frames and unique in the column: it keys the line's
    /// elements, so state such as a text selection follows the line when
    /// rows move. Debug selectors are built from it, such as `work-{key}`.
    pub key: SharedString,
    /// The app's own index for what the line shows, handed back with every
    /// callback; the module never reads it.
    pub source: usize,
}

impl Id {
    /// A line keyed `key`, standing for the app's `source`.
    #[must_use]
    pub fn new(key: impl Into<SharedString>, source: usize) -> Self {
        Self {
            key: key.into(),
            source,
        }
    }
}

/// One row of the column.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// Who it is.
    pub id: Id,
    /// Whether it is a step of an opened ledger: a settled turn's work, or a
    /// sub-agent's. Steps sit in under their head, on a guide line.
    pub step: bool,
    /// Whether it is a notice of a kind that stacks tight with its own
    /// kind: consecutive compact lines sit flush, one row to the next, and
    /// the column's usual room goes before and after the run
    /// ([`super::spacing`]).
    pub compact: bool,
    /// Where it sits in the frame of the opened sub-agent card it belongs to.
    pub in_card: InCard,
    /// What it shows.
    pub entry: Entry,
}

/// Where a step of an opened sub-agent's card sits in the card's frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum InCard {
    /// It is no step of a card.
    #[default]
    Outside,
    /// Another of the card's steps follows.
    Inside,
    /// It is the card's last line, which closes the frame.
    Last {
        /// Whether another card started with it follows: the frame goes on.
        stacked: bool,
    },
}

impl Line {
    /// `entry` as a line of its own.
    #[must_use]
    pub const fn new(id: Id, entry: Entry) -> Self {
        Self {
            id,
            step: false,
            compact: false,
            in_card: InCard::Outside,
            entry,
        }
    }

    /// The same line, as a notice that stacks tight with the notices next to
    /// it.
    #[must_use]
    pub const fn as_compact(mut self) -> Self {
        self.compact = true;
        self
    }

    /// The same line, as a step of an opened sub-agent's card, which sits
    /// `in_card` there.
    #[must_use]
    pub const fn as_card_step(mut self, in_card: InCard) -> Self {
        self.step = true;
        self.in_card = in_card;
        self
    }

    /// The same line, as a step of an opened ledger.
    #[must_use]
    pub const fn as_step(mut self) -> Self {
        self.step = true;
        self
    }
}

/// What a line shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// What the user wrote.
    Prompt(Prompt),
    /// What the agent said: its final answer, or words between its calls.
    Answer(Answer),
    /// What a local command printed: quieter than an answer, under its name.
    Printed(Printed),
    /// How a background task ended.
    BackgroundEnd(BackgroundEnd),
    /// What the agent thought.
    Thinking(Thinking),
    /// A tool call.
    Tool(ToolCall),
    /// A sub-agent's card.
    SubAgent(SubAgent),
    /// An opened sub-agent card's result.
    SubAgentResult(SubAgentResult),
    /// The agent's task list.
    Tasks(TaskList),
    /// A permission request, waiting or resolved.
    Approval(Approval),
    /// The agent's Questions, waiting or answered.
    Questions(Questions),
    /// What a turn made or changed.
    Changes(Changes),
    /// Something that happened to the chat itself.
    Notice(Notice),
    /// What went wrong, and what to do about it.
    Failure(Failure),
    /// Older entries on their way.
    Loading,
    /// A settled turn's work, folded to one line.
    Work(WorkLine),
    /// The last line while a turn runs: what is under way.
    Working(Working),
    /// Something the app draws itself in the column's place, such as a card
    /// that owns the keyboard. The line's key names it.
    Slot,
}

impl Entry {
    /// Whether the entry is one quiet line that stacks flush with the next
    /// one-line entry: tool calls, thinking, resolved approvals,
    /// a settled turn's work line, the task list's title.
    #[must_use]
    pub fn is_one_line(&self) -> bool {
        match self {
            Self::Tool(call) => !call.open,
            Self::Thinking(thinking) => !(thinking.open && thinking.opens()),
            Self::Approval(Approval::Resolved { .. }) | Self::Work(_) | Self::Working(_) => true,
            Self::Tasks(list) => !list.open,
            _ => false,
        }
    }
}

/// What the user wrote, in a bubble.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prompt {
    /// The words, verbatim.
    pub text: SharedString,
    /// Text the user stored and sent with it, as small cards above it.
    pub stored: Vec<Stored>,
    /// Files sent with it, then the ones it mentions: pictures as
    /// thumbnails, the rest as chips.
    pub attachments: Vec<Attachment>,
    /// Where the first of `attachments` sit in `text`, each as the bytes
    /// its token covers: drawn as a chip there ([`super::chips`]), not
    /// under the bubble.
    pub inline: Vec<std::ops::Range<usize>>,
    /// Who sent it, when it isn't the user here: a shared chat's other
    /// people.
    pub sender: Option<SharedString>,
    /// Where it is on its way.
    pub state: PromptState,
    /// Whether the Harness can branch the chat from here.
    pub can_branch: bool,
    /// A Session branch from here on its way, or why the last one failed.
    pub branch: BranchState,
    /// Whether the whole of a long prompt shows: past [`PROMPT_LINES`] lines
    /// it is cut at a line, with Show more.
    pub expanded: bool,
    /// A small line under it, such as "Sent while the agent worked".
    pub note: Option<SharedString>,
}

/// Where a Session branch from a prompt is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum BranchState {
    /// None asked for, or the last one opened.
    #[default]
    Idle,
    /// Asked for: Branch from here spins and takes no second press.
    Pending,
    /// Refused, with why: said under the prompt with Try again.
    Failed(SharedString),
}

/// How many lines a prompt shows before Show more.
pub const PROMPT_LINES: usize = 8;

/// How many characters a prompt shows before Show more, so a long line
/// pasted whole is cut too.
pub const PROMPT_CHARS: usize = 600;

/// What a prompt's `text` shows while collapsed: at most [`PROMPT_LINES`] lines and
/// [`PROMPT_CHARS`] characters, cut at a line where it can and else at a
/// word, with an ellipsis; `None` when the whole fits.
#[must_use]
pub fn cut_prompt(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= PROMPT_LINES && text.chars().count() <= PROMPT_CHARS {
        return None;
    }
    let mut shown = String::new();
    for line in lines.into_iter().take(PROMPT_LINES) {
        let room = PROMPT_CHARS.saturating_sub(shown.chars().count());
        if line.chars().count() > room {
            let head: String = line.chars().take(room).collect();
            let ends_a_word = line.chars().nth(room) == Some(' ');
            let head = head
                .rsplit_once(' ')
                .filter(|_| !ends_a_word)
                .map_or(head.as_str(), |(head, _)| head);
            shown.push_str(head.trim_end());
            shown.push('…');
            return Some(shown);
        }
        shown.push_str(line);
        shown.push('\n');
    }
    Some(shown.trim_end().to_owned())
}

/// Text the user stored, sent with a prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub name: SharedString,
    /// Its first two lines.
    pub preview: SharedString,
    /// The file it is kept in, which a click on its card opens.
    pub path: PathBuf,
}

/// A file a prompt carries.
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub path: PathBuf,
    /// Its picture once read, for a picture: it shows as a thumbnail.
    pub picture: Option<Picture>,
    /// Whether it is a picture, read or not.
    pub is_picture: bool,
    /// Whether the prompt mentions it rather than carries it.
    pub mentioned: bool,
    /// Its kind's glyph: a file type's icon, or the UI's for what isn't a
    /// file.
    pub icon: crate::file_icon::Glyph,
    /// What its chip says when that isn't its file's name: `PR #42` for a
    /// pull request, whose `path` is its page.
    pub label: Option<SharedString>,
}

/// A picture to draw: a thumbnail the app read.
pub type Picture = Arc<RenderImage>;

/// Where a prompt is on its way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum PromptState {
    /// In the history.
    #[default]
    Sent,
    /// On its way: "Sending…" under it.
    Sending,
    /// Held until something else finishes, faded, with what it waits for.
    Held(SharedString),
    /// Not sent, with the cause said elsewhere on screen: one muted line,
    /// no tint, and the ways to take it back.
    Unsent {
        /// The line, in a few words.
        note: SharedString,
        /// What the user can do about it.
        recoveries: Vec<Recovery>,
    },
    /// Refused: why, and the ways to get it out again.
    Refused {
        /// Why, in a sentence.
        reason: SharedString,
        /// What the user can do about it.
        recoveries: Vec<Recovery>,
    },
}

/// The id of a recovery the app draws itself, through its slot, in the
/// button's place: Sign in, while the Harness's sign-in runs.
pub const SLOT_ID: &str = "slot";

/// A way out of a failure, as a small button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    /// Handed back to the app's `recover` callback.
    pub id: SharedString,
    pub label: SharedString,
    /// A tooltip, when the label needs one.
    pub tooltip: Option<SharedString>,
    /// How loud it is.
    pub style: ChoiceStyle,
    /// Whether it can't be pressed now.
    pub disabled: bool,
    /// Its choices, when it opens a menu rather than acting at once: each
    /// is handed to `recover` as the recovery's own id would be.
    pub menu: Vec<MenuChoice>,
}

/// One choice of a recovery's menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuChoice {
    /// Handed back to the app's `recover` callback.
    pub id: SharedString,
    pub label: SharedString,
    /// What it means, on a line under the label, if anything.
    pub detail: Option<SharedString>,
    /// Whether it is the one in force now: it shows checked.
    pub checked: bool,
}

/// What the agent said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one thing the app knows of the answer, and they change apart"
)]
pub struct Answer {
    /// The Markdown it wrote.
    pub markdown: SharedString,
    /// Whether a stop cut it short.
    pub stopped: bool,
    /// Whether it is still being written.
    pub streaming: bool,
    /// Whether it is a turn's final answer, with its row of actions.
    pub last: bool,
    /// Whether it is the newest final answer: its actions always show.
    /// Earlier answers show them on hover.
    pub latest: bool,
    /// Whether it was copied a moment ago.
    pub copied: bool,
}

/// What a local command printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Printed {
    /// The command's name, as shown over it.
    pub label: SharedString,
    /// What it printed, as Markdown.
    pub markdown: SharedString,
}

/// What the agent thought.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Thinking {
    pub text: SharedString,
    /// How long it thought, once it is done.
    pub took: Option<Duration>,
    /// Whether it is still thinking.
    pub streaming: bool,
    /// Whether the user opened it.
    pub open: bool,
}

impl Thinking {
    /// Whether it has text to open to: done, and with some. A Harness may
    /// withhold the text, which leaves the line alone.
    #[must_use]
    pub fn opens(&self) -> bool {
        !self.streaming && !self.text.trim().is_empty()
    }
}

/// A sub-agent's card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubAgent {
    /// What it was asked.
    pub asked: SharedString,
    /// Its kind, when it has one.
    pub kind: Option<SharedString>,
    /// The logo of the program it runs on, when `kind` names that.
    pub mark: Option<Mark>,
    /// How many steps it took.
    pub steps: usize,
    /// How long it ran, or has run.
    pub took: Option<Duration>,
    /// Where it is.
    pub state: CallState,
    /// Whether the user opened it to see its steps.
    pub open: bool,
    /// Whether another card started with it follows: the two share a frame.
    pub stacked: bool,
    /// Whether the user can stop it, on its own, from its card.
    pub stoppable: bool,
}

/// An opened sub-agent card's result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubAgentResult {
    /// What it reported, as Markdown.
    Reported {
        markdown: SharedString,
        /// Whether it never ran, because its call was refused.
        refused: bool,
    },
    /// It failed: why, and what to do about it.
    Failed(Box<Failure>),
    /// It reported nothing, and why.
    Nothing(SharedString),
}

/// The agent's task list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskList {
    /// Its tasks, in order.
    pub items: Vec<TaskItem>,
    /// Whether it shows its tasks: while its turn runs, or once opened.
    pub open: bool,
}

/// One task of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskItem {
    /// What it is.
    pub text: SharedString,
    /// Where it is.
    pub state: TaskState,
}

/// Where a task is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    /// Not started: a ring.
    ToDo,
    /// Under way: the working mark, its text at the medium weight.
    Doing,
    /// Done: the check in ink, its text secondary.
    Done,
}

/// What the Harness said about a failure or a notice, behind a "Details"
/// disclosure: its text in an output box, and the HTTP status on a line of
/// its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Detail {
    /// The disclosure's label.
    pub label: SharedString,
    /// The Harness's words, line by line.
    pub text: Vec<String>,
    /// "HTTP 529", when a status came with it.
    pub status: Option<SharedString>,
    /// Whether the disclosure is open.
    pub open: bool,
}

/// A rate limit row's Continue at reset switch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ContinueSwitch {
    pub label: SharedString,
    pub tooltip: SharedString,
    /// Whether a continue is armed.
    pub on: bool,
    /// Why the daemon refused the last press, shown in the row.
    pub refused: Option<SharedString>,
}

/// Something that happened to the chat itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Notice {
    /// The sentence.
    pub text: SharedString,
    /// A link under it that deals with it, handed to the app's `act`
    /// callback with the line's id.
    pub action: Option<SharedString>,
    /// What the Harness said, behind a disclosure.
    pub detail: Option<Detail>,
}

/// What went wrong.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Failure {
    /// What happened, in one sentence.
    pub title: SharedString,
    /// What happens next.
    pub next: Option<SharedString>,
    /// A command `next` asks the user to run, set apart in a code chip
    /// with its Copy, never inside the sentence.
    pub command: Option<SharedString>,
    /// Only the recoveries this failure earns.
    pub recoveries: Vec<Recovery>,
    /// When a rate limit lifts, in milliseconds since the Unix epoch: the
    /// line counts down to it.
    pub resets_at: Option<u64>,
    /// What the Harness said, behind a disclosure.
    pub detail: Option<Detail>,
    /// The Continue at reset switch, beside the recoveries.
    pub switch: Option<ContinueSwitch>,
    /// Under the countdown while a continue is armed: "Continues at 14:05".
    pub armed: Option<SharedString>,
}

/// A settled turn's work, folded to one line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkLine {
    /// How long the turn worked, when known.
    pub worked: Option<Duration>,
    /// How many tool calls it made.
    pub calls: usize,
    /// How many of them failed.
    pub failed_calls: usize,
    /// Why the turn failed, when that mattered.
    pub failure: Option<SharedString>,
    /// Whether the user opened it.
    pub open: bool,
}

/// What is under way while a turn runs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Working {
    /// What, in words: "Running a command".
    pub label: SharedString,
    /// For how long it has gone on: the call the label names, else the turn.
    pub elapsed: Option<Duration>,
    /// Whether the agent waits for the user: the diamond, still.
    pub needs_you: bool,
    /// Whether the work is somewhere else, such as another Machine: quieter,
    /// in secondary.
    pub elsewhere: bool,
}
