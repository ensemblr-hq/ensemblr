//! The Task's history in the shared timeline's words (ADR 0131): each row
//! `model::rows` lays out becomes one `ensemblr_ui::timeline::Line`, drawn
//! with Concierge's preset. A line's key is what the old rows were keyed
//! by: an item's index, a turn's first item, a pending message's place.
//! Its source is the row's index in the history, which the callbacks
//! (`task_view::column`) find the row by again.

mod calls;
mod failures;
pub(super) mod prompts;
mod tiles;

use concierge_client::{Author, NoticeRemedy, Resolution, plain_label};
use ensemblr_ui::timeline::{
    Answer, Answered, Approval, ApprovalOutcome, Asked, Entry, Id, InCard, Line, Notice, Printed,
    Questions,
};
use gpui::{App, Entity};

use crate::model::permission::PermissionLine;
use crate::model::rows::{Row, Step};
use crate::model::timeline::{AnsweredQuestions, Item};
use crate::model::tool_words::answered_questions;
use crate::ui::task_view::TaskView;
use crate::words::{tr, tr_with};

/// The key of the line the Question card sits in.
pub(super) const ASKING: &str = "asking";

/// The key of the answer streaming in, which its `TextView` keeps.
pub(super) const PARTIAL: &str = "partial";

/// The line of `row`, the history's row at `index`.
pub(super) fn line_of(view: &Entity<TaskView>, index: usize, row: &Row, cx: &mut App) -> Line {
    match row {
        Row::Item { item, answer, step } => {
            let line = item_line(view, index, *item, *answer, cx);
            as_step(line, *step)
        }
        Row::Tool {
            item,
            open,
            step,
            cut_off,
            ..
        } => {
            let line = calls::tool(view, (index, *item), (*open, *cut_off), cx);
            as_step(line, *step)
        }
        Row::Subagent {
            item,
            state,
            tools,
            open,
            stacked,
        } => calls::subagent(view, (index, *item), *state, *tools, (*open, *stacked), cx),
        Row::SubagentEnd {
            item,
            state,
            stacked,
        } => calls::subagent_end(view, (index, *item), *state, cx)
            .as_card_step(InCard::Last { stacked: *stacked }),
        Row::Work {
            turn,
            summary,
            open,
        } => calls::work(index, *turn, summary, *open),
        Row::Outputs { turn, files, all } => {
            tiles::outputs(view, (index, *turn), (files, *all), cx)
        }
        Row::Partial => {
            let partial = view.read(cx).model.read(cx).timeline().partial();
            Line::new(
                Id::new(PARTIAL, index),
                Entry::Answer(Answer {
                    markdown: partial.unwrap_or_default().to_owned().into(),
                    streaming: true,
                    ..Answer::default()
                }),
            )
        }
        Row::Pending { id, .. } => prompts::pending(view, index, *id, cx),
        Row::Held { text, attachments } => prompts::held(view, index, (text, attachments), cx),
        Row::Elsewhere { machine, by } => calls::elsewhere(index, machine, by.as_deref()),
        Row::Working => calls::working(view, index, cx),
        Row::Asking => Line::new(Id::new(ASKING, index), Entry::Slot),
    }
}

/// `line`, as the step that `step` says it is.
const fn as_step(line: Line, step: Step) -> Line {
    match step {
        Step::No => line,
        Step::Work => line.as_step(),
        Step::Card(place) => line.as_card_step(place),
    }
}

/// The line of the item at `item`, a message, a notice or a failed turn;
/// `answer` when it is Claude's answer to a turn that is over. A notice of a turn
/// the user picked up again needs no second Continue.
fn item_line(
    view: &Entity<TaskView>,
    index: usize,
    item: usize,
    answer: bool,
    cx: &mut App,
) -> Line {
    let id = Id::new(item.to_string(), index);
    let this = view.read(cx);
    let model = this.model.read(cx);
    let entry = match model.timeline().items().get(item).cloned() {
        Some(Item::Message {
            author: Author::User,
            text,
            attachments,
            mentions,
            sender,
        }) => {
            return prompts::sent(
                view,
                id,
                (&text, sender.as_deref()),
                (&attachments, &mentions),
                cx,
            );
        }
        Some(Item::Message { text, .. }) => Entry::Answer(Answer {
            markdown: text.into(),
            last: answer,
            latest: answer && this.history.newest_answer() == Some(item),
            copied: this.copied == Some(item),
            ..Answer::default()
        }),
        Some(Item::Notice { text, remedy }) => {
            let remedy = remedy.filter(|remedy| {
                !matches!(remedy, NoticeRemedy::Continue)
                    || !model.timeline().user_wrote_after(item)
            });
            Entry::Notice(Notice {
                text: text.text().into_owned().into(),
                action: remedy.as_ref().map(|remedy| remedy_label(remedy).into()),
                ..Notice::default()
            })
        }
        Some(Item::Failure(failed)) => Entry::Failure(failures::turn(view, item, &failed, cx)),
        Some(Item::CommandOutput { command, text }) => Entry::Printed(Printed {
            label: command
                .map_or_else(
                    || tr("timeline-command-output").to_owned(),
                    |name| format!("/{name}"),
                )
                .into(),
            markdown: text.into(),
        }),
        Some(Item::Questions(asked)) => Entry::Questions(Questions::Answered(answered(
            &asked,
            model.harness().agent(),
        ))),
        Some(Item::Permission(line)) => Entry::Approval(resolved(&line)),
        Some(Item::Tool(_) | Item::Output { .. }) | None => Entry::Slot,
    };
    Line::new(id, entry)
}

/// What a notice's link says.
pub(super) fn remedy_label(remedy: &NoticeRemedy) -> &'static str {
    match remedy {
        NoticeRemedy::NetworkSettings { .. } => tr("timeline-open-network-settings"),
        NoticeRemedy::Connectors { .. } => tr("timeline-open-connectors"),
        NoticeRemedy::Continue => tr("timeline-continue"),
    }
}

/// Questions `agent` asked, as the history keeps them.
fn answered(asked: &AnsweredQuestions, agent: &str) -> Answered {
    let count = asked.questions.len();
    let title = if asked.declined {
        tr_with(
            "timeline-declined-questions",
            &[("agent", agent.into()), ("count", count.into())],
        )
    } else {
        let answered = asked
            .questions
            .iter()
            .filter(|question| question.answer.is_some())
            .count();
        answered_questions(answered, count)
    };
    Answered {
        title: title.into(),
        asked: asked
            .questions
            .iter()
            .map(|question| Asked {
                header: Some(question.header.trim())
                    .filter(|header| !header.is_empty())
                    .map(|header| header.to_owned().into()),
                question: question.question.clone().into(),
                picks: question
                    .answer
                    .as_deref()
                    .map(|answer| vec![shown_answer(answer).into()])
                    .unwrap_or_default(),
                notes: question.notes.clone().map(Into::into),
            })
            .collect(),
        declined: asked.declined,
        took: None,
    }
}

/// Returns the joined `answer` with each option's recommendation marker removed.
fn shown_answer(answer: &str) -> String {
    answer
        .split(", ")
        .map(plain_label)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A permission prompt that ended, as its line. What an "Allowed for the
/// rest of this Task" covers goes under it.
fn resolved(line: &PermissionLine) -> Approval {
    let (outcome, word) = match line.resolution {
        Resolution::Allowed | Resolution::AllowedForTask => {
            (ApprovalOutcome::Allowed, tr("timeline-approval-allowed"))
        }
        Resolution::Denied => (ApprovalOutcome::Denied, tr("timeline-approval-denied")),
        Resolution::Withdrawn => (
            ApprovalOutcome::Withdrawn,
            tr("timeline-approval-withdrawn"),
        ),
    };
    Approval::Resolved {
        outcome,
        word: word.into(),
        sentence: line.sentence().into(),
        trigger: line.trigger.clone().map(Into::into),
        sentence_after: None,
        lasting: (line.resolution == Resolution::AllowedForTask).then(|| line.outcome().into()),
    }
}

#[cfg(test)]
mod tests {
    use concierge_client::AnsweredQuestion;

    use super::{AnsweredQuestions, answered};

    /// Builds a recorded question with optional answer and room for a header.
    fn question(header: &str, answer: Option<&str>) -> AnsweredQuestion {
        AnsweredQuestion {
            header: header.to_owned(),
            question: "Which?".to_owned(),
            answer: answer.map(str::to_owned),
            notes: None,
        }
    }

    /// Each recommendation marker is removed from the one joined answer.
    #[test]
    fn the_recommended_mark_comes_off_each_answer() {
        let panel = answered(
            &AnsweredQuestions {
                questions: vec![question(
                    "",
                    Some("One table (Recommended), Payment status (Recommended)"),
                )],
                declined: false,
            },
            "Claude",
        );
        assert_eq!(panel.asked[0].picks, ["One table, Payment status"]);
    }

    /// Concierge counts recorded answers and displays stored text with its original commas.
    #[test]
    fn answered_history_uses_headers_whole_picks_and_the_number_answered() {
        for (answers, title) in [
            (
                [Some("Tuesday, if possible (Recommended)"), None],
                "You answered 1 of 2 questions",
            ),
            (
                [Some("Tuesday, if possible"), Some("Yes")],
                "You answered 2 questions",
            ),
            ([None, None], "You left 2 questions unanswered"),
        ] {
            let panel = answered(
                &AnsweredQuestions {
                    questions: vec![question("Schedule", answers[0]), question("", answers[1])],
                    declined: false,
                },
                "Claude",
            );
            assert_eq!(panel.title, title);
            assert_eq!(panel.asked[0].header.as_deref(), Some("Schedule"));
            assert_eq!(panel.asked[1].header, None);
            if answers[0].is_some() {
                assert_eq!(panel.asked[0].picks, ["Tuesday, if possible"]);
            }
        }
    }
}
