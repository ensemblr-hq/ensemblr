//! The Connectors panel's words (ADR 0145): the trigger's tooltip, the
//! panel's heading and note, each group's name, each status, and why a
//! setting can't change.

use ensemblr_core::HarnessId;
use ensemblr_core::connector::{ConnectorKind, ConnectorLock, ConnectorSource, ConnectorStatus};

use crate::strings::sidebar::harness;
use crate::strings::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The panel's heading.
pub(crate) const HEADING: Msg = msg("agent-connectors-heading");

/// What the settings do, under the heading.
pub(crate) const ABOUT: Msg = msg("agent-connectors-about");

/// The list when the Harness loads none.
pub(crate) fn none(agent: HarnessId) -> String {
    tr_with(
        "agent-connectors-none",
        &[("harness", harness(agent).into())],
    )
}

/// The list before the daemon said which Connectors the Session gets.
pub(crate) const LISTING: Msg = msg("agent-connectors-listing");

/// Under a list read from the repository, before the Harness reported.
pub(crate) const REST_LATER: Msg = msg("agent-connectors-rest-later");

/// The trigger's tooltip: how many the Session gets, once listed.
pub(crate) fn count_tip(count: Option<usize>) -> String {
    match count {
        None => tr("agent-connectors-count-tip-none").to_owned(),
        Some(count) => tr_with("agent-connectors-count-tip", &[("count", count.into())]),
    }
}

/// A group's name, by where its Connectors come from.
pub(crate) fn source(source: ConnectorSource) -> &'static str {
    match source {
        ConnectorSource::Project => tr("agent-connectors-source-project"),
        ConnectorSource::Local => tr("agent-connectors-source-local"),
        ConnectorSource::User => tr("agent-connectors-source-user"),
        ConnectorSource::Plugin => tr("agent-connectors-source-plugin"),
        ConnectorSource::ClaudeAi => tr("agent-connectors-source-claude-ai"),
        ConnectorSource::Managed => tr("agent-connectors-source-managed"),
        ConnectorSource::Codex => tr("agent-connectors-source-codex"),
        ConnectorSource::Other => tr("agent-connectors-source-other"),
    }
}

/// A kind, in the icon's tooltip.
pub(crate) fn kind(kind: ConnectorKind) -> &'static str {
    match kind {
        ConnectorKind::ProgramOnThisComputer => {
            tr("agent-connectors-kind-program-on-this-computer")
        }
        ConnectorKind::AppOnThisComputer => tr("agent-connectors-kind-app-on-this-computer"),
        ConnectorKind::OnlineService => tr("agent-connectors-kind-online-service"),
    }
}

/// A status, under the title, for one that isn't connected.
pub(crate) fn status(status: ConnectorStatus, error: Option<&str>) -> Option<String> {
    let word = match status {
        ConnectorStatus::Connected => return None,
        ConnectorStatus::Failed => {
            return Some(error.map_or_else(
                || tr("agent-connectors-status-failed").to_owned(),
                |error| {
                    tr_with(
                        "agent-connectors-status-failed-with-error",
                        &[("error", error.into())],
                    )
                },
            ));
        }
        ConnectorStatus::NeedsAuth => tr("agent-connectors-status-needs-auth"),
        ConnectorStatus::Pending => tr("agent-connectors-status-pending"),
        ConnectorStatus::Disabled => tr("agent-connectors-status-disabled"),
        ConnectorStatus::Unknown => tr("agent-connectors-status-unknown"),
    };
    Some(word.to_owned())
}

/// How many tools, after the title.
pub(crate) fn tools(count: u32) -> String {
    tr_with("agent-connectors-tools", &[("count", count.into())])
}

/// Why a setting can't change, for `agent`'s Connectors.
pub(crate) fn locked(lock: ConnectorLock, agent: HarnessId) -> String {
    match lock {
        ConnectorLock::HarnessSkipsGate => tr_with(
            "agent-connectors-locked-harness-skips-gate",
            &[("harness", harness(agent).into())],
        ),
    }
}

/// What each setting does, in its picker.
pub(crate) const ALLOWED_DOES: Msg = msg("agent-connectors-allowed-does");
/// Ask first.
pub(crate) const ASK_FIRST_DOES: Msg = msg("agent-connectors-ask-first-does");
/// Off.
pub(crate) const OFF_DOES: Msg = msg("agent-connectors-off-does");
