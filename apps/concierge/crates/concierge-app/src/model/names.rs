//! The names of Concierge's domain types in the language on screen. Their
//! `Display` is English, for logs and the wire; every label a view draws for
//! one comes from here (ADR 0212).

use concierge_core::{ApprovalMode, AskReason, ConnectorKind};

use crate::words::tr;

/// An Approval mode's name.
///
/// # Arguments
/// * `mode` - The mode to name.
///
/// # Returns
/// Ask, Auto or Never ask, in the language on screen.
pub(crate) fn approval_mode(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Ask => tr("access-mode-ask"),
        ApprovalMode::Auto => tr("access-mode-auto"),
        ApprovalMode::NeverAsk => tr("access-mode-never-ask"),
    }
}

/// A Connector kind's name.
///
/// # Arguments
/// * `kind` - The kind to name.
///
/// # Returns
/// Its name in the language on screen.
pub(crate) fn connector_kind(kind: ConnectorKind) -> &'static str {
    match kind {
        ConnectorKind::OnlineService => tr("connectors-kind-online-service"),
        ConnectorKind::AppOnThisComputer => tr("connectors-kind-app-on-this-computer"),
        ConnectorKind::ProgramOnThisComputer => tr("connectors-kind-program-on-this-computer"),
    }
}

/// The sentence a prompt opens with to say why it asks.
///
/// # Arguments
/// * `why` - The reason to word.
///
/// # Returns
/// The sentence, in the language on screen.
pub(crate) fn ask_reason(why: AskReason) -> &'static str {
    match why {
        AskReason::ApprovalMode => tr("access-ask-reason-approval-mode"),
        AskReason::PermanentDelete => tr("access-ask-reason-permanent-delete"),
        AskReason::OutsideAccessLevel => tr("access-ask-reason-outside-access-level"),
        AskReason::ConnectorAsksFirst => tr("access-ask-reason-connector-asks-first"),
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{ApprovalMode, AskReason, ConnectorKind};

    #[test]
    fn english_names_match_the_display_of_each_type() {
        for mode in [
            ApprovalMode::Ask,
            ApprovalMode::Auto,
            ApprovalMode::NeverAsk,
        ] {
            assert_eq!(super::approval_mode(mode), mode.to_string());
        }
        for kind in [
            ConnectorKind::OnlineService,
            ConnectorKind::AppOnThisComputer,
            ConnectorKind::ProgramOnThisComputer,
        ] {
            assert_eq!(super::connector_kind(kind), kind.to_string());
        }
        for why in [
            AskReason::ApprovalMode,
            AskReason::PermanentDelete,
            AskReason::OutsideAccessLevel,
            AskReason::ConnectorAsksFirst,
        ] {
            assert_eq!(super::ask_reason(why), why.to_string());
        }
    }
}
