//! Connectors as plain data (ADR 0056): what a row says about a Connector
//! in Settings, in the Automation editor, in a Project's list and in a
//! Task's header, what "Default" comes to in a scope, and a report with the
//! changes the daemon hasn't confirmed yet folded in.

use concierge_client::{
    ClientError, ConnectorChangeSpec, ConnectorInfo, ConnectorStatus, ConnectorTool,
    ConnectorsReport, FailureKind, NamedConnectorSetting,
};
use concierge_core::{ConnectorKind, ConnectorName, ConnectorOrigin, ConnectorSetting, Harness};

use crate::model::diagnostics::status::{Status, Tone};
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

pub(crate) mod ensemblr;

/// Every setting, in the order the switches show them.
pub(crate) const SETTINGS: [ConnectorSetting; 3] = [
    ConnectorSetting::Allowed,
    ConnectorSetting::AskFirst,
    ConnectorSetting::Off,
];

/// The line at the top of Settings' section.
pub(crate) const INTRO: Msg = msg("connectors-intro");

/// What the three settings do, under the defaults' title.
pub(crate) const DEFAULTS_LINE: Msg = msg("connectors-defaults-line");

/// What shows before any `claude` has reported its servers.
pub(crate) const EMPTY: Msg = msg("connectors-empty");

/// What shows on a Machine without Claude Code: its own MCP servers and its
/// claude.ai connectors come with it (ADR 0200).
pub(crate) const NO_CLAUDE_CODE: Msg = msg("connectors-no-claude-code");

/// What a Program on this computer that isn't Off says.
pub(crate) const PROGRAM_WARNING: Msg = msg("connectors-program-warning");

/// What a Connector that needs signing in says.
pub(crate) const SIGN_IN: Msg = msg("connectors-sign-in");

/// What a Codex app that needs signing in says: Codex reaches every app
/// through the account it is signed in to.
pub(crate) const CODEX_SIGN_IN: Msg = msg("connectors-codex-sign-in");

/// What a daemon that doesn't know Connectors yet comes to.
pub(crate) const UNSUPPORTED: Msg = msg("connectors-unsupported");

/// The row for every Connector a scope doesn't name.
pub(crate) const OTHERS: Msg = msg("connectors-others");

/// What the Task's popover says about a change.
pub(crate) fn task_note(harness: Harness) -> String {
    tr_with("connectors-task-note", &[("agent", harness.agent().into())])
}

/// What the Automation editor's section says.
pub(crate) const AUTOMATION_LINE: Msg = msg("connectors-automation-line");

/// What a Project's list says.
pub(crate) const PROJECT_LINE: Msg = msg("connectors-project-line");

/// What each setting does, for its button's tooltip.
pub(crate) fn setting_hint(setting: ConnectorSetting) -> &'static str {
    match setting {
        ConnectorSetting::Allowed => tr("connectors-hint-allowed"),
        ConnectorSetting::AskFirst => tr("connectors-hint-ask-first"),
        ConnectorSetting::Off => tr("connectors-hint-off"),
    }
}

/// The Other Connectors switch for `others`: which choice is checked (0
/// follows the default, 1 is Off) and the third choice it offers while
/// Allowed or Ask first holds, which only the CLI sets, checked at 2.
pub(crate) fn others_choice(others: Option<ConnectorSetting>) -> (usize, Option<ConnectorSetting>) {
    match others {
        None => (0, None),
        Some(ConnectorSetting::Off) => (1, None),
        Some(setting) => (2, Some(setting)),
    }
}

/// What a row says about one Connector, whatever its setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConnectorRow {
    /// Its name, as Claude Code has it, which keys the row.
    pub(crate) name: String,
    /// Its name without where it comes from.
    pub(crate) title: String,
    /// Where it comes from, quieter, when the title leaves that out:
    /// "hm plugin", "claude.ai".
    pub(crate) origin: Option<String>,
    pub(crate) kind: ConnectorKind,
    pub(crate) status: Status,
    /// "12 tools", unless it never connected.
    pub(crate) tools: Option<String>,
    /// Where it is: "At `https://…`", "Runs `npx …`".
    pub(crate) location: Option<String>,
}

impl ConnectorRow {
    pub(crate) fn of(info: &ConnectorInfo) -> Self {
        Self {
            name: info.name.clone(),
            title: title(&info.name).to_owned(),
            origin: origin(&info.name),
            kind: info.kind,
            status: status(info),
            tools: tools_label(info),
            location: location(info),
        }
    }
}

/// `name` without where it comes from: `mailspring` for
/// `plugin:hm:mailspring`.
pub(crate) fn title(name: &str) -> &str {
    if ensemblr::is_ensemblr(name) {
        return ensemblr::TITLE;
    }
    ConnectorName::title_of(name)
}

/// Where the Connector called `name` comes from, when its title leaves it
/// out.
pub(crate) fn origin(name: &str) -> Option<String> {
    let parsed = ConnectorName::new(name).ok()?;
    match parsed.origin() {
        ConnectorOrigin::Plugin(plugin) => Some(tr_with(
            "connectors-origin-plugin",
            &[("plugin", plugin.into())],
        )),
        ConnectorOrigin::ClaudeAi => Some("claude.ai".to_owned()),
        ConnectorOrigin::Codex => Some("Codex".to_owned()),
        ConnectorOrigin::Configured => None,
    }
}

/// What a Connector that didn't start says under its name. What it
/// answered, raw, is the line's tooltip.
pub(crate) const COULDNT_CONNECT: Msg = msg("connectors-couldnt-connect");

/// Whether it worked the last time a `claude` loaded it, as a dot's tone,
/// a word and the reason.
pub(crate) fn status(info: &ConnectorInfo) -> Status {
    if ensemblr::is_ensemblr(&info.name) {
        return ensemblr::info_status(info);
    }
    let codex = ConnectorName::new(info.name.as_str())
        .is_ok_and(|name| name.origin() == ConnectorOrigin::Codex);
    let (tone, word, reason) = match info.status {
        ConnectorStatus::Connected => (Tone::Good, tr("connectors-status-connected"), None),
        ConnectorStatus::NeedsSignIn => {
            let how = if codex { CODEX_SIGN_IN } else { SIGN_IN };
            (
                Tone::Warning,
                tr("connectors-status-needs-sign-in"),
                Some(how.get().to_owned()),
            )
        }
        ConnectorStatus::Failed => (
            Tone::Warning,
            tr("connectors-status-didnt-start"),
            info.error
                .as_deref()
                .filter(|error| !error.trim().is_empty())
                .map(|_| COULDNT_CONNECT.get().to_owned()),
        ),
        ConnectorStatus::Starting => (Tone::Muted, tr("connectors-status-starting"), None),
        ConnectorStatus::Disabled => (
            Tone::Muted,
            if codex {
                tr("connectors-status-off-in-codex")
            } else {
                tr("connectors-status-off-in-claude-code")
            },
            None,
        ),
    };
    Status {
        tone,
        word: word.to_owned(),
        reason,
        command: None,
    }
}

/// How many tools it offered, unless it never connected and so offered
/// none.
pub(crate) fn tools_label(info: &ConnectorInfo) -> Option<String> {
    if info.tools.is_empty() && info.status != ConnectorStatus::Connected {
        return None;
    }
    Some(tr_with(
        "connectors-tools",
        &[("count", info.tools.len().into())],
    ))
}

/// What the list of tools says of a connected Connector that offered none.
pub(crate) const OFFERED_NONE: Msg = msg("settings-connectors-no-tools");

/// What the list says of a Connector with no known tools that isn't connected.
pub(crate) const TOOLS_ONCE_CONNECTED: Msg = msg("settings-connectors-tools-once-connected");

/// The line the opened row of `info` shows in place of its tools, if it knows
/// none.
pub(crate) fn empty_tools_note(info: &ConnectorInfo) -> Option<Msg> {
    info.tools.is_empty().then(|| {
        if info.status == ConnectorStatus::Connected {
            OFFERED_NONE
        } else {
            TOOLS_ONCE_CONNECTED
        }
    })
}

/// Where it is, with the URL or the command in backticks.
fn location(info: &ConnectorInfo) -> Option<String> {
    let location = info.location.as_deref()?.trim();
    if location.is_empty() {
        return None;
    }
    Some(match info.kind {
        ConnectorKind::ProgramOnThisComputer => {
            tr_with("connectors-location-runs", &[("location", location.into())])
        }
        ConnectorKind::OnlineService | ConnectorKind::AppOnThisComputer => {
            tr_with("connectors-location-at", &[("location", location.into())])
        }
    })
}

/// What a tool says it does to what it touches.
pub(crate) fn tool_hints(tool: &ConnectorTool) -> Vec<&'static str> {
    let mut hints = Vec::new();
    if tool.read_only {
        hints.push(tr("connectors-hint-read-only"));
    }
    if tool.destructive {
        hints.push(tr("connectors-hint-can-delete"));
    }
    hints
}

/// Whether a Connector of `kind` set to `setting` carries
/// [`PROGRAM_WARNING`].
pub(crate) fn warns(kind: ConnectorKind, setting: ConnectorSetting) -> bool {
    kind.runs_here() && setting != ConnectorSetting::Off
}

/// The warning `info` carries while set to `setting`: a Program on this
/// computer's, or the Ensemblr Connector's, unless it is Off.
pub(crate) fn warning(info: &ConnectorInfo, setting: ConnectorSetting) -> Option<&'static str> {
    if ensemblr::is_ensemblr(&info.name) {
        return (setting != ConnectorSetting::Off).then_some(ensemblr::WARNING.get());
    }
    warns(info.kind, setting).then_some(PROGRAM_WARNING.get())
}

/// What the scope `report` came from says about the Connector called
/// `name` itself, or `None` when it follows the default.
pub(crate) fn own(report: &ConnectorsReport, name: &str) -> Option<ConnectorSetting> {
    report
        .named
        .iter()
        .find(|named| named.name == name)
        .map(|named| named.setting)
}

/// The Connectors a list of them shows and counts: every one but the
/// Ensemblr Connector, which the Ensemblr Bridge's own controls set
/// (ADR 0186).
pub(crate) fn listed(report: &ConnectorsReport) -> impl Iterator<Item = &ConnectorInfo> {
    report
        .connectors
        .iter()
        .filter(|info| !ensemblr::is_ensemblr(&info.name))
}

/// What "Default" comes to for `info` in the scope `report` came from: the
/// scope's setting for Other Connectors, else what the layers below it
/// give. Other Connectors never reaches the Ensemblr Connector, which only
/// a layer that names it decides (ADR 0124).
pub(crate) fn followed(report: &ConnectorsReport, info: &ConnectorInfo) -> ConnectorSetting {
    if ensemblr::is_ensemblr(&info.name) {
        return info.inherited;
    }
    report.others.unwrap_or(info.inherited)
}

/// How many Connectors a Task in the scope `report` came from gets: not
/// the ones Off, nor the ones Claude Code itself turned off.
pub(crate) fn allowed_count(report: &ConnectorsReport) -> usize {
    listed(report)
        .filter(|info| {
            info.effective != ConnectorSetting::Off && info.status != ConnectorStatus::Disabled
        })
        .count()
}

/// "3 Connectors".
pub(crate) fn count_label(count: usize) -> String {
    tr_with("connectors-count", &[("count", count.into())])
}

/// What a change is about, for a refusal: the Connector's title, or Other
/// Connectors.
pub(crate) fn change_subject(change: &ConnectorChangeSpec) -> String {
    change
        .connector
        .as_deref()
        .map_or_else(|| OTHERS.get().to_owned(), |name| title(name).to_owned())
}

/// Whether the daemon refused because it doesn't know Connectors yet.
pub(crate) fn is_unsupported(error: &ClientError) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == FailureKind::Unsupported)
}

/// `report` as a new Automation starts it: every Connector from the report
/// of its Project, or of the defaults, getting what a Task there gets, and
/// nothing said about any of them yet.
pub(crate) fn unsaid(report: ConnectorsReport) -> ConnectorsReport {
    ConnectorsReport {
        connectors: report
            .connectors
            .into_iter()
            .map(|info| ConnectorInfo {
                inherited: info.effective,
                ..info
            })
            .collect(),
        named: Vec::new(),
        others: None,
        ensemblr: None,
    }
}

/// What a scope that says what `report` says would be sent, all at once.
pub(crate) fn all_said(report: &ConnectorsReport) -> Vec<ConnectorChangeSpec> {
    let named = report.named.iter().map(|named| ConnectorChangeSpec {
        connector: Some(named.name.clone()),
        setting: Some(named.setting),
    });
    let others = report.others.map(|others| ConnectorChangeSpec {
        connector: None,
        setting: Some(others),
    });
    named.chain(others).collect()
}

/// `report` once `change` is made to the scope it came from. `defaults` is
/// whether that scope is the defaults, whose say is every Connector's
/// default. Each Connector's effective setting is worked out again from the
/// scope's say and, under it, what the layers below give.
pub(crate) fn with_change(
    report: &ConnectorsReport,
    change: &ConnectorChangeSpec,
    defaults: bool,
) -> ConnectorsReport {
    let (named, others) = match &change.connector {
        Some(name) => (renamed(&report.named, name, change.setting), report.others),
        None => (report.named.clone(), change.setting),
    };
    let said = ConnectorsReport {
        connectors: Vec::new(),
        named,
        others,
        ensemblr: report.ensemblr.clone(),
    };
    let connectors = report
        .connectors
        .iter()
        .map(|info| {
            let effective = own(&said, &info.name).unwrap_or_else(|| followed(&said, info));
            ConnectorInfo {
                effective,
                default: if defaults { effective } else { info.default },
                ..info.clone()
            }
        })
        .collect();
    ConnectorsReport { connectors, ..said }
}

/// `named` with `name` set to `setting`, or taken out for `None`, in name
/// order.
fn renamed(
    named: &[NamedConnectorSetting],
    name: &str,
    setting: Option<ConnectorSetting>,
) -> Vec<NamedConnectorSetting> {
    let mut named: Vec<NamedConnectorSetting> = named
        .iter()
        .filter(|named| named.name != name)
        .cloned()
        .collect();
    if let Some(setting) = setting {
        named.push(NamedConnectorSetting {
            name: name.to_owned(),
            setting,
        });
        named.sort_by(|a, b| a.name.cmp(&b.name));
    }
    named
}

#[cfg(test)]
mod tests;
