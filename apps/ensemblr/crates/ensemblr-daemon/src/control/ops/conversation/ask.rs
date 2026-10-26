//! What reaches the user or the Session's own record: the questionnaire,
//! a plan's submission, the brief and the tool inventory, and
//! `message_concierge`, which has nobody to reach until phase 13.

use std::sync::Arc;

use ensemblr_control::args::conversation::{
    AskUserQuestion, ExitPlanMode, HEADER_MAX, Question, ReportToolInventory,
};
use ensemblr_control::{Code, Envelope, Origin, Reply};
use ensemblr_core::timeline::EntryKind;
use ensemblr_harness::{PermissionRequestId, QuestionRequest};
use ensemblr_policy::reason;
use ensemblr_protocol::{AgentFailure, Failure, QuestionReply};
use serde_json::{Value, json};

use super::scope::{self, denied, failed, invalid, not_found};
use crate::sessions::{self, Answered, Asked};
use crate::shared::Shared;

/// The most tool names an inventory keeps.
const INVENTORY_MAX: usize = 2_000;

/// The summary of a questionnaire that another one held off.
const BUSY: &str = "Not answered: another questionnaire of this conversation is in front of the \
     user, and one waits at a time. This wasn't a decline: ask again once it is answered.";

/// The summary of a questionnaire withdrawn before the user answered.
const WITHDRAWN: &str = "Not answered: the questions were withdrawn before the user answered \
     (the turn ended, or the conversation stopped). This wasn't a decline: ask again if you \
     still need to know.";

/// The summary of a questionnaire the user dismissed.
const DECLINED: &str = "The user dismissed the questions without answering. Don't ask them \
     again: decide yourself, and say in your report what you assumed.";

/// `ask_user_question`: the Questions in the caller's question slot, in
/// place of its tab's composer, held with no timeout until the user
/// answers or dismisses them, the turn ends, or the call goes away.
pub(super) async fn questions(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: AskUserQuestion,
) -> Reply {
    let session = scope::own(origin)?;
    let request = asked(&args.questions)?;
    let questions: Vec<String> = request
        .questions
        .iter()
        .map(|question| question.question.clone())
        .collect();
    let held = sessions::ask(shared, session, request).await.map_err(|_| {
        not_found("Your conversation isn't running, so there is nowhere to ask. Carry on.")
    })?;
    let questionnaire = match held {
        Ok(questionnaire) => questionnaire,
        Err(Asked::Afk) => return Err(denied(reason::AFK_QUESTION)),
        Err(Asked::Busy | Asked::Held) => return Ok(unanswered(BUSY)),
    };
    match questionnaire.answered().await {
        Some(Answered::Replies { replies, answers }) => {
            Ok(answered(&questions, &replies, &answers))
        }
        Some(Answered::Declined) => Ok(json!({
            "answers": [],
            "cancelled": true,
            "summary": DECLINED,
        })),
        None => Ok(unanswered(WITHDRAWN)),
    }
}

/// The Questions as a Harness's own are read, each header trimmed to
/// [`HEADER_MAX`] (Q14), under a request id of the control layer's.
fn asked(questions: &[Question]) -> Result<QuestionRequest, Envelope> {
    let questions: Vec<Value> = questions
        .iter()
        .map(|question| {
            let header = question.header.as_deref().unwrap_or_default().trim();
            let options: Vec<Value> = question
                .options
                .iter()
                .map(|option| {
                    json!({
                        "label": option.label.trim(),
                        "description": option.description.as_deref().unwrap_or_default().trim(),
                    })
                })
                .collect();
            json!({
                "question": question.question.trim(),
                "header": ensemblr_control::fit::head(header, HEADER_MAX).text,
                "multiSelect": question.multi_select == Some(true),
                "options": options,
            })
        })
        .collect();
    let id = PermissionRequestId::new(format!("control-{}", uuid::Uuid::now_v7()));
    QuestionRequest::read(id, &json!({ "questions": questions }), None)
        .ok_or_else(|| invalid("The questions don't read. Ask one to four, each with options."))
}

/// A questionnaire that came back unanswered, saying why in `summary`.
fn unanswered(summary: &str) -> Value {
    json!({ "answers": [], "cancelled": false, "summary": summary })
}

/// The user's answers, and the summary the daemon renders from them.
fn answered(questions: &[String], replies: &[QuestionReply], answers: &[Option<String>]) -> Value {
    let mut lines = Vec::with_capacity(questions.len());
    let mut shown = Vec::with_capacity(questions.len());
    for (index, question) in questions.iter().enumerate() {
        let reply = replies.get(index);
        let answer = answers.get(index).cloned().flatten();
        let said = answer.as_deref().unwrap_or("(no answer)");
        let line = match reply.and_then(|reply| reply.notes.as_deref()) {
            Some(note) => format!("{}. {question} → {said} (note: {note})", index + 1),
            None => format!("{}. {question} → {said}", index + 1),
        };
        lines.push(line);
        shown.push(json!({
            "question": question,
            "picked": reply.map(|reply| reply.picked.clone()).unwrap_or_default(),
            "other": reply.and_then(|reply| reply.other.clone()),
        }));
    }
    json!({
        "answers": shown,
        "cancelled": false,
        "summary": format!("The user answered:\n{}", lines.join("\n")),
    })
}

/// `exit_plan_mode`: phase 11's `plans::submit`, then the plan in the
/// timeline; the answer tells the model to end its turn.
pub(super) async fn exit_plan_mode(
    shared: &Arc<Shared>,
    origin: &Origin,
    args: ExitPlanMode,
) -> Reply {
    let session = scope::own(origin)?;
    // One submission per call, as the gate's is per tool call.
    let call = format!("control-{}", uuid::Uuid::now_v7());
    let submitted =
        crate::plans::submit(shared, session, &call, Some(&args.title), &args.plan).await;
    let record = submitted.map_err(|failure| match failure {
        Failure::Agent(AgentFailure::NotPlanning { .. }) => denied(reason::NOT_PLANNING),
        Failure::Agent(AgentFailure::PlanTooLong { limit }) => invalid(format!(
            "The plan is longer than the {limit} characters Ensemblr keeps. Shorten it, then \
             submit the whole plan again."
        )),
        failure => failed(origin, &failure),
    })?;
    let entry = EntryKind::Plan {
        title: record.title,
        path: record.path.clone(),
        revision: record.revision,
        markdown: args.plan,
    };
    sessions::modes::note(shared, session, vec![entry]).await;
    Ok(json!({ "planPath": record.path, "summary": reason::PLAN_SUBMITTED }))
}

/// `message_concierge`: no Concierge connects to Ensemblr in this build
/// (phase 13 brings it), so there is nothing to deliver to.
pub(super) fn message_concierge(origin: &Origin) -> Reply {
    let _ = origin;
    Err(Envelope::new(
        Code::NotFound,
        "No Concierge is connected to Ensemblr, so the message can't be delivered. Put it in your \
         final message instead.",
    ))
}

/// `getSessionBrief`: the per-turn blocks the daemon puts in the caller's
/// turns, as they stand now (ADR 0110: every Harness gets them in its
/// preamble too).
pub(super) fn session_brief(shared: &Shared, origin: &Origin) -> Reply {
    let session = scope::own(origin)?;
    let brief = sessions::modes::brief(shared, session)
        .ok_or_else(|| not_found("Your conversation isn't recorded. Carry on."))?;
    Ok(json!({
        "rolePlaybook": null,
        "upkeep": brief.upkeep,
        "planRefinement": brief.refinement,
        "afkDirective": brief.afk,
        "issueDirective": null,
        "language": null,
    }))
}

/// `reportToolInventory`: the tools the caller's Harness holds, into its
/// Session's detail.
pub(super) fn tool_inventory(shared: &Shared, origin: &Origin, args: ReportToolInventory) -> Reply {
    let session = scope::own(origin)?;
    let feed = shared
        .live
        .hub
        .session(session)
        .ok_or_else(|| not_found("Your conversation isn't recorded. Carry on."))?;
    let mut tools = args.tools;
    tools.truncate(INVENTORY_MAX);
    feed.update_detail(|detail| detail.tools = Some(tools));
    Ok(json!({}))
}
