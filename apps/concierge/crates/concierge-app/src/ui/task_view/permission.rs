//! A permission request Claude waits on, as the shared timeline's approval
//! card above the composer (ADR 0131): what the call does, why Concierge
//! asks (ADR 0084) and what made it ask, then Details on the left and Deny,
//! "Allow for the rest of this Task" when the prompt offers it, and Allow,
//! which reads "Allow once" beside it. The history keeps each prompt as one
//! line once it ended (`task_view::lines`).

use concierge_client::PermissionPrompt;
use concierge_core::AskReason;
use ensemblr_ui::timeline::{ApprovalCard, Choice, ChoiceStyle, Id, Why, WhyTone};

use super::column::{ALLOW, ALLOW_FOR_TASK, DENY};
use super::shortened;
use crate::model::grants::HELD_BACK;
use crate::model::permission::{self, PromptWhy};
use crate::model::timeline::ToolCall;
use crate::model::tool_words::words;
use crate::words::{tr, tr_with};

/// What the card of `prompt` shows, which `agent` asks unless it names a
/// Subagent: `answering` while its answer is on its
/// way, `held_back` while Computer use holds the Task's prompts back, and
/// `details_open` when the user opened Details.
pub(super) fn permission_card(
    prompt: &PermissionPrompt,
    agent: &str,
    (answering, held_back): (bool, bool),
    details_open: bool,
) -> (Id, ApprovalCard) {
    let tool = prompt
        .display_name
        .clone()
        .unwrap_or_else(|| prompt.tool.clone());
    let why = PromptWhy::of(prompt);
    // The card leads with what the call does, when Claude said, and says
    // under it what kind of thing it is; the tool's name is in Details.
    let agent = prompt
        .agent
        .as_ref()
        .map_or(agent, |asker| asker.harness.agent());
    let asked = permission::asked(agent, &prompt.tool, &tool);
    let (title, subtitle) = match prompt.description.clone() {
        Some(description) => (description, Some(asked)),
        None => (asked, None),
    };
    let tone = match prompt.why {
        AskReason::PermanentDelete => WhyTone::Warning,
        AskReason::ApprovalMode => WhyTone::Note,
        _ => WhyTone::Plain,
    };
    let kind = words(
        &ToolCall {
            call: String::new(),
            tool: prompt.tool.clone(),
            input: prompt.input.clone(),
            result: None,
            agent: None,
        },
        true,
        &[],
    )
    .kind;
    let card = ApprovalCard {
        request: prompt.request.clone().into(),
        asker: prompt
            .agent
            .as_ref()
            .map(|asker| permission::asker(asker).into()),
        kind,
        title: title.into(),
        subtitle: subtitle.map(Into::into),
        position: None,
        why: Some(Why {
            sentence: why.sentence.clone().into(),
            tone,
        }),
        trigger: why.trigger.clone().map(Into::into),
        reason: prompt.reason.clone().map(Into::into),
        held: held_back.then(|| {
            tr_with(
                "timeline-permission-held",
                &[("held", HELD_BACK.trim_end_matches('.').into())],
            )
            .into()
        }),
        input: shortened(&prompt.input).into(),
        details_open,
        choices: choices(&why, answering, held_back),
    };
    (Id::new(prompt.request.clone(), 0), card)
}

/// Deny, the lasting allow when the prompt offers it, and the one-time
/// allow.
fn choices(why: &PromptWhy, answering: bool, held_back: bool) -> Vec<Choice> {
    let lasting = why.allow_for_task.is_some().then(|| Choice {
        id: ALLOW_FOR_TASK.into(),
        label: why.allow_for_task_label().into(),
        tooltip: why.allow_for_task_note().map(Into::into),
        style: ChoiceStyle::Outline,
        disabled: answering || held_back,
        loading: false,
    });
    [
        Some(Choice {
            id: DENY.into(),
            label: tr("timeline-permission-deny").into(),
            tooltip: None,
            style: ChoiceStyle::Outline,
            disabled: answering || held_back,
            loading: false,
        }),
        lasting,
        Some(Choice {
            id: ALLOW.into(),
            // Beside a lasting permission, this one is for this call.
            label: if why.allow_for_task.is_some() {
                tr("timeline-permission-allow-once")
            } else {
                tr("timeline-permission-allow")
            }
            .into(),
            tooltip: None,
            style: ChoiceStyle::Primary,
            disabled: held_back,
            loading: answering,
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}
