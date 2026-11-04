//! What a Task is told when Connectors didn't start below Full access.

use concierge_core::AccessLevel;
use concierge_event::NoticeRemedy;

/// The most characters of Claude Code's reason a notice quotes.
const REASON: usize = 200;

/// A Connector that didn't start, and Claude Code's reason when it gave
/// one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failed {
    pub(crate) name: String,
    pub(crate) reason: Option<String>,
}

/// What a Task at `level` is told when the Connectors `failed` didn't
/// start, and where it sends the user: Settings' Connectors, where each is
/// listed with why and can be switched off. `refused` are the hosts the
/// sandbox refused by then, and `settings_file` where an expert gives a
/// server an exception. `failed` isn't empty.
pub(crate) fn servers_failed(
    settings_file: &str,
    failed: &[Failed],
    level: AccessLevel,
    refused: &[String],
) -> (String, NoticeRemedy) {
    let described: Vec<String> = failed.iter().map(describe).collect();
    let which = match described.as_slice() {
        [one] => format!("The Connector {one} didn't start at {level}."),
        many => format!(
            "These Connectors didn't start at {level}: {}.",
            many.join("; ")
        ),
    };
    let blocked = match refused {
        [] => String::new(),
        hosts => format!(" The sandbox refused {}.", hosts.join(", ")),
    };
    let them = if failed.len() == 1 { "it" } else { "each" };
    let text = format!(
        "{which}{blocked} Concierge's Settings list {them} under Connectors, with why {them} \
         didn't start, where you can switch {them} off for this Task or for every Task. An expert \
         can still give a server an exception under \"mcpServers\" in {settings_file}."
    );
    let remedy = NoticeRemedy::Connectors {
        connectors: failed.iter().map(|failed| failed.name.clone()).collect(),
    };
    (text, remedy)
}

/// `"name"`, with Claude Code's reason after it when it gave one.
fn describe(failed: &Failed) -> String {
    let reason = failed
        .reason
        .as_deref()
        .map(|reason| reason.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|reason| !reason.is_empty());
    match reason {
        Some(reason) => {
            let mut shortened: String = reason.chars().take(REASON).collect();
            if shortened.len() < reason.len() {
                shortened.push('…');
            }
            format!("\"{}\" ({shortened})", failed.name)
        }
        None => format!("\"{}\"", failed.name),
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::AccessLevel;
    use concierge_event::NoticeRemedy;

    use super::{Failed, servers_failed};

    fn failed(name: &str, reason: Option<&str>) -> Failed {
        Failed {
            name: name.to_owned(),
            reason: reason.map(str::to_owned),
        }
    }

    #[test]
    fn one_connector_is_named_with_claude_codes_reason_and_sent_to_connectors() {
        let (text, remedy) = servers_failed(
            "/cfg/sandbox.json",
            &[failed("plugin:hm:n8n-mcp", Some("Error POSTing\n  502"))],
            AccessLevel::FolderAccess,
            &[],
        );

        assert!(
            text.starts_with(
                "The Connector \"plugin:hm:n8n-mcp\" (Error POSTing 502) didn't start at Folder \
                 access. Concierge's Settings list it under Connectors"
            ),
            "{text}"
        );
        assert!(
            text.contains("\"mcpServers\" in /cfg/sandbox.json"),
            "{text}"
        );
        assert_eq!(
            remedy,
            NoticeRemedy::Connectors {
                connectors: vec!["plugin:hm:n8n-mcp".to_owned()]
            }
        );
    }

    #[test]
    fn several_connectors_and_the_refused_hosts_are_listed() {
        let long = "x".repeat(500);
        let (text, remedy) = servers_failed(
            "sandbox.json",
            &[failed("a", None), failed("b", Some(&long))],
            AccessLevel::Sandboxed,
            &["mcp.linear.app".to_owned()],
        );

        assert!(
            text.starts_with("These Connectors didn't start at Sandboxed: \"a\"; \"b\" ("),
            "{text}"
        );
        assert!(
            text.contains("…). The sandbox refused mcp.linear.app."),
            "{text}"
        );
        assert!(!text.contains(&long), "{text}");
        assert_eq!(
            remedy,
            NoticeRemedy::Connectors {
                connectors: vec!["a".to_owned(), "b".to_owned()]
            }
        );
    }
}
