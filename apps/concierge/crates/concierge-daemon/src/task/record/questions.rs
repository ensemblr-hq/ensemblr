//! Claude's Questions between `claude`, the store and clients (ADR 0038).

use concierge_core::TaskId;
use concierge_event::{AnsweredQuestion as StoredQuestion, TaskActivity};
use concierge_protocol::{
    AnsweredQuestion, EntryKind, Question, QuestionOption, QuestionPrompt, QuestionReply,
    plain_label,
};
use ensemblr_harness::{QuestionRequest, Reply, plain_text};

use super::capped;

/// Claude's Questions as clients see them. Labels stay as Claude wrote
/// them, since a reply names its option by label; a preview is capped like
/// an entry's text.
pub(crate) fn prompt(request: &QuestionRequest) -> QuestionPrompt {
    QuestionPrompt {
        request: request.id.as_str().to_owned(),
        questions: request
            .questions
            .iter()
            .map(|question| Question {
                question: question.question.clone(),
                header: question.header.clone(),
                multi_select: question.multi_select,
                options: question
                    .options
                    .iter()
                    .map(|option| QuestionOption {
                        label: option.label.clone(),
                        description: option.description.clone(),
                        preview: option.preview.as_deref().map(capped),
                        recommended: plain_label(&option.label) != option.label,
                    })
                    .collect(),
            })
            .collect(),
        agent: None,
    }
}

/// A client's reply as `ensemblr-claude` takes it.
pub(crate) fn reply(reply: QuestionReply) -> Reply {
    Reply {
        picked: reply.picked,
        other: reply.other,
        notes: reply.notes,
    }
}

/// What history keeps of Questions the user answered: each Question with
/// what Claude was told the answer is, and the note it carried.
pub(crate) fn answered(
    task: TaskId,
    request: &QuestionRequest,
    answers: Vec<Option<String>>,
    replies: &[Reply],
) -> TaskActivity {
    let questions = request
        .questions
        .iter()
        .zip(answers)
        .zip(replies)
        .map(|((question, answer), reply)| StoredQuestion {
            header: question.header.clone(),
            question: question.question.clone(),
            answer,
            notes: reply
                .notes
                .as_deref()
                .map(str::trim)
                .filter(|notes| !notes.is_empty())
                .map(str::to_owned),
        })
        .collect();
    TaskActivity::QuestionsAnswered {
        task,
        call: request.tool_use_id.clone(),
        questions,
        declined: false,
    }
}

/// What history keeps of Questions the user declined: the Questions, with
/// no answers.
pub(crate) fn declined(task: TaskId, request: &QuestionRequest) -> TaskActivity {
    let questions = request
        .questions
        .iter()
        .map(|question| StoredQuestion {
            header: question.header.clone(),
            question: question.question.clone(),
            answer: None,
            notes: None,
        })
        .collect();
    TaskActivity::QuestionsAnswered {
        task,
        call: request.tool_use_id.clone(),
        questions,
        declined: true,
    }
}

/// The history entry for answered or declined Questions.
pub(crate) fn entry_kind(
    call: Option<&String>,
    questions: &[StoredQuestion],
    declined: bool,
) -> EntryKind {
    EntryKind::Questions {
        call: call.cloned(),
        questions: questions
            .iter()
            .map(|question| AnsweredQuestion {
                header: question.header.clone(),
                question: question.question.clone(),
                answer: question.answer.as_deref().map(capped),
                notes: question.notes.as_deref().map(capped),
            })
            .collect(),
        declined,
    }
}

/// One line on what `agent` asks, for a notification: the first
/// question, and how many more there are.
pub(crate) fn summary(prompt: &QuestionPrompt, agent: &str) -> String {
    let Some(first) = prompt.questions.first() else {
        return format!("{agent} has a question.");
    };
    let question = plain_text(&first.question);
    match prompt.questions.len() {
        1 => question,
        count => format!("{question} (and {} more)", count - 1),
    }
}
