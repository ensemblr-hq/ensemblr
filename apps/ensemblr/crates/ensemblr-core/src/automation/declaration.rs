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
    /// Issue pickup: start a Session for each ready issue, or one for all of
    /// them.
    Pickup {
        /// The ready marker: a status on Linear and Kaneo, a label on a
        /// forge.
        issues: String,
        /// What the Session is told, before the issue's page.
        prompt: String,
        /// The most Sessions of the Project at work at once.
        max_active: PickupLimit,
        /// Whether one Session takes every free ready issue of a run
        /// (ADR 0281).
        batch: bool,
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
    /// A pickup's ready marker and prompt, the Issue links in effect and the
    /// repository its forge issues come from.
    Pickup {
        /// The ready marker.
        issues: String,
        /// The prompt.
        prompt: String,
        /// The [`links_fingerprint`] of the links in effect, picked in the app
        /// or the settings file's, as the daemon gave it beside them.
        links: [u8; 32],
        /// `host/owner/name` as the daemon gave it; `None` when no repository
        /// is read.
        repository: Option<String>,
    },
}

impl Action {
    /// What the user is shown of this action beside the Issue links in effect
    /// with the fingerprint `links` and the `repository` its forge issues come
    /// from, both of which only a pickup goes by.
    #[must_use]
    pub fn shown(&self, links: [u8; 32], repository: Option<&str>) -> Shown {
        match self {
            Self::Command { command, .. } => Shown::Command {
                command: command.clone(),
            },
            Self::Pickup { issues, prompt, .. } => Shown::Pickup {
                issues: issues.clone(),
                prompt: prompt.clone(),
                links,
                repository: repository.map(str::to_owned),
            },
        }
    }

    /// The fingerprint an approval records: the plain SHA-256 of a command,
    /// as it always was, or a hash of a pickup's marker and prompt, each
    /// hashed apart so text can't move between them unseen, beside one of the
    /// Issue links the user `picked` in the app. How often it runs, its limit and
    /// `batch` aren't in it: none changes what a Session is told or takes. The settings file's links
    /// aren't in it: a merge reviewed those. Nor is a pickup's repository,
    /// which only git and `gh` can say: it is `None` here, for
    /// [`repository_fingerprint`] to fill in once it has been read.
    #[must_use]
    pub fn fingerprint(&self, picked: &[PickedLinks]) -> Fingerprint {
        match self {
            Self::Command { command, .. } => command_fingerprint(command),
            Self::Pickup { issues, prompt, .. } => Fingerprint {
                action: Sha256::new()
                    .chain_update(Sha256::digest(PICKUP_DOMAIN))
                    .chain_update(Sha256::digest(issues.as_bytes()))
                    .chain_update(Sha256::digest(prompt.as_bytes()))
                    .finalize()
                    .into(),
                links: Some(links_fingerprint(picked)),
                repository: None,
            },
        }
    }
}

/// The SHA-256 of what `links` take issues from. Each text and each list has its
/// length before it, so two that take from anything else never share one but by
/// a hash collision. The order of the links and the names they were last seen
/// under aren't in it: neither changes what is taken.
#[must_use]
pub fn links_fingerprint(links: &[PickedLinks]) -> [u8; 32] {
    let count = |hash: &mut Sha256, count: usize| hash.update(count.to_be_bytes());
    let text = |hash: &mut Sha256, text: &str| {
        count(hash, text.len());
        hash.update(text);
    };
    let mut hash = Sha256::new();
    for PickedLinks { tracker, links } in links {
        text(&mut hash, tracker.as_str());
        hash.update([u8::from(links.is_some())]);
        let mut links: Vec<_> = links
            .iter()
            .flatten()
            .map(|link| {
                let mut teams: Vec<&str> = link.teams.iter().map(String::as_str).collect();
                teams.sort_unstable();
                (link.kind == LinkKind::Project, link.id.as_str(), teams)
            })
            .collect();
        links.sort_unstable();
        count(&mut hash, links.len());
        for (project, id, teams) in links {
            hash.update([u8::from(project)]);
            text(&mut hash, id);
            count(&mut hash, teams.len());
            for team in teams {
                text(&mut hash, team);
            }
        }
    }
    hash.finalize().into()
}

/// The SHA-256 of the repository a pickup reads its forge issues from, `None`
/// for none. That there is none is a value of its own, unlike any name.
#[must_use]
pub fn repository_fingerprint(repository: Option<&str>) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update([u8::from(repository.is_some())]);
    hash.update(repository.unwrap_or_default());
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
        repository: None,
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

    /// The fingerprint of a pickup of `issues` with `prompt`, with no links
    /// picked and at most `limit` at work.
    fn pickup(issues: &str, prompt: &str, limit: u8) -> Fingerprint {
        let action = Action::Pickup {
            issues: issues.to_owned(),
            prompt: prompt.to_owned(),
            max_active: PickupLimit::new(limit).unwrap(),
            batch: false,
        };
        action.fingerprint(&[])
    }

    /// The fingerprint of `automation`, with no links picked.
    fn print_of(automation: &Automation) -> Fingerprint {
        automation.action.fingerprint(&[])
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
        assert_eq!(pickup("Ready", "go", 1), pickup("Ready", "go", 9));
        assert_ne!(pickup("Ready", "go", 1), pickup("Ready2", "go", 1));
        assert_ne!(pickup("Ready", "go", 1), pickup("Ready", "stop", 1));
    }

    #[test]
    fn an_approval_given_before_batches_stays_valid_and_covers_both_values() {
        const BEFORE_BATCHES: [u8; 32] = [
            0xee, 0xe0, 0xcf, 0x59, 0xb9, 0xb2, 0xb6, 0x90, 0x8e, 0x0f, 0x40, 0x25, 0x83, 0xfc,
            0xa6, 0x0b, 0x92, 0xcc, 0x79, 0xa5, 0x2b, 0x91, 0x62, 0xeb, 0x41, 0x69, 0x0c, 0x4e,
            0x85, 0xb3, 0x3e, 0xd0,
        ];
        for batch in [false, true] {
            let action = Action::Pickup {
                issues: "Ready".to_owned(),
                prompt: "go".to_owned(),
                max_active: PickupLimit::DEFAULT,
                batch,
            };
            assert_eq!(action.fingerprint(&[]).action, BEFORE_BATCHES);
        }
    }

    #[test]
    fn text_cannot_move_between_the_marker_and_the_prompt() {
        assert_ne!(pickup("ab", "c", 1), pickup("a", "bc", 1));
        assert_ne!(pickup("a", "", 1), command_fingerprint("a"));
    }

    /// A link to the `kind` with `id`, narrowed to `teams`.
    fn link(kind: LinkKind, id: &str, teams: &[&str]) -> IssueLink {
        IssueLink {
            kind,
            id: id.to_owned(),
            name: String::new(),
            teams: teams.iter().map(|team| (*team).to_owned()).collect(),
        }
    }

    #[test]
    fn links_that_take_from_anything_else_have_a_fingerprint_of_their_own() {
        let (team, project) = (LinkKind::Container, LinkKind::Project);
        let picks = [
            None,
            Some(Vec::new()),
            Some(vec![link(team, "ab", &[])]),
            Some(vec![link(project, "ab", &[])]),
            Some(vec![link(team, "a", &[])]),
            Some(vec![link(project, "ab", &["c", "d"])]),
            Some(vec![link(project, "ab", &["cd"])]),
            Some(vec![link(team, "a", &[]), link(team, "b", &[])]),
        ];
        let mut seen = vec![links_fingerprint(&[])];
        for tracker in LinkTracker::ALL {
            for links in &picks {
                let links = links.clone();
                let next = links_fingerprint(&[PickedLinks { tracker, links }]);
                assert!(!seen.contains(&next));
                seen.push(next);
            }
        }
    }

    #[test]
    fn neither_the_order_of_links_nor_a_name_changes_their_fingerprint() {
        let print = |links| {
            links_fingerprint(&[PickedLinks {
                tracker: LinkTracker::Linear,
                links: Some(links),
            }])
        };
        let team = link(LinkKind::Container, "a", &[]);
        let renamed = IssueLink {
            name: "Website".to_owned(),
            ..team.clone()
        };
        let project = |teams| link(LinkKind::Project, "b", teams);
        assert_eq!(
            print(vec![team, project(&["c", "d"])]),
            print(vec![project(&["d", "c"]), renamed])
        );
    }

    #[test]
    fn a_marker_and_a_prompt_are_trimmed_and_never_blank() {
        assert_eq!(ready_marker("  Ready \n").unwrap(), "Ready");
        assert_eq!(prompt("/go\n").unwrap(), "/go");
        assert_eq!(ready_marker(" "), Err(DiagnosticCode::EmptyValue));
        assert_eq!(prompt(""), Err(DiagnosticCode::EmptyValue));
    }
}
