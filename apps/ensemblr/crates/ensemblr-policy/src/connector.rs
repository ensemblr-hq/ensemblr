//! The gate's Connector step (ADR 0145): the tool of a Connector the user
//! turned Off for the Session is refused, and one set to Ask first asks
//! the user, or is refused while AFK is on, since nobody would answer.
//! A tool belongs to a Connector by the prefix its name carries
//! (`mcp__github__`); MCP resource reads name their server in `server`,
//! and a listing that names none lists every server's, so the strictest
//! rule holds it back.

use ensemblr_core::connector::{ConnectorRule, ConnectorSetting, rule_for};
use ensemblr_core::permission::RefuseReason;
use serde_json::Value;

use crate::gate::{Call, Gate, Moment, Refusal};
use crate::reason;

/// The tools that read a server's resources, naming it in `server`.
const RESOURCE_TOOLS: [&str; 2] = ["ListMcpResourcesTool", "ReadMcpResourceTool"];

/// The rule for `call`'s Connector, if the Session holds it back.
pub(crate) fn of<'a>(moment: &Moment<'a>, call: &Call<'_>) -> Option<&'a ConnectorRule> {
    if moment.connectors.is_empty() {
        return None;
    }
    if RESOURCE_TOOLS.contains(&call.tool) {
        return match call.input.get("server").and_then(Value::as_str) {
            Some(server) => moment.connectors.iter().find(|rule| rule.server == server),
            None => strictest(moment.connectors),
        };
    }
    rule_for(moment.connectors, call.tool)
}

/// The rule that holds back a call reaching every server: an Off one,
/// else an Ask first one.
fn strictest(rules: &[ConnectorRule]) -> Option<&ConnectorRule> {
    let with = |setting| rules.iter().find(|rule| rule.setting == setting);
    with(ConnectorSetting::Off).or_else(|| with(ConnectorSetting::AskFirst))
}

/// The refusal of a call of the Off Connector `rule`.
pub(crate) fn off(rule: &ConnectorRule) -> Refusal {
    Refusal {
        code: RefuseReason::ConnectorOff,
        message: reason::CONNECTOR_OFF.replace("{server}", &rule.server),
    }
}

/// A call of the Ask first Connector `rule`: asked, or refused while AFK.
pub(crate) fn ask_first(moment: &Moment<'_>, rule: &ConnectorRule) -> Gate {
    if moment.afk {
        return Gate::Refuse(Refusal {
            code: RefuseReason::Afk,
            message: reason::AFK_ASK_FIRST.to_owned(),
        });
    }
    Gate::AskFirst {
        server: rule.server.clone(),
    }
}
