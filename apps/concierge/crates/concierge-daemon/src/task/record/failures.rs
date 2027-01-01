//! Why a turn or an agent failed, between the store and clients (ADR 0328).

use concierge_core::{FailureCause, TurnFailure};
use concierge_event::NoticeRemedy;
use concierge_protocol::{Entry, EntryCause, EntryKind, failed_turn_message};

/// `entry` with whether it failed `here`, on this Machine, when it is a
/// failure that has a cause.
pub(crate) fn failed_here(mut entry: Entry, here: bool) -> Entry {
    if let EntryKind::Notice {
        cause: Some(cause), ..
    }
    | EntryKind::ToolResult {
        cause: Some(cause), ..
    } = &mut entry.kind
    {
        cause.here = here;
    }
    entry
}

/// `cause` as clients see it, on this Machine until [`failed_here`] says
/// otherwise.
pub(super) const fn entry_cause(cause: FailureCause) -> EntryCause {
    EntryCause { cause, here: true }
}

/// The notice `text` as clients see it, with the `remedy` it offers and the
/// `cause` of the failure it states. One written before causes were kept says
/// only by its words that a turn failed: a general failure, the rest of its
/// words what the Harness said.
pub(super) fn notice(
    text: &str,
    remedy: Option<&NoticeRemedy>,
    cause: Option<FailureCause>,
) -> EntryKind {
    let unsorted =
        || failed_turn_message(text).map(|message| FailureCause::said(TurnFailure::Other, message));
    EntryKind::Notice {
        text: text.to_owned(),
        cause: cause.or_else(unsorted).map(entry_cause),
        remedy: remedy.map(|remedy| match remedy {
            NoticeRemedy::NetworkSettings { refused } => {
                concierge_protocol::NoticeRemedy::NetworkSettings {
                    refused: refused.clone(),
                }
            }
            NoticeRemedy::Connectors { connectors } => {
                concierge_protocol::NoticeRemedy::Connectors {
                    connectors: connectors.clone(),
                }
            }
            NoticeRemedy::Continue => concierge_protocol::NoticeRemedy::Continue,
        }),
    }
}
