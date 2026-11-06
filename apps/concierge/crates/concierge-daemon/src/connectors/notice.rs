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
    let which = match failed {
        [one] => {
            let reason = reason(one)
                .map(|reason| format!(" ({reason})"))
                .unwrap_or_default();
            format!(
                "\"{}\" isn't available in this Task at {level}. Check it in Settings > \
                 Connectors.{reason}",
                one.name
            )
        }
        many => format!(
            "Some Connectors aren't available in this Task at {level}. Check them in Settings > \
             Connectors. ({})",
            many.iter().map(describe).collect::<Vec<_>>().join("; ")
        ),
    };
    let blocked = match refused {
        [] => String::new(),
        hosts => format!(" Tasks at {level} can't reach {}.", hosts.join(", ")),
    };
    let text = format!(
        "{which}{blocked} For an exception, add it under \"mcpServers\" in {settings_file}."
    );
    let remedy = NoticeRemedy::Connectors {
        connectors: failed.iter().map(|failed| failed.name.clone()).collect(),
    };
    (text, remedy)
}

/// `"name"`, with Claude Code's reason after it when it gave one.
fn describe(failed: &Failed) -> String {
    match reason(failed) {
        Some(reason) => format!("\"{}\": {reason}", failed.name),
        None => format!("\"{}\"", failed.name),
    }
}

/// Claude Code's reason on one line and shortened, when it gave one.
fn reason(failed: &Failed) -> Option<String> {
    let reason = failed
        .reason
        .as_deref()
        .map(|reason| reason.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|reason| !reason.is_empty())?;
    let mut shortened: String = reason.chars().take(REASON).collect();
    if shortened.len() < reason.len() {
        shortened.push('…');
    }
    Some(shortened)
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
                "\"plugin:hm:n8n-mcp\" isn't available in this Task at Folder access. Check it \
                 in Settings > Connectors. (Error POSTing 502)"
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
            text.starts_with(
                "Some Connectors aren't available in this Task at Sandboxed. Check them in \
                 Settings > Connectors. (\"a\"; \"b\": x"
            ),
            "{text}"
        );
        assert!(
            text.contains("…) Tasks at Sandboxed can't reach mcp.linear.app."),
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
