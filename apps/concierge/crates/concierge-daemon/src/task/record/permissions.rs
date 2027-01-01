//! Permission prompts between the actor, the store and clients: what
//! history keeps of each prompt that ended (ADR 0084).

use concierge_core::AskReason;
use concierge_event::PermissionOutcome;
use concierge_protocol::{EntryKind, PermissionPrompt, Resolution};
use ensemblr_harness::{PermissionRequest, plain_text};

use super::{capped, prompt_input};

/// A permission request as clients see it, asked for `why`, quoting
/// `trigger`, and offering "Allow for the rest of this Task" for
/// `allow_for_task` when that is `Some` (ADR 0084).
pub(crate) fn prompt(
    request: &PermissionRequest,
    why: AskReason,
    trigger: Option<&str>,
    allow_for_task: Option<String>,
) -> PermissionPrompt {
    let prompt = PermissionPrompt {
        request: request.id.as_str().to_owned(),
        tool: request.tool_name.clone(),
        display_name: request.display_name.clone(),
        description: request.description.as_deref().map(plain_text),
        input: prompt_input(&request.input),
        reason: request.decision_reason.as_deref().map(plain_text),
        blocked_path: request.blocked_path.clone(),
        why,
        trigger: None,
        allow_for_task: None,
        agent: None,
    };
    ruled(prompt, why, trigger, allow_for_task)
}

/// `prompt` saying what approval rules about its call: `why` it asks, the
/// `trigger` to quote under that, and `allow_for_task` when it offers to
/// allow that for the rest of the Task.
pub(crate) fn ruled(
    prompt: PermissionPrompt,
    why: AskReason,
    trigger: Option<&str>,
    allow_for_task: Option<String>,
) -> PermissionPrompt {
    PermissionPrompt {
        why,
        trigger: trigger.map(|trigger| capped(&plain_text(trigger))),
        allow_for_task,
        ..prompt
    }
}

/// The history entry for a permission prompt that ended.
pub(crate) fn entry_kind(
    call: Option<&String>,
    tool: &str,
    why: AskReason,
    trigger: Option<&String>,
    deleter: Option<&String>,
    outcome: PermissionOutcome,
) -> EntryKind {
    EntryKind::PermissionAsked {
        call: call.cloned(),
        tool: tool.to_owned(),
        why,
        trigger: trigger.map(|trigger| capped(trigger)),
        deleter: deleter.cloned(),
        resolution: resolution(outcome),
    }
}

/// How a prompt ended, as clients hear it.
pub(crate) const fn resolution(outcome: PermissionOutcome) -> Resolution {
    match outcome {
        PermissionOutcome::Allowed => Resolution::Allowed,
        PermissionOutcome::AllowedForTask => Resolution::AllowedForTask,
        PermissionOutcome::Denied => Resolution::Denied,
        PermissionOutcome::Withdrawn => Resolution::Withdrawn,
    }
}

/// How a prompt ended, as history keeps it.
pub(crate) const fn outcome(resolution: Resolution) -> PermissionOutcome {
    match resolution {
        Resolution::Allowed => PermissionOutcome::Allowed,
        Resolution::AllowedForTask => PermissionOutcome::AllowedForTask,
        Resolution::Denied => PermissionOutcome::Denied,
        Resolution::Withdrawn => PermissionOutcome::Withdrawn,
    }
}
