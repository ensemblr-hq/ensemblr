//! Each entry's lines: a prompt, an answer, thinking, a tool call, a
//! Subagent's card and what it opens to, the task list, a permission
//! request, Questions, a notice, a failure and a refused tool, a plan.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::failure::FailureDetail;
use ensemblr_core::message::{Message, Token};
use ensemblr_core::permission::{ApprovalAnswer, RefuseReason};
use ensemblr_core::timeline::{
    BackgroundPhase, EntryKind, SessionNotice, SubagentOutcome, TaskStatus, TimelineEntry,
    TimelineSeq, TurnFailure,
};
use ensemblr_ui::file_icon::Glyph;
use ensemblr_ui::timeline::{
    Answer, Approval, ApprovalOutcome, Attachment, CallState, ChoiceStyle, ContinueSwitch, Detail,
    Entry, Failure, InCard, Line, MenuChoice, Notice, Prompt, PromptState, Recovery, Stored,
    SubAgent, SubAgentResult, TaskItem, TaskList, TaskState, Thinking, ToBackground,
};
use gpui::SharedString;
use gpui::assets::IconName;
use serde_json::Value;

use super::calls::{self, Status};
use super::questions;
use super::turns::{Times, millis};
use super::{Facts, SignInFacts, Source};
use crate::model::chat::composer;
use crate::model::chat::echo::EchoState;
use crate::model::chat::failure;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;
use crate::strings::chat::timeline as words;

/// What a turn's permission requests do to its lines: a call that waits
/// takes the diamond, one denied is refused, and the request of a call
/// that shows the diamond draws no line of its own.
#[derive(Debug, Default)]
pub(super) struct Asks {
    /// Each call's state, and when its request was made.
    calls: HashMap<TimelineSeq, (CallState, i64)>,
    hidden: HashSet<TimelineSeq>,
    /// The answered question panels and the Control calls they replace.
    questions: questions::Pairings,
    /// Each Subagent's kind, by the call that launched it.
    kinds: HashMap<String, String>,
}

impl Asks {
    /// What `group`'s requests do to its calls.
    pub(super) fn of(group: &[(usize, &EntryRow)], facts: &Facts<'_>) -> Self {
        let mut asks = Self::default();
        for (_, row) in group {
            if let EntryKind::ToolCall { call, input, .. } = &row.entry.kind
                && let Some(kind) = input.get("subagent_type").and_then(Value::as_str)
            {
                asks.kinds.insert(call.clone(), kind.to_owned());
            }
        }
        for (_, row) in group {
            let EntryKind::ApprovalRequested {
                request,
                tool,
                input,
                ..
            } = &row.entry.kind
            else {
                continue;
            };
            let state = match ended(row) {
                Some(Ended::Answered(ApprovalAnswer::Deny)) => CallState::Refused,
                None if waits(facts, request) => CallState::AwaitingApproval,
                _ => continue,
            };
            let call = group.iter().find(|(_, call)| {
                matches!(&call.entry.kind, EntryKind::ToolCall { tool: of, input: with, .. }
                    if of == tool && with == input)
                    && calls::result(&call.followers).is_none_or(|(_, out)| out.is_error)
                    && !asks.calls.contains_key(&call.entry.seq)
            });
            if let Some((_, call)) = call {
                if state == CallState::AwaitingApproval {
                    asks.hidden.insert(row.entry.seq);
                }
                asks.calls.insert(call.entry.seq, (state, row.entry.at));
            }
        }
        asks.questions = questions::Pairings::of(group, |seq| {
            matches!(
                asks.calls.get(&seq),
                Some((CallState::Refused | CallState::AwaitingApproval, _))
            )
        });
        asks
    }
}

/// How a permission request ended.
enum Ended {
    Answered(ApprovalAnswer),
    Withdrawn,
}

fn ended(row: &EntryRow) -> Option<Ended> {
    row.followers
        .iter()
        .find_map(|follower| match &follower.kind {
            EntryKind::ApprovalAnswered { answer, .. } => Some(Ended::Answered(*answer)),
            EntryKind::ApprovalWithdrawn { .. } => Some(Ended::Withdrawn),
            _ => None,
        })
}

/// Whether the request `request` still waits for the user.
fn waits(facts: &Facts<'_>, request: &str) -> bool {
    facts.detail.is_none_or(|detail| {
        detail
            .approvals
            .iter()
            .any(|approval| approval.request == request)
    })
}

/// The lines of `row`, in a turn that runs when `running`.
pub(super) fn lines(
    row: &EntryRow,
    facts: &Facts<'_>,
    times: &Times,
    (asks, sent): (&Asks, Option<&str>),
    running: bool,
) -> Vec<Line> {
    let entry = &row.entry;
    let seq = entry.seq;
    let key = seq.0.to_string();
    let line = |shown: Entry| vec![Line::new(Source::Entry(seq).id(key.clone()), shown)];
    match &entry.kind {
        EntryKind::UserPrompt { .. } => line(prompt(row, facts)),
        EntryKind::Text { text, incomplete } => line(Entry::Answer(Answer {
            markdown: text.clone().into(),
            stopped: *incomplete,
            ..Answer::default()
        })),
        EntryKind::Thinking { text, .. } => line(Entry::Thinking(Thinking {
            text: text.clone().into(),
            took: times.before(seq).map(|before| millis(entry.at - before)),
            streaming: false,
            open: facts.open(seq, false),
        })),
        EntryKind::ToolCall { tool, .. } if calls::is_shown_elsewhere(tool) => Vec::new(),
        EntryKind::ToolCall { .. } if asks.questions.hidden.contains(&seq) => Vec::new(),
        EntryKind::ToolCall { tool, input, .. } => line(Entry::Tool(tool_call(
            entry,
            &row.followers,
            (tool, input),
            facts,
            asks,
        ))),
        EntryKind::SubagentStarted { call, description } => {
            subagent(row, description, asks.kinds.get(call), facts)
        }
        EntryKind::TaskList { items } => line(tasks(row, items, facts, running)),
        EntryKind::ApprovalRequested { .. } if asks.hidden.contains(&seq) => Vec::new(),
        EntryKind::ApprovalRequested {
            request,
            tool,
            input,
            ..
        } => line(approval(row, (request, tool, input), facts)),
        EntryKind::ToolRefused { tool, reason, .. } => {
            line(refused(entry.seq, tool, *reason, facts))
        }
        EntryKind::QuestionAsked { request, questions } => {
            line(Entry::Questions(questions::asked(
                row,
                request,
                questions,
                facts,
                asks.questions.replies.get(&seq),
            )))
        }
        EntryKind::Background { .. }
        | EntryKind::CommandOutput { .. }
        | EntryKind::Plan { .. }
        | EntryKind::PlanDecided { .. }
        | EntryKind::Notice { .. } => activity_lines(entry, facts, sent),
        EntryKind::Failure {
            failure: TurnFailure::Interrupted,
            ..
        } => line(Entry::Notice(Notice {
            text: words::YOU_STOPPED.into(),
            ..Notice::default()
        })),
        EntryKind::Failure { failure, detail } => {
            line(failed(entry, (*failure, detail.as_ref()), facts))
        }
        EntryKind::ToolResult { .. }
        | EntryKind::SubagentEnded { .. }
        | EntryKind::ApprovalWithdrawn { .. }
        | EntryKind::ApprovalAnswered { .. }
        | EntryKind::QuestionAnswered { .. } => Vec::new(),
    }
}

/// Builds activity, notice, and plan rows or slots, using the entry's
/// sequence for row ids and the timeline facts for expansion state.
///
/// `sent` holds the prompts already recorded.
fn activity_lines(entry: &TimelineEntry, facts: &Facts<'_>, sent: Option<&str>) -> Vec<Line> {
    let seq = entry.seq;
    let key = seq.0.to_string();
    match &entry.kind {
        EntryKind::Background {
            id,
            kind,
            description,
            phase:
                BackgroundPhase::Ended {
                    outcome,
                    summary,
                    kept,
                },
            ..
        } => vec![
            Line::new(
                Source::Entry(seq).id(key),
                Entry::BackgroundEnd(super::background::end(
                    (id, kind, description),
                    (outcome, summary),
                    kept.as_deref(),
                    facts.open(seq, false),
                )),
            )
            .as_compact(),
        ],
        EntryKind::Background { .. } => vec![
            Line::new(
                Source::Entry(seq).id(format!("background-{key}")),
                Entry::Slot,
            )
            .as_compact(),
        ],
        EntryKind::CommandOutput { command, markdown } => {
            let printed = Line::new(
                Source::Entry(seq).id(key.clone()),
                Entry::Printed(super::command_output::printed(
                    (command.as_deref(), sent),
                    markdown,
                    words::COMMAND_OUTPUT.get(),
                    facts.open(seq, false),
                )),
            );
            if super::command_output::hidden_lines(markdown) == 0 {
                vec![printed]
            } else {
                vec![
                    printed.as_compact(),
                    Line::new(Source::Entry(seq).id(format!("more-{key}")), Entry::Slot)
                        .as_compact(),
                ]
            }
        }
        EntryKind::Notice { notice, .. } if words::goal_notice(notice).is_some() => {
            vec![Line::new(Source::Entry(seq).id(format!("goal-{key}")), Entry::Slot).as_compact()]
        }
        EntryKind::Notice { notice, detail, .. } => vec![Line::new(
            Source::Entry(seq).id(key),
            Entry::Notice(Notice {
                text: words::named_notice(notice)
                    .unwrap_or_else(|| words::notice(notice).to_owned())
                    .into(),
                action: matches!(notice, SessionNotice::ConnectorDown { .. })
                    .then(|| words::recovery(failure::Recovery::OpenConnectors).into()),
                detail: detail_of(entry, detail.as_ref(), facts),
            }),
        )],
        EntryKind::Plan { .. } | EntryKind::PlanDecided { .. } => vec![Line::new(
            Source::Entry(seq).id(format!("plan-{key}")),
            Entry::Slot,
        )],
        _ => Vec::new(),
    }
}

/// A prompt the daemon recorded.
fn prompt(row: &EntryRow, facts: &Facts<'_>) -> Entry {
    let EntryKind::UserPrompt {
        text,
        steered,
        tokens,
        tray,
        continued_by,
        ..
    } = &row.entry.kind
    else {
        return Entry::Slot;
    };
    Entry::Prompt(Prompt {
        text: text.clone().into(),
        stored: tray.iter().map(stored).collect(),
        attachments: tokens
            .iter()
            .map(|token| attachment(&token.attachment))
            .collect(),
        inline: inline(tokens),
        can_branch: facts.detail.is_some_and(|detail| detail.can_branch),
        branch: facts
            .branch
            .filter(|(at, _)| *at == row.entry.seq)
            .map(|(_, state)| state.clone())
            .unwrap_or_default(),
        expanded: facts.open(row.entry.seq, false),
        note: match continued_by {
            Some(by) => Some(crate::model::chat::continue_row::sent_note(*by).into()),
            None => steered.then(|| words::STEERED.into()),
        },
        ..Prompt::default()
    })
}

/// The index in `rows` of the newest failed echo: the one a start block's
/// Retry resends. `None` when no echo failed.
pub(super) fn newest_failed_echo(rows: &[Row]) -> Option<usize> {
    rows.iter().rposition(|row| {
        matches!(
            row,
            Row::Pending {
                state: EchoState::Failed(_),
                ..
            }
        )
    })
}

/// A prompt sent and not yet recorded: "Sending…" under it, or why it
/// wasn't sent with Retry and Edit. When a start block says why
/// (`start_blocked`, true only for the newest failed echo, the one the
/// block's Retry resends), the failed prompt carries only "Not sent yet" and
/// Edit prompt: the block keeps the cause and Retry. Older failed prompts
/// keep their own reason and Retry.
pub(super) fn pending(id: u64, message: &Message, state: &EchoState, start_blocked: bool) -> Line {
    let state = match state {
        EchoState::Sending | EchoState::Deciding | EchoState::Queued | EchoState::Held(_) => {
            PromptState::Sending
        }
        EchoState::Failed(_) if start_blocked => PromptState::Unsent {
            note: crate::strings::chat::problems::NOT_SENT_YET.into(),
            recoveries: vec![Recovery {
                style: ChoiceStyle::Ghost,
                ..button(failure::Recovery::EditPrompt)
            }],
        },
        EchoState::Failed(reason) => PromptState::Refused {
            reason: reason.clone().into(),
            recoveries: [failure::Recovery::Retry, failure::Recovery::EditPrompt]
                .into_iter()
                .map(button)
                .collect(),
        },
    };
    Line::new(
        Source::Pending(id).id(format!("p{id}")),
        Entry::Prompt(Prompt {
            text: message.text.clone().into(),
            stored: message.tray.iter().map(stored).collect(),
            attachments: message
                .tokens
                .iter()
                .map(|token| attachment(&token.attachment))
                .collect(),
            inline: inline(&message.tokens),
            state,
            expanded: true,
            ..Prompt::default()
        }),
    )
}

fn stored(attachment: &ensemblr_core::attachment::Attachment) -> Stored {
    Stored {
        name: attachment.name.clone().into(),
        preview: attachment.preview.clone().unwrap_or_default().into(),
        path: attachment.path.clone(),
    }
}

/// Where each of `tokens` sits in its prompt's text, in bytes: its chip's
/// place in the words.
pub(crate) fn inline(tokens: &[Token]) -> Vec<Range<usize>> {
    tokens
        .iter()
        .map(|token| token.range.start as usize..token.range.end as usize)
        .collect()
}

/// A prompt's file, or its issue or pull request, as its chip shows it.
///
/// Read pictures aren't kept on the timeline: each shows as a chip.
/// A link's path is its page, a Session's or a terminal's its id:
/// the chip says its name instead. Returns the display attachment for `attachment`.
pub(crate) fn attachment(attachment: &ensemblr_core::attachment::Attachment) -> Attachment {
    Attachment {
        path: attachment.path.clone(),
        picture: None,
        is_picture: false,
        mentioned: false,
        icon: match attachment.kind {
            AttachmentKind::Folder => {
                ensemblr_ui::file_icon::folder(&attachment.name, false).into()
            }
            AttachmentKind::Image => IconName::Image.into(),
            AttachmentKind::TerminalSelection | AttachmentKind::Terminal => {
                IconName::SquareTerminal.into()
            }
            AttachmentKind::Diff => IconName::FilePen.into(),
            AttachmentKind::ReviewThreads => IconName::StickyNote.into(),
            AttachmentKind::File => ensemblr_ui::file_icon::file(&attachment.name).into(),
            AttachmentKind::Text | AttachmentKind::Issue => IconName::FileText.into(),
            AttachmentKind::LinearIssue => Glyph::Svg(composer::LINEAR_MARK),
            AttachmentKind::KaneoIssue => Glyph::Svg("icons/kaneo.svg"),
            AttachmentKind::GithubIssue | AttachmentKind::GitlabIssue => {
                Glyph::Svg(composer::ISSUE_MARK)
            }
            AttachmentKind::PullRequest | AttachmentKind::MergeRequest => {
                Glyph::Svg(composer::PULL_MARK)
            }
            AttachmentKind::Session => Glyph::Svg(composer::CHAT_MARK),
        },
        label: attachment
            .kind
            .is_reference()
            .then(|| attachment.name.clone().into()),
    }
}

/// A tool call's line.
fn tool_call(
    entry: &TimelineEntry,
    followers: &[TimelineEntry],
    call: (&str, &Value),
    facts: &Facts<'_>,
    asks: &Asks,
) -> ensemblr_ui::timeline::ToolCall {
    let approval = asks.calls.get(&entry.seq);
    let status = match approval {
        Some((CallState::Refused, _)) => Status::Refused,
        Some((CallState::AwaitingApproval, _)) => Status::Running,
        _ => Status::of(entry, followers, facts.running),
    };
    let output = calls::result(followers).map(|(_, output)| output);
    let open = facts.open(entry.seq, facts.calls_open);
    let line = calls::call(call, status, output, open, facts.root);
    let line = calls::name_worktree(line, call, output, facts.store);
    match approval {
        Some((CallState::AwaitingApproval, asked)) => waiting(line, *asked, facts),
        _ => movable(line, entry, facts),
    }
}

/// `line` of the call `entry`, offering to move its command to the background
/// while it runs and the Harness says it holds the turn, as `facts` tell.
fn movable(
    line: ensemblr_ui::timeline::ToolCall,
    entry: &TimelineEntry,
    facts: &Facts<'_>,
) -> ensemblr_ui::timeline::ToolCall {
    let EntryKind::ToolCall { call, .. } = &entry.kind else {
        return line;
    };
    let held = facts.detail.is_some_and(|detail| {
        !detail.activity.stale && detail.activity.foreground_calls.contains(call)
    });
    if line.state != CallState::Running || !held {
        return line;
    }
    let to_background = if facts.moves.contains(call) {
        ToBackground::Asked
    } else {
        ToBackground::Offered
    };
    ensemblr_ui::timeline::ToolCall {
        to_background,
        ..line
    }
}

/// `call` waiting for the user since `asked`: the diamond, and for how
/// long it has waited where the duration goes.
fn waiting(
    call: ensemblr_ui::timeline::ToolCall,
    asked: i64,
    facts: &Facts<'_>,
) -> ensemblr_ui::timeline::ToolCall {
    ensemblr_ui::timeline::ToolCall {
        state: CallState::AwaitingApproval,
        duration: Some(millis(facts.now - asked)),
        ..call
    }
}

/// A Subagent's card, and once opened its steps and its result. One that its
/// turn's end stopped has no honest duration, so it gets none.
fn subagent(
    row: &EntryRow,
    description: &str,
    kind: Option<&String>,
    facts: &Facts<'_>,
) -> Vec<Line> {
    let entry = &row.entry;
    let end = row
        .followers
        .iter()
        .find_map(|follower| match &follower.kind {
            EntryKind::SubagentEnded {
                outcome, summary, ..
            } => Some((follower, *outcome, summary.as_str())),
            _ => None,
        });
    let state = match end.map(|(_, outcome, _)| outcome) {
        Some(SubagentOutcome::Completed) => CallState::Done,
        Some(SubagentOutcome::Failed) => CallState::Failed { reason: None },
        None if facts.running == Some(entry.turn) => CallState::Running,
        Some(SubagentOutcome::Stopped) | None => CallState::Stopped,
    };
    let at_work = state == CallState::Running;
    let took = end
        .map(|(ended, ..)| ended.at)
        .or_else(|| at_work.then_some(facts.now))
        .map(|end| millis(end - entry.at));
    let open = facts.open(entry.seq, at_work);
    let calls: Vec<&TimelineEntry> = row
        .steps
        .iter()
        .map(Arc::as_ref)
        .filter(|step| matches!(step.kind, EntryKind::ToolCall { .. }))
        .collect();
    let key = entry.seq.0.to_string();
    let card = Line::new(
        Source::Entry(entry.seq).id(key.clone()),
        Entry::SubAgent(SubAgent {
            asked: description.to_owned().into(),
            kind: kind.map(|kind| kind.clone().into()),
            mark: None,
            steps: calls.len(),
            took,
            state,
            open,
            stacked: false,
            stoppable: false,
        }),
    );
    if !open {
        return vec![card];
    }
    let running = at_work.then_some(entry.turn);
    let mut results: HashMap<&str, Vec<TimelineEntry>> = HashMap::new();
    for step in &row.steps {
        if let EntryKind::ToolResult { call, .. } = &step.kind {
            results
                .entry(call.as_str())
                .or_default()
                .push(TimelineEntry::clone(step));
        }
    }
    let steps = calls
        .iter()
        .filter_map(|step| step_line(step, &results, running, facts));
    let (from, result) = match end {
        Some((ended, SubagentOutcome::Failed, summary)) => {
            (ended.seq, subagent_failed(ended.seq, summary, facts))
        }
        Some((_, _, summary)) if !summary.is_empty() => (
            entry.seq,
            SubAgentResult::Reported {
                markdown: summary.to_owned().into(),
                refused: false,
            },
        ),
        None if at_work => (
            entry.seq,
            SubAgentResult::Nothing(words::NOTHING_YET.into()),
        ),
        _ => (
            entry.seq,
            SubAgentResult::Nothing(words::STOPPED_EARLY.into()),
        ),
    };
    std::iter::once(card)
        .chain(steps)
        .chain([Line::new(
            Source::Entry(from).id(format!("{key}-result")),
            Entry::SubAgentResult(result),
        )
        .as_card_step(InCard::Last { stacked: false })])
        .collect()
}

/// Why a Subagent failed: what it `said` at its end, the entry `ended`, sits
/// behind Details, which folds apart from the card. The Harness runs its own
/// Subagents and doesn't say what kind of failure it was.
fn subagent_failed(ended: TimelineSeq, said: &str, facts: &Facts<'_>) -> SubAgentResult {
    let detail = (!said.is_empty())
        .then(|| ensemblr_ui::failures::detail(said, None, facts.open(ended, false)));
    SubAgentResult::Failed(Box::new(ensemblr_ui::failures::of_agent(
        TurnFailure::Other,
        words::agent_name(facts.agent),
        facts.agent.and_then(failure::harness_of),
        detail,
    )))
}

/// One of a Subagent's calls, as a step of its card, `results` holding
/// the card's results by their call's id.
fn step_line(
    step: &TimelineEntry,
    results: &HashMap<&str, Vec<TimelineEntry>>,
    running: Option<u32>,
    facts: &Facts<'_>,
) -> Option<Line> {
    let EntryKind::ToolCall { call, tool, input } = &step.kind else {
        return None;
    };
    let results = results.get(call.as_str()).map_or(&[][..], Vec::as_slice);
    let status = Status::of(step, results, running);
    let output = calls::result(results).map(|(_, output)| output);
    let open = facts.open(step.seq, false);
    let line = calls::call((tool, input), status, output, open, facts.root);
    let line = calls::name_worktree(line, (tool, input), output, facts.store);
    let line = movable(line, step, facts);
    Some(
        Line::new(
            Source::Entry(step.seq).id(step.seq.0.to_string()),
            Entry::Tool(line),
        )
        .as_card_step(InCard::Inside),
    )
}

/// The turn's task list as it last wrote it: open while the turn runs.
fn tasks(
    row: &EntryRow,
    items: &[ensemblr_core::timeline::TaskItem],
    facts: &Facts<'_>,
    running: bool,
) -> Entry {
    let items = row
        .followers
        .iter()
        .rev()
        .find_map(|follower| match &follower.kind {
            EntryKind::TaskList { items } => Some(items.as_slice()),
            _ => None,
        })
        .unwrap_or(items);
    Entry::Tasks(TaskList {
        items: items
            .iter()
            .map(|item| TaskItem {
                text: if item.status == TaskStatus::InProgress && !item.active_form.is_empty() {
                    item.active_form.clone().into()
                } else {
                    item.content.clone().into()
                },
                state: match item.status {
                    TaskStatus::Pending => TaskState::ToDo,
                    TaskStatus::InProgress => TaskState::Doing,
                    TaskStatus::Completed => TaskState::Done,
                },
            })
            .collect(),
        open: facts.open(row.entry.seq, running),
    })
}

/// A permission request: resolved, one line; still waiting with no call
/// to carry the diamond, the call's line with it.
fn approval(
    row: &EntryRow,
    (request, tool, input): (&str, &str, &Value),
    facts: &Facts<'_>,
) -> Entry {
    let said = calls::said(tool, input, facts.root).call;
    let call = calls::name_worktree(said, (tool, input), None, facts.store);
    let (outcome, word) = match ended(row) {
        Some(Ended::Answered(answer)) => (
            match answer {
                ApprovalAnswer::Deny => ApprovalOutcome::Denied,
                ApprovalAnswer::Allow | ApprovalAnswer::AllowForSession => ApprovalOutcome::Allowed,
            },
            words::answered(answer),
        ),
        None if waits(facts, request) => {
            return Entry::Tool(waiting(call, row.entry.at, facts));
        }
        Some(Ended::Withdrawn) | None => (ApprovalOutcome::Withdrawn, words::WITHDRAWN.get()),
    };
    Entry::Approval(Approval::Resolved {
        outcome,
        word: word.into(),
        sentence: call.verb,
        trigger: call.target,
        sentence_after: call.verb_after,
        lasting: None,
    })
}

/// A failed turn: what happened, what happens next, the Harness's words
/// behind Details, and only the recoveries it earns. Only the newest
/// failure, the one that ended the newest turn, has a primary button, a
/// countdown and the Continue at reset switch; older rows keep the
/// sentence, Details and secondary recoveries. A signed-out row's Sign in
/// is drawn in place whenever Setup can run it.
fn failed(
    entry: &TimelineEntry,
    (failure, detail): (TurnFailure, Option<&FailureDetail>),
    facts: &Facts<'_>,
) -> Entry {
    let latest = facts.resets.latest_failure == Some(entry.seq);
    let sign_in = facts
        .resets
        .sign_in
        .filter(|_| failure == TurnFailure::NotSignedIn);
    let (switch, armed) = reset_switch(entry.seq, failure, facts);
    let mut recoveries: Vec<Recovery> = failure::recoveries_on(failure, facts.agent)
        .into_iter()
        .map(|recovery| match (recovery, sign_in) {
            (failure::Recovery::SignIn, Some(_)) => Recovery {
                id: ensemblr_ui::timeline::SLOT_ID.into(),
                ..button(recovery)
            },
            (failure::Recovery::Retry, Some(sign_in)) => Recovery {
                disabled: sign_in.running,
                ..button(recovery)
            },
            (failure::Recovery::Continue, _) if switch.is_some() => Recovery {
                label: words::CONTINUE_NOW.into(),
                ..button(recovery)
            },
            _ => button(recovery),
        })
        .collect();
    if latest {
        primary_of(&mut recoveries, sign_in, switch.is_some());
    }
    Entry::Failure(Failure {
        title: words::failure(failure, facts.agent).into(),
        command: ensemblr_ui::failures::sign_in_command(
            failure,
            facts.agent.and_then(failure::harness_of),
        ),
        next: words::failure_next(failure, facts.agent)
            .or_else(|| reset_passed(failure, facts.now))
            .map(SharedString::from),
        recoveries,
        resets_at: match failure {
            TurnFailure::RateLimit {
                resets_at: Some(at),
            } if latest && at > facts.now => u64::try_from(at).ok(),
            _ => None,
        },
        detail: detail_of(entry, detail, facts),
        switch,
        armed,
    })
}

/// "It reset at 22:29." for a rate limit once its reset (`failure`'s, in
/// milliseconds since the Unix epoch) is at or before `now`, on the newest
/// row too, where it replaces the countdown and the switch stays.
fn reset_passed(failure: TurnFailure, now: i64) -> Option<String> {
    let TurnFailure::RateLimit {
        resets_at: Some(at),
    } = failure
    else {
        return None;
    };
    (at <= now)
        .then(|| u64::try_from(at).ok())
        .flatten()
        .map(|at| words::reset_passed(&ensemblr_ui::clock::time_of_day(at)))
}

/// Makes the first recovery of the newest failure primary: Retry once a
/// sign-in is done, never while one runs; no Continue while the switch
/// shows, on or off, since the switch is then the main control.
fn primary_of(recoveries: &mut [Recovery], sign_in: Option<SignInFacts>, switch: bool) {
    let wait = sign_in.is_some_and(|sign_in| sign_in.running || !sign_in.signed_in);
    let first = recoveries.iter_mut().find(|recovery| {
        recovery.id != ensemblr_ui::timeline::SLOT_ID
            && !(wait && recovery.id == failure::Recovery::Retry.id())
            && !(switch && recovery.id == failure::Recovery::Continue.id())
    });
    if let Some(first) = first {
        first.style = ChoiceStyle::Primary;
    }
}

/// The Continue at reset switch of the newest failure's row when its
/// reset is known, and the tail of the countdown line while one is armed.
fn reset_switch(
    seq: TimelineSeq,
    failure: TurnFailure,
    facts: &Facts<'_>,
) -> (Option<ContinueSwitch>, Option<SharedString>) {
    if facts.resets.latest_failure != Some(seq) {
        return (None, None);
    }
    let row = crate::model::chat::continue_row::continue_row(failure, facts.resets.armed);
    if !row.shown {
        return (None, None);
    }
    let armed = row.at.and_then(|at| u64::try_from(at).ok()).and_then(|at| {
        let time = ensemblr_ui::clock::time_of_day(at);
        crate::model::chat::continue_row::armed_line(row, &time)
    });
    let switch = ContinueSwitch {
        label: crate::strings::chat::problems::CONTINUE_AT_RESET.into(),
        tooltip: words::CONTINUE_AT_RESET_TIP.into(),
        on: row.on,
        refused: facts.resets.refused.map(Into::into),
    };
    (Some(switch), armed.map(Into::into))
}

/// The Details disclosure of `detail`: the Harness's words and the HTTP
/// status on its own line, open when the user opened the entry.
fn detail_of(
    entry: &TimelineEntry,
    detail: Option<&FailureDetail>,
    facts: &Facts<'_>,
) -> Option<Detail> {
    detail.map(|detail| {
        let open = facts.open(entry.seq, false);
        ensemblr_ui::failures::detail(&detail.text, detail.http_status, open)
    })
}

/// A tool the daemon refused, and why. Details names the rule; the row
/// offers the one recovery that lifts it: the Permission mode menu for a
/// Read only refusal, and Turn off for Plan Mode or AFK only while that mode
/// is still on. The mode names and lines are Settings' Security pane's.
fn refused(seq: TimelineSeq, tool: &str, reason: RefuseReason, facts: &Facts<'_>) -> Entry {
    let mode = facts.detail.map(|detail| detail.mode);
    let modes = facts.resets.modes;
    let offers = failure::refused_recoveries(reason)
        .iter()
        .filter(|recovery| match recovery {
            failure::Recovery::TurnOffPlanMode => modes.is_none_or(|modes| modes.plan),
            failure::Recovery::TurnOffAfk => modes.is_none_or(|modes| modes.afk),
            _ => true,
        });
    Entry::Failure(Failure {
        title: words::refused(tool, reason).into(),
        command: None,
        next: None,
        detail: Some(Detail {
            label: crate::strings::chat::problems::DETAILS.into(),
            text: vec![words::refused_rule(reason)],
            status: None,
            open: facts.open(seq, false),
        }),
        switch: None,
        armed: None,
        recoveries: offers
            .map(|recovery| Recovery {
                menu: if *recovery == failure::Recovery::ChangePermissionMode {
                    ensemblr_core::permission::PermissionMode::ALL
                        .iter()
                        .map(|choice| {
                            let (name, line) =
                                crate::strings::repo_settings::permission_mode(*choice);
                            MenuChoice {
                                id: failure::mode_id(*choice).into(),
                                label: name.into(),
                                detail: Some(line.into()),
                                checked: mode == Some(*choice),
                            }
                        })
                        .collect()
                } else {
                    Vec::new()
                },
                ..button(*recovery)
            })
            .collect(),
        resets_at: None,
    })
}

/// A recovery's button.
fn button(recovery: failure::Recovery) -> Recovery {
    Recovery {
        id: recovery.id().into(),
        label: words::recovery(recovery).into(),
        tooltip: None,
        style: ChoiceStyle::Outline,
        disabled: false,
        menu: Vec::new(),
    }
}
