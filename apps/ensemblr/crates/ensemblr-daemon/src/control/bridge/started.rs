//! Which root Sessions a Concierge Task started or last steered (phase 13's
//! linked Projects; ADR 0253): a root `start_conversation` opened from a
//! Concierge Task token remembers that Task and is told so in its brief, and
//! a `send_follow_up` from a Concierge Task token to a root makes that Task
//! the reply target of the root's tree once the root's Session actor accepts
//! the message, which tells the root so when the Task changes. Every
//! `message_concierge` from the tree names the Task, so Concierge hands the
//! message to it.
//!
//! shortcut: kept in memory for the daemon's run, so after an Ensemblr
//! restart the tree's messages carry no Task until the next follow-up
//! restores it, and Concierge hands them to its Bridge Task meanwhile;
//! persist it with the Session's lineage if that matters.

use std::collections::HashMap;
use std::sync::Mutex;

use ensemblr_control::guardrails::Spend;
use ensemblr_control::{Origin, OriginKind, Tree};
use ensemblr_core::SessionId;
use ensemblr_core::message::Message;
use ensemblr_policy::Spelling;

use crate::control::ledger;
use crate::shared::Shared;
use crate::state::lock;

/// The Concierge Task that started or last steered a root Session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StartedBy {
    /// Concierge's Task id, opaque.
    pub(crate) task: String,
    /// Its title, fitted, as the mint carried it.
    pub(crate) title: String,
}

/// The roots Concierge Tasks started or last steered in this daemon run.
#[derive(Debug, Default)]
pub(crate) struct Started {
    /// The recorded Task of each root.
    roots: Mutex<HashMap<SessionId, StartedBy>>,
}

impl Started {
    /// `by` started or steered `root`; the last Task to do either wins.
    ///
    /// # Returns
    /// The Task recorded for `root` before, if any.
    pub(crate) fn record(&self, root: SessionId, by: StartedBy) -> Option<StartedBy> {
        lock(&self.roots).insert(root, by)
    }

    /// The Task that started or last steered `root`, if one did.
    pub(crate) fn of(&self, root: SessionId) -> Option<StartedBy> {
        lock(&self.roots).get(&root).cloned()
    }

    /// Adopts `root` for `by` in one step: it records `by` when no Task is
    /// recorded, keeps the record when it is `by`'s and refuses another
    /// Task's.
    ///
    /// # Returns
    /// Whether `by` now holds `root`.
    pub(crate) fn adopt(&self, root: SessionId, by: &StartedBy) -> bool {
        let mut roots = lock(&self.roots);
        if let Some(starter) = roots.get(&root) {
            return starter.task == by.task;
        }
        roots.insert(root, by.clone());
        true
    }
}

/// The Concierge Task whose tree `origin` sits in: a Session's, by its
/// tree's root; `None` for any other caller.
pub(crate) fn task_of(shared: &Shared, origin: &Origin) -> Option<StartedBy> {
    origin.session()?;
    match origin.tree() {
        Tree::Session(root) => shared.control.bridge.started.of(root),
        Tree::Workspace(_) | Tree::Concierge(_) | Tree::Bridge | Tree::Automation(_) => None,
    }
}

/// What a root a Concierge Task started reads before its brief, its tools
/// as its Harness holds them.
pub(crate) fn brief(title: &str, spelling: Spelling) -> String {
    format!(
        "The Concierge Task \"{title}\" started you. Report back to it with `{}` when you \
         finish, when you are blocked and when you need a decision; your sub-agents may write to \
         it too.",
        spelling.tool("message_concierge")
    )
}

/// What a root a Concierge Task now steers reads before the follow-up, its
/// tools as its Harness holds them.
///
/// # Arguments
/// `title` is the Task's title; `spelling` is the root's Harness spelling.
///
/// # Returns
/// The steering brief text.
pub(crate) fn steering_brief(title: &str, spelling: Spelling) -> String {
    format!(
        "The Concierge Task \"{title}\" is steering you now. Report back to it with `{}` when \
         you finish, when you are blocked and when you need a decision; sub-agents you start \
         from now on may write to it too.",
        spelling.tool("message_concierge")
    )
}

/// What a follow-up from a Concierge Task to a root it steers asks of the
/// root's Session actor: when the actor accepts the message it records `by`
/// as the root's reply target and starts the root's `message_concierge`
/// budget over, and when `by` differs from the recorded Task it puts `brief`
/// before the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Claim {
    /// The Task to record as the root's reply target.
    pub(crate) by: StartedBy,
    /// The steering brief to prefix, as the root's Harness spells its tools.
    pub(crate) brief: String,
}

/// What `origin`'s follow-up to a root it may steer asks of the root's
/// actor.
///
/// # Arguments
/// `origin` is the caller; `spelling` is the root's Harness spelling.
///
/// # Returns
/// `None` for any caller that is no Concierge Task; else its claim.
pub(crate) fn claim(origin: &Origin, spelling: Spelling) -> Option<Claim> {
    let OriginKind::Concierge { task, title, .. } = &origin.kind else {
        return None;
    };
    Some(Claim {
        by: StartedBy {
            task: task.clone(),
            title: title.clone(),
        },
        brief: steering_brief(title, spelling),
    })
}

impl Claim {
    /// `message` as the root's Session actor sends it for this claim: the
    /// steering brief first when the Task recorded for the root is not the
    /// claim's.
    ///
    /// # Arguments
    /// `recorded` is the Task recorded for the root now; `message` is what
    /// the Task wrote.
    ///
    /// # Returns
    /// `message` as it is, or with the brief and a blank line before its
    /// text, every token's range moved past them.
    pub(crate) fn briefed(&self, recorded: Option<&StartedBy>, message: Message) -> Message {
        if recorded.is_some_and(|known| known.task == self.by.task) {
            return message;
        }
        let prefix = format!("{}\n\n", self.brief);
        let shift = u32::try_from(prefix.len()).unwrap_or(u32::MAX);
        Message {
            text: format!("{prefix}{}", message.text),
            tokens: message
                .tokens
                .into_iter()
                .map(|mut token| {
                    token.range = token.range.start.saturating_add(shift)
                        ..token.range.end.saturating_add(shift);
                    token
                })
                .collect(),
            tray: message.tray,
        }
    }
}

/// Makes the Task of `claim` the reply target of `root`'s tree and starts
/// `root`'s `message_concierge` budget over: its actor accepted the
/// follow-up.
///
/// # Arguments
/// `shared` holds the map and the ledger; `root` is the Session the actor
/// runs; `claim` is the follow-up's claim.
pub(crate) fn commit(shared: &Shared, root: SessionId, claim: Claim) {
    shared.control.bridge.started.record(root, claim.by);
    ledger::reset_lifetime(shared, Spend::ConciergeMessage, &root.to_string());
}

#[cfg(test)]
mod tests {
    use ensemblr_control::{LeaseId, Origin, OriginKind};
    use ensemblr_core::HarnessId;
    use ensemblr_core::attachment::{Attachment, AttachmentKind};
    use ensemblr_core::control::{Lineage, SpawnKind};
    use ensemblr_core::message::{Message, Token};
    use ensemblr_policy::Spelling;

    use super::{Started, StartedBy, brief, claim, steering_brief};

    /// A Session id ending in `n`.
    fn id(n: u8) -> ensemblr_core::SessionId {
        format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
            .parse()
            .unwrap()
    }

    /// A Session's origin.
    fn origin(session: ensemblr_core::SessionId, lineage: Lineage) -> Origin {
        Origin {
            kind: OriginKind::Session {
                session,
                harness: HarnessId::Fake,
            },
            workspace: None,
            lineage,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        }
    }

    /// A Concierge Task token's origin for `task`.
    fn concierge(task: &str) -> Origin {
        Origin {
            kind: OriginKind::Concierge {
                task: task.to_owned(),
                title: format!("Title {task}"),
                lease: LeaseId::from_bytes([1; 16]),
                projects: Vec::new(),
            },
            workspace: None,
            lineage: Lineage::ROOT,
            has_chat_tab: false,
            spelling: Spelling::Mcp,
        }
    }

    /// A `StartedBy` for `task`.
    fn by(task: &str) -> StartedBy {
        StartedBy {
            task: task.to_owned(),
            title: format!("Title {task}"),
        }
    }

    #[test]
    fn a_tree_a_concierge_task_started_names_that_task() {
        let started = Started::default();
        started.record(id(1), by("task-1"));
        let child = Lineage::spawned(id(1), Some(&Lineage::ROOT), true, SpawnKind::Child);
        for member in [origin(id(1), Lineage::ROOT), origin(id(2), child)] {
            let ensemblr_control::Tree::Session(root) = member.tree() else {
                panic!("a Session's tree");
            };
            assert_eq!(started.of(root), Some(by("task-1")));
        }
        assert_eq!(started.of(id(3)), None, "a tree no Task started");
    }

    #[test]
    fn the_brief_names_message_concierge_as_the_harness_holds_it() {
        let mcp = brief("Plan", Spelling::Mcp);
        assert!(mcp.contains("\"Plan\""), "{mcp}");
        assert!(
            mcp.contains("`mcp__ensemblr__ensemblr_message_concierge`"),
            "{mcp}"
        );
        assert!(brief("Plan", Spelling::Bare).contains("`ensemblr_message_concierge`"));
    }

    #[test]
    fn the_steering_brief_names_the_task_and_the_tool() {
        let text = steering_brief("Plan", Spelling::Bare);
        assert!(text.contains("\"Plan\" is steering you now"), "{text}");
        assert!(text.contains("`ensemblr_message_concierge`"), "{text}");
    }

    #[test]
    fn only_a_concierge_task_claims() {
        assert_eq!(claim(&origin(id(2), Lineage::ROOT), Spelling::Mcp), None);
        let claimed = claim(&concierge("task-1"), Spelling::Mcp).unwrap();
        assert_eq!(claimed.by, by("task-1"));
        assert!(claimed.brief.contains("\"Title task-1\""));
    }

    #[test]
    fn a_claim_briefs_the_message_unless_its_task_is_the_recorded_one() {
        let claimed = claim(&concierge("task-1"), Spelling::Mcp).unwrap();
        let message = Message::text("Go on.");

        let none = claimed.briefed(None, message.clone());
        assert_eq!(none.text, format!("{}\n\nGo on.", claimed.brief));
        let other = claimed.briefed(Some(&by("task-2")), message.clone());
        assert_eq!(other.text, none.text);
        assert_eq!(
            claimed.briefed(Some(&by("task-1")), message.clone()),
            message
        );
    }

    #[test]
    fn a_brief_moves_the_tokens_of_the_message_with_the_text() {
        let claimed = claim(&concierge("task-1"), Spelling::Mcp).unwrap();
        let attachment = Attachment {
            kind: AttachmentKind::File,
            name: "a.txt".to_owned(),
            path: "a.txt".into(),
            bytes: 1,
            preview: None,
        };
        let message = Message {
            text: "See a.txt".to_owned(),
            tokens: vec![Token {
                range: 4..9,
                attachment,
            }],
            tray: Vec::new(),
        };

        let briefed = claimed.briefed(None, message);

        assert!(briefed.check().is_ok(), "{briefed:?}");
        assert!(briefed.text.ends_with("See a.txt"));
        let range = &briefed.tokens[0].range;
        assert_eq!(
            &briefed.text[range.start as usize..range.end as usize],
            "a.txt"
        );
    }

    #[test]
    fn adopting_records_when_absent_keeps_the_same_task_and_refuses_another() {
        let started = Started::default();
        assert!(started.adopt(id(1), &by("task-1")));
        assert!(started.adopt(id(1), &by("task-1")));
        assert!(!started.adopt(id(1), &by("task-2")));
        assert_eq!(started.of(id(1)), Some(by("task-1")));
    }
}
