//! The declaration of one `[automations.<name>]` block (ADR 0250, 0275).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::interval::Span;
use super::pickup::PickupLimit;
use super::state::Fingerprint;
use crate::diagnostics::DiagnosticCode;
use crate::integrations::{LinkKind, PickedLinks};

/// What the bytes hashed for a pickup start with, hashed on their own, so no
/// `command` string can produce them but by a hash collision.
const PICKUP_DOMAIN: &[u8] = b"ensemblr pickup";

/// One `[automations.<name>]` block: something the daemon does every `every`,
/// once the user has turned it on for an Environment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Automation {
    /// How often it runs; at least a minute.
    pub every: Span,
    /// What it does when it runs.
    pub action: Action,
}

/// What an automation does when it falls due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Run a shell command.
    Command {
        /// The shell command it runs.
        command: String,
        /// How long a run may last before it is stopped.
        timeout: Span,
    },
    /// Issue pickup: start a Session for each ready issue.
    Pickup {
        /// The ready marker: a status on Linear and Kaneo, a label on a
        /// forge.
        issues: String,
        /// What the Session is told, before the issue's page.
        prompt: String,
        /// The most Sessions of the Project at work at once.
        max_active: PickupLimit,
    },
}

/// What the user is shown of an automation, and approves by turning it on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Shown {
    /// A command automation's command.
    Command {
        /// The shell command.
        command: String,
    },
    /// A pickup's ready marker and prompt, and the Issue links it goes by.
    Pickup {
        /// The ready marker.
        issues: String,
        /// The prompt.
        prompt: String,
        /// The links picked in the app, a tracker without a pick left out: the
        /// settings file's, which a merge reviewed, count for that one.
        picked: Vec<PickedLinks>,
    },
}

impl Action {
    /// What the user is shown of this action in a repository whose picked Issue
    /// links are `picked`, which only a pickup goes by.
    #[must_use]
    pub fn shown(&self, picked: &[PickedLinks]) -> Shown {
        match self {
            Self::Command { command, .. } => Shown::Command {
                command: command.clone(),
            },
            Self::Pickup { issues, prompt, .. } => Shown::Pickup {
                issues: issues.clone(),
                prompt: prompt.clone(),
                picked: picked.to_vec(),
            },
        }
    }
}

impl Shown {
    /// The fingerprint an approval records: the plain SHA-256 of a command,
    /// as it always was, or a hash of a pickup's marker and prompt, each
    /// hashed apart so text can't move between them unseen, beside one of its
    /// picked links.
    #[must_use]
    pub fn fingerprint(&self) -> Fingerprint {
        match self {
            Self::Command { command } => command_fingerprint(command),
            Self::Pickup {
                issues,
                prompt,
                picked,
            } => Fingerprint {
                action: Sha256::new()
                    .chain_update(Sha256::digest(PICKUP_DOMAIN))
                    .chain_update(Sha256::digest(issues.as_bytes()))
                    .chain_update(Sha256::digest(prompt.as_bytes()))
                    .finalize()
                    .into(),
                links: Some(links_fingerprint(picked)),
            },
        }
    }
}

/// The SHA-256 of `picked`, field by field. Each text and each list has its
/// length before it, so two picks that differ in anything never share one but
/// by a hash collision.
#[must_use]
pub fn links_fingerprint(picked: &[PickedLinks]) -> [u8; 32] {
    let count = |hash: &mut Sha256, count: usize| hash.update(count.to_be_bytes());
    let text = |hash: &mut Sha256, text: &str| {
        count(hash, text.len());
        hash.update(text);
    };
    let mut hash = Sha256::new();
    for PickedLinks { tracker, links } in picked {
        text(&mut hash, tracker.as_str());
        hash.update([u8::from(links.is_some())]);
        let links = links.as_deref().unwrap_or_default();
        count(&mut hash, links.len());
        for link in links {
            hash.update([u8::from(link.kind == LinkKind::Project)]);
            text(&mut hash, &link.id);
            text(&mut hash, &link.name);
            count(&mut hash, link.teams.len());
            link.teams.iter().for_each(|team| text(&mut hash, team));
        }
    }
    hash.finalize().into()
}

/// The fingerprint of a command automation, the SHA-256 of `command`'s bytes. A
/// turned-on automation whose command changes no longer matches the one the user
/// approved, so it is turned off.
#[must_use]
pub fn command_fingerprint(command: &str) -> Fingerprint {
    Fingerprint {
        action: Sha256::digest(command.as_bytes()).into(),
        links: None,
    }
}

/// The ready marker `text` spells, trimmed. The parser and the form that
/// writes the file both call it.
///
/// # Errors
///
/// [`DiagnosticCode::EmptyValue`] when nothing is left of `text`.
pub fn ready_marker(text: &str) -> Result<String, DiagnosticCode> {
    filled(text)
}

/// The prompt `text` spells, trimmed. The parser and the form that writes the
/// file both call it.
///
/// # Errors
///
/// [`DiagnosticCode::EmptyValue`] when nothing is left of `text`, and
/// [`DiagnosticCode::InvalidValue`] for a goal command, which only the user
/// may send.
pub fn prompt(text: &str) -> Result<String, DiagnosticCode> {
    let prompt = filled(text)?;
    if goal_args(&prompt).is_some() {
        return Err(DiagnosticCode::InvalidValue);
    }
    Ok(prompt)
}

/// What follows `/goal` when `text` is a goal command: the exact slash word,
/// alone or before white space.
#[must_use]
pub fn goal_args(text: &str) -> Option<&str> {
    let args = text.strip_prefix("/goal")?;
    (args.is_empty() || args.starts_with(char::is_whitespace)).then(|| args.trim())
}

/// `text` trimmed, or [`DiagnosticCode::EmptyValue`] when that leaves nothing.
fn filled(text: &str) -> Result<String, DiagnosticCode> {
    Some(text.trim())
        .filter(|trimmed| !trimmed.is_empty())
        .map(str::to_owned)
        .ok_or(DiagnosticCode::EmptyValue)
}

#[cfg(test)]
mod tests {
    use crate::integrations::{IssueLink, LinkTracker};

    use super::*;

    const ECHO_HI: [u8; 32] = [
        0x56, 0xa7, 0x9f, 0x3b, 0x11, 0x54, 0x48, 0x07, 0x23, 0x87, 0xc2, 0x48, 0x00, 0x44, 0xbf,
        0xa2, 0xcf, 0x8f, 0x90, 0xe4, 0xf5, 0xfd, 0xdd, 0x8c, 0x94, 0x3b, 0x4e, 0x05, 0x1b, 0x81,
        0xf8, 0x0b,
    ];

    /// A command [`Automation`] from `every`, `command` and `timeout` as text;
    /// panics on a span that does not parse.
    fn automation(every: &str, command: &str, timeout: &str) -> Automation {
        Automation {
            every: Span::parse(every).unwrap(),
            action: Action::Command {
                command: command.to_owned(),
                timeout: Span::parse(timeout).unwrap(),
            },
        }
    }

    /// A pickup's [`Shown`] of `issues` and `prompt`, with no links picked.
    fn pickup(issues: &str, prompt: &str) -> Shown {
        Shown::Pickup {
            issues: issues.to_owned(),
            prompt: prompt.to_owned(),
            picked: Vec::new(),
        }
    }

    /// The fingerprint of what `automation` shows, with no links picked.
    fn print_of(automation: &Automation) -> Fingerprint {
        automation.action.shown(&[]).fingerprint()
    }

    #[test]
    fn the_fingerprint_is_the_plain_sha256_of_the_command() {
        assert_eq!(command_fingerprint("echo hi").action, ECHO_HI);
    }

    #[test]
    fn every_and_timeout_do_not_change_the_fingerprint() {
        let one = automation("15m", "echo hi", "10m");
        let other = automation("2h", "echo hi", "30s");
        assert_eq!(print_of(&one), print_of(&other));
        assert_eq!(print_of(&one), command_fingerprint("echo hi"));
    }

    #[test]
    fn a_pickups_fingerprint_follows_its_marker_and_prompt_only() {
        let action = |issues: &str, prompt: &str, limit| Action::Pickup {
            issues: issues.to_owned(),
            prompt: prompt.to_owned(),
            max_active: PickupLimit::new(limit).unwrap(),
        };
        let print = |action: Action| action.shown(&[]).fingerprint();

        assert_eq!(
            print(action("Ready", "go", 1)),
            print(action("Ready", "go", 9))
        );
        assert_ne!(
            print(action("Ready", "go", 1)),
            print(action("Ready2", "go", 1))
        );
        assert_ne!(
            print(action("Ready", "go", 1)),
            print(action("Ready", "stop", 1))
        );
    }

    #[test]
    fn text_cannot_move_between_the_marker_and_the_prompt() {
        assert_ne!(
            pickup("ab", "c").fingerprint(),
            pickup("a", "bc").fingerprint()
        );
        assert_ne!(
            pickup("a", "").fingerprint(),
            Shown::Command {
                command: "a".to_owned()
            }
            .fingerprint()
        );
    }

    #[test]
    fn a_pick_that_differs_in_anything_has_a_links_fingerprint_of_its_own() {
        let link = |kind, id: &str, name: &str, teams: &[&str]| IssueLink {
            kind,
            id: id.to_owned(),
            name: name.to_owned(),
            teams: teams.iter().map(|team| (*team).to_owned()).collect(),
        };
        let one = |link: IssueLink| Some(vec![link]);
        let (team, project) = (LinkKind::Container, LinkKind::Project);
        let picks = [
            None,
            Some(Vec::new()),
            one(link(team, "ab", "", &[])),
            one(link(project, "ab", "", &[])),
            one(link(team, "a", "b", &[])),
            one(link(project, "ab", "", &["c", "d"])),
            one(link(project, "ab", "", &["cd"])),
            Some(vec![link(team, "a", "", &[]), link(team, "b", "", &[])]),
        ];
        let print = |picked: &[PickedLinks]| {
            let action = Action::Pickup {
                issues: "Ready".to_owned(),
                prompt: "go".to_owned(),
                max_active: PickupLimit::DEFAULT,
            };
            action.shown(picked).fingerprint()
        };
        let mut seen = vec![print(&[])];
        for tracker in LinkTracker::ALL {
            for links in &picks {
                let links = links.clone();
                let next = print(&[PickedLinks { tracker, links }]);
                assert_eq!(next.action, seen[0].action);
                assert!(!seen.contains(&next));
                seen.push(next);
            }
        }
    }

    #[test]
    fn a_marker_and_a_prompt_are_trimmed_and_never_blank() {
        assert_eq!(ready_marker("  Ready \n").unwrap(), "Ready");
        assert_eq!(prompt("/go\n").unwrap(), "/go");
        assert_eq!(ready_marker(" "), Err(DiagnosticCode::EmptyValue));
        assert_eq!(prompt(""), Err(DiagnosticCode::EmptyValue));
    }
}
