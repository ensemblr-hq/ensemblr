//! What the row of a failed turn, and the one in a failed agent's opened card,
//! say and offer (ADR 0327): the sentences both apps share, and only the ways
//! on that the failure earns and Concierge has. It can't send a message again
//! from the history, so no row offers that.

use concierge_client::EntryCause;
use concierge_core::{Harness, TurnFailure};
use ensemblr_ui::failures;
use ensemblr_ui::timeline::{ChoiceStyle, Detail, Failure, Recovery, SLOT_ID};

use crate::model::timeline::{FailedTurn, ToolResult};
use crate::words::{tr, tr_with};

/// The message that Continue sends, a notice's or a failed turn's, which picks
/// the turn up again.
pub(crate) const CONTINUE: &str = "Continue";

/// One thing a failure's row offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// Sends "Continue", so the agent picks up where it stopped.
    Continue,
    /// Starts the Harness's sign-in, as Setup and Diagnostics do.
    SignIn,
    /// Starts a new Chat.
    NewChat,
    /// Opens the composer's model picker.
    SwitchModel,
    /// Opens the provider's status page.
    StatusPage,
    /// Opens Settings, Diagnostics.
    Diagnostics,
}

impl Way {
    /// Every way on.
    const ALL: [Self; 6] = [
        Self::Continue,
        Self::SignIn,
        Self::NewChat,
        Self::SwitchModel,
        Self::StatusPage,
        Self::Diagnostics,
    ];

    /// The id its button hands back.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Continue => "continue",
            Self::SignIn => "sign-in",
            Self::NewChat => "new-chat",
            Self::SwitchModel => "switch-model",
            Self::StatusPage => "status-page",
            Self::Diagnostics => "diagnostics",
        }
    }

    /// The way on whose button handed back `id`.
    pub(crate) fn of_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|way| way.id() == id)
    }

    /// What its button says.
    fn label(self) -> &'static str {
        match self {
            Self::Continue => tr("timeline-continue"),
            Self::SignIn => failures::SIGN_IN.get(),
            Self::NewChat => tr("main-window-welcome-new-chat"),
            Self::SwitchModel => failures::SWITCH_MODEL.get(),
            Self::StatusPage => failures::OPEN_STATUS_PAGE.get(),
            Self::Diagnostics => failures::OPEN_DIAGNOSTICS.get(),
        }
    }
}

/// Where the sign-in of the Harness a failure is about stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SignIn {
    /// The user has yet to sign in.
    #[default]
    Needed,
    /// The daemon says more of it than a button does: it waits for the user,
    /// or the last one failed.
    Shown,
    /// The user signed in since.
    Done,
    /// This Machine no longer has the Harness, so there is nothing to sign in
    /// to.
    Unavailable,
}

/// What a failure's row depends on besides the failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Around {
    /// The Harness that failed.
    pub(crate) harness: Harness,
    /// Where its sign-in stands.
    pub(crate) sign_in: SignIn,
    /// Whether the user opened Details.
    pub(crate) details: bool,
    /// Whether the user wrote to the Task after it, so nothing is left to
    /// continue, and a sign-in still missing shows in a newer row.
    pub(crate) picked_up: bool,
    /// Whether the user can write to the Task from here.
    pub(crate) writes: bool,
}

/// The row of the turn `failed`, as `around` has it. The newest failure's first
/// way on is the main one.
pub(crate) fn turn(failed: &FailedTurn, around: Around) -> Failure {
    let cause = &failed.cause;
    let first = if around.picked_up {
        ChoiceStyle::Outline
    } else {
        ChoiceStyle::Primary
    };
    let recoveries = ways(cause, around)
        .into_iter()
        .filter(|way| !(around.picked_up && *way == Way::SignIn))
        .zip(std::iter::once(first).chain(std::iter::repeat(ChoiceStyle::Outline)))
        .map(|(way, style)| button(way, style, around.sign_in))
        .collect();
    Failure {
        title: failures::sentence(cause.cause.failure, &around.harness.to_string()).into(),
        next: elsewhere(cause, around.harness)
            .or_else(|| unsorted(cause, &failed.message))
            .or_else(|| turn_next(cause.cause.failure, around).map(str::to_owned))
            .map(Into::into),
        command: command(cause, around),
        detail: detail(cause, around.details),
        recoveries,
        ..Failure::default()
    }
}

/// The row in the opened card of an agent whose call returned `result`, as
/// `around` has it. An agent its own Harness started says nothing of what kind
/// of failure it was, so what it returned goes under Details.
pub(crate) fn agent(result: &ToolResult, around: Around) -> Failure {
    let name = &around.harness.to_string();
    let Some(cause) = &result.cause else {
        let said = (!result.output.trim().is_empty())
            .then(|| failures::detail(&result.output, None, around.details));
        return failures::of_agent(TurnFailure::Other, name, None, said);
    };
    let failure = cause.cause.failure;
    let row = failures::of_agent(
        failure,
        name,
        Some(around.harness),
        detail(cause, around.details),
    );
    let next = match around.sign_in {
        SignIn::Done if failure == TurnFailure::NotSignedIn => Some(failures::ask_again().into()),
        SignIn::Unavailable if failure == TurnFailure::NotSignedIn => None,
        _ => row.next,
    };
    Failure {
        next: elsewhere(cause, around.harness)
            .or_else(|| unsorted(cause, &result.output))
            .map(Into::into)
            .or(next),
        command: command(cause, around),
        recoveries: ways(cause, around)
            .into_iter()
            .filter(|way| matches!(way, Way::SignIn | Way::StatusPage | Way::Diagnostics))
            .map(|way| button(way, ChoiceStyle::Outline, around.sign_in))
            .collect(),
        ..row
    }
}

/// The ways on from `cause`, as `around` has it, in the order their buttons
/// show. Signing in and Diagnostics help only on the Machine it failed on, and
/// what the composer does only where the user can write.
fn ways(cause: &EntryCause, around: Around) -> Vec<Way> {
    let signs_in =
        around.harness != Harness::Pi && matches!(around.sign_in, SignIn::Needed | SignIn::Shown);
    let way = match cause.cause.failure {
        TurnFailure::NotSignedIn => (cause.here && signs_in).then_some(Way::SignIn),
        TurnFailure::RateLimit { .. }
        | TurnFailure::Billing
        | TurnFailure::LimitReached { .. }
        | TurnFailure::Cancelled { .. } => {
            (around.writes && !around.picked_up).then_some(Way::Continue)
        }
        TurnFailure::ProviderUnavailable => {
            failures::status_page(around.harness).map(|_| Way::StatusPage)
        }
        TurnFailure::ModelUnavailable => around.writes.then_some(Way::SwitchModel),
        TurnFailure::ContextFull => Some(Way::NewChat),
        TurnFailure::Crash { .. } => cause.here.then_some(Way::Diagnostics),
        TurnFailure::Refusal
        | TurnFailure::InvalidRequest
        | TurnFailure::AccountBlocked
        | TurnFailure::Disconnected
        | TurnFailure::Interrupted
        | TurnFailure::Other => None,
    };
    way.into_iter().collect()
}

/// `way`'s button in `style`, or the slot its sign-in shows in once `sign_in`
/// has more to say than a button.
fn button(way: Way, style: ChoiceStyle, sign_in: SignIn) -> Recovery {
    let id = if way == Way::SignIn && sign_in == SignIn::Shown {
        SLOT_ID
    } else {
        way.id()
    };
    Recovery {
        id: id.into(),
        label: way.label().into(),
        tooltip: None,
        style,
        disabled: false,
        menu: Vec::new(),
    }
}

/// Where to sign in to `harness` when `cause` is a missing sign-in on another
/// Machine.
fn elsewhere(cause: &EntryCause, harness: Harness) -> Option<String> {
    (cause.cause.failure == TurnFailure::NotSignedIn && !cause.here).then(|| {
        tr_with(
            "timeline-failure-next-elsewhere",
            &[("agent", harness.to_string().into())],
        )
    })
}

/// `message`, when Concierge worded the failure itself: it says what to do, so
/// it shows as it is. What a Harness said is behind Details instead.
fn unsorted(cause: &EntryCause, message: &str) -> Option<String> {
    (cause.cause.failure == TurnFailure::Other && cause.cause.detail.is_none())
        .then(|| message.trim())
        .filter(|message| !message.is_empty())
        .map(str::to_owned)
}

/// The command that signs in to the Harness of `around`, when `cause` is about
/// that, this Machine has it and no button here can.
fn command(cause: &EntryCause, around: Around) -> Option<gpui::SharedString> {
    failures::sign_in_command(cause.cause.failure, Some(around.harness))
        .filter(|_| cause.here && around.sign_in != SignIn::Unavailable)
}

/// What the Harness said of `cause` and its HTTP status, behind Details, `open`
/// or not. `None` when there is neither.
fn detail(cause: &EntryCause, open: bool) -> Option<Detail> {
    let (said, status) = (cause.cause.detail.as_deref(), cause.cause.http_status);
    (said.is_some() || status.is_some())
        .then(|| failures::detail(said.unwrap_or_default(), status, open))
}

/// What to do about a turn that ended in `failure`, as `around` has it: nothing
/// for who can't write to the Task. The line names no button that is gone.
fn turn_next(failure: TurnFailure, around: Around) -> Option<&'static str> {
    around.writes.then(|| match failure {
        TurnFailure::NotSignedIn if around.sign_in == SignIn::Done => {
            tr("timeline-failure-next-again")
        }
        TurnFailure::NotSignedIn if around.harness == Harness::Pi => tr("timeline-failure-next-pi"),
        TurnFailure::NotSignedIn
        | TurnFailure::LimitReached { .. }
        | TurnFailure::Cancelled { .. }
            if around.picked_up =>
        {
            tr("timeline-failure-next-again")
        }
        TurnFailure::NotSignedIn => tr("timeline-failure-next-sign-in"),
        TurnFailure::RateLimit { .. } | TurnFailure::Billing => tr("timeline-failure-next-plan"),
        TurnFailure::Refusal | TurnFailure::InvalidRequest => tr("timeline-failure-next-change"),
        TurnFailure::AccountBlocked => tr("timeline-failure-next-blocked"),
        TurnFailure::ProviderUnavailable => tr("timeline-failure-next-wait"),
        TurnFailure::ModelUnavailable => tr("timeline-failure-next-model"),
        TurnFailure::ContextFull => tr("timeline-failure-next-context"),
        TurnFailure::LimitReached { .. } | TurnFailure::Cancelled { .. } => {
            tr("timeline-failure-next-continue")
        }
        TurnFailure::Crash { .. }
        | TurnFailure::Disconnected
        | TurnFailure::Interrupted
        | TurnFailure::Other => tr("timeline-failure-next-again"),
    })
}

#[cfg(test)]
mod tests;
