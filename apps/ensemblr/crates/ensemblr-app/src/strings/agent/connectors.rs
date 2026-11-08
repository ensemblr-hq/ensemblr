//! The Connectors panel's words (ADR 0145): the trigger's tooltip, the
//! panel's heading and note, each group's name, each status, and why a
//! setting can't change.

use ensemblr_core::HarnessId;
use ensemblr_core::connector::{ConnectorKind, ConnectorLock, ConnectorSource, ConnectorStatus};

use crate::strings::sidebar::harness;

/// The panel's heading.
pub(crate) const HEADING: &str = "Connectors for this Session";

/// What the settings do, under the heading.
pub(crate) const ABOUT: &str = "Off: the agent can't use it. Ask first: you approve each call. \
     A change applies to this Session from its next tool call.";

/// The list when the Harness loads none.
pub(crate) fn none(agent: HarnessId) -> String {
    format!("{} loads no Connectors in this Session.", harness(agent))
}

/// The list before the daemon said which Connectors the Session gets.
pub(crate) const LISTING: &str = "This Session's Connectors show once it starts.";

/// Under a list read from the repository, before the Harness reported.
pub(crate) const REST_LATER: &str =
    "Connectors from your own settings show once the Session starts.";

/// The trigger's tooltip: how many the Session gets, once listed.
pub(crate) fn count_tip(count: Option<usize>) -> String {
    match count {
        None => "Connectors for this Session".to_owned(),
        Some(1) => "1 Connector in this Session".to_owned(),
        Some(count) => format!("{count} Connectors in this Session"),
    }
}

/// A group's name, by where its Connectors come from.
pub(crate) const fn source(source: ConnectorSource) -> &'static str {
    match source {
        ConnectorSource::Project => "This repository's .mcp.json",
        ConnectorSource::Local => "Your settings for this repository",
        ConnectorSource::User => "Your Claude Code settings",
        ConnectorSource::Plugin => "Plugins",
        ConnectorSource::ClaudeAi => "claude.ai",
        ConnectorSource::Managed => "Your organization",
        ConnectorSource::Codex => "Your Codex settings",
        ConnectorSource::Other => "Other",
    }
}

/// A kind, in the icon's tooltip.
pub(crate) const fn kind(kind: ConnectorKind) -> &'static str {
    match kind {
        ConnectorKind::ProgramOnThisComputer => "Program on this computer",
        ConnectorKind::AppOnThisComputer => "App on this computer",
        ConnectorKind::OnlineService => "Online service",
    }
}

/// A status, under the title, for one that isn't connected.
pub(crate) fn status(status: ConnectorStatus, error: Option<&str>) -> Option<String> {
    let word = match status {
        ConnectorStatus::Connected => return None,
        ConnectorStatus::Failed => {
            return Some(error.map_or_else(
                || "Didn't start".to_owned(),
                |error| format!("Didn't start: {error}"),
            ));
        }
        ConnectorStatus::NeedsAuth => "Needs sign-in",
        ConnectorStatus::Pending => "Starting",
        ConnectorStatus::Disabled => "Turned off in the Harness's settings",
        ConnectorStatus::Unknown => "Status shows once the Session starts",
    };
    Some(word.to_owned())
}

/// How many tools, after the title.
pub(crate) fn tools(count: u32) -> String {
    match count {
        1 => "1 tool".to_owned(),
        _ => format!("{count} tools"),
    }
}

/// Why a setting can't change, for `agent`'s Connectors.
pub(crate) fn locked(lock: ConnectorLock, agent: HarnessId) -> String {
    match lock {
        ConnectorLock::HarnessSkipsGate => format!(
            "{} runs some tools without asking Ensemblr, so this can't be set here.",
            harness(agent)
        ),
    }
}

/// What each setting does, in its picker.
pub(crate) const ALLOWED_DOES: &str = "Its tools run as the Workspace's Permission mode allows";
/// Ask first.
pub(crate) const ASK_FIRST_DOES: &str = "You approve each call, in every Permission mode";
/// Off.
pub(crate) const OFF_DOES: &str = "Its tools are refused; it still starts";
