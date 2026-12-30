//! Which root Sessions a Concierge Task started or last steered (phase 13's
//! linked Projects; ADR 0256): a root `start_conversation` opened from a
//! Concierge Task token remembers that Task and is told so in its brief, and
//! a `send_follow_up` from a Concierge Task token to a root makes that Task
//! the reply target of the root's tree once the message reaches the root's
//! Harness, as a turn or a Steer. A brief goes before it when the last brief
//! the Harness received named another Task, or none did. Every
//! `message_concierge` from the tree names the Task, so Concierge hands the
//! message to it. Targets and delivered briefs survive restarts (ADR 0303).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, Weak};

use serde::{Deserialize, Serialize};

mod store;

use ensemblr_control::guardrails::Spend;
use ensemblr_control::{Origin, OriginKind, Tree};
use ensemblr_core::SessionId;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_policy::Spelling;

use crate::control::ledger;
use crate::shared::Shared;
use crate::state::lock;

/// The Concierge Task that started or last steered a root Session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct StartedBy {
    /// Concierge's Task id, opaque.
    pub(crate) task: String,
    /// Its title, fitted, as the mint carried it.
    pub(crate) title: String,
}

/// A root a Concierge Task reaches.
#[derive(Debug, Serialize, Deserialize)]
struct Root {
    /// The reply target of its tree.
    #[serde(flatten)]
    by: StartedBy,
    /// The Task named in the last brief its Harness received.
    told: Option<String>,
}

/// The roots Concierge Tasks started or last steered, restored from local settings.
#[derive(Debug, Default)]
pub(crate) struct Started {
    /// Each root's reply target and last brief.
    roots: Mutex<HashMap<SessionId, Root>>,
    /// The local store, attached before Session actors start.
    state: OnceLock<Weak<crate::state::State>>,
    /// The claims of accepted messages that haven't reached their Harness,
    /// by Session and prompt id. Removing a queued row drops its claim.
    waiting: Mutex<HashMap<(SessionId, PromptId), Claim>>,
}

impl Started {
    /// `by` started `root`: it is the reply target, and `root` has read no
    /// brief that wasn't recorded before.
    pub(crate) fn record(&self, root: SessionId, by: StartedBy) {
        let mut roots = lock(&self.roots);
        let told = roots.remove(&root).and_then(|known| known.told);
        roots.insert(root, Root { by, told });
        self.save(root, roots.get(&root));
    }

    /// The Task that started or last steered `root`, if one did.
    pub(crate) fn of(&self, root: SessionId) -> Option<StartedBy> {
        lock(&self.roots).get(&root).map(|known| known.by.clone())
    }

    /// Whether no Task but `by`'s holds `root`.
    pub(crate) fn open_to(&self, root: SessionId, by: &StartedBy) -> bool {
        self.of(root).is_none_or(|known| known.task == by.task)
    }

    /// Adopts `root` for `by` in one step: it records `by` when no Task is
    /// recorded, keeps the record when it is `by`'s and refuses another
    /// Task's.
    ///
    /// # Returns
    /// Whether `by` now holds `root`.
    pub(crate) fn adopt(&self, root: SessionId, by: &StartedBy) -> bool {
        let mut roots = lock(&self.roots);
        if let Some(known) = roots.get(&root) {
            return known.by.task == by.task;
        }
        let by = by.clone();
        roots.insert(root, Root { by, told: None });
        self.save(root, roots.get(&root));
        true
    }

    /// Drops `root`'s record after a failed or cancelled start, if it is
    /// still `by`'s and `root` never read a brief.
    pub(crate) fn forget_untold(&self, root: SessionId, by: &StartedBy) {
        let mut roots = lock(&self.roots);
        if roots
            .get(&root)
            .is_some_and(|known| known.by.task == by.task && known.told.is_none())
        {
            roots.remove(&root);
            self.save(root, None);
        }
    }

    /// Keeps `claim` until the message sent to `root` as `prompt` reaches
    /// its Harness.
    pub(crate) fn hold(&self, root: SessionId, prompt: PromptId, claim: Claim) {
        lock(&self.waiting).insert((root, prompt), claim);
    }

    /// Takes back the claim held for `prompt` of `root`, if one is.
    pub(crate) fn release(&self, root: SessionId, prompt: PromptId) -> Option<Claim> {
        lock(&self.waiting).remove(&(root, prompt))
    }

    /// `message` as `root`'s Harness gets it now: briefed when a claim is
    /// held for `prompt` and asks for it ([`Claim::briefed`]).
    pub(crate) fn briefed(
        &self,
        root: SessionId,
        prompt: Option<PromptId>,
        message: Message,
    ) -> Message {
        let Some(claim) =
            prompt.and_then(|prompt| lock(&self.waiting).get(&(root, prompt)).cloned())
        else {
            return message;
        };
        let told = lock(&self.roots)
            .get(&root)
            .and_then(|known| known.told.clone());
        claim.briefed(told.as_deref(), message)
    }

    /// Makes the Task of `claim` `root`'s reply target, and the one `root`
    /// was last told of when the claim carries a brief.
    fn steered(&self, root: SessionId, claim: Claim) {
        let mut roots = lock(&self.roots);
        let told = match claim.brief {
            Some(_) => Some(claim.by.task.clone()),
            None => roots.remove(&root).and_then(|known| known.told),
        };
        roots.insert(root, Root { by: claim.by, told });
        self.save(root, roots.get(&root));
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

/// What a message from a Concierge Task to a root asks of the root's
/// Session actor: when the message reaches the Harness it records `by` as the
/// root's reply target and starts the root's `message_concierge` budget over,
/// and `brief` goes before it unless the root was last told of `by`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Claim {
    /// The Task to record as the root's reply target.
    pub(crate) by: StartedBy,
    /// The brief to prefix, as the root's Harness spells its tools; `None`
    /// for a message that has its own, a peer's first.
    pub(crate) brief: Option<String>,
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
        brief: Some(steering_brief(title, spelling)),
    })
}

impl Claim {
    /// `message` as the root's Harness gets it for this claim: the brief
    /// first unless the root was last told of the claim's Task.
    ///
    /// # Arguments
    /// `told` is the Task named in the last brief the root received;
    /// `message` is what the Task wrote.
    ///
    /// # Returns
    /// `message` as it is, or with the brief and a blank line before its
    /// text, every token's range moved past them.
    pub(crate) fn briefed(&self, told: Option<&str>, message: Message) -> Message {
        let Some(brief) = &self.brief else {
            return message;
        };
        if told == Some(self.by.task.as_str()) {
            return message;
        }
        let prefix = format!("{brief}\n\n");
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

/// The message sent as `prompt` reached `root`'s Harness: when a claim is
/// held for it, its Task becomes the reply target of `root`'s tree and
/// `root`'s `message_concierge` budget starts over.
///
/// # Arguments
/// `shared` holds the map and the ledger; `root` is the Session the actor
/// runs; `prompt` is the delivered message's id.
pub(crate) fn commit(shared: &Shared, root: SessionId, prompt: Option<PromptId>) {
    let started = &shared.control.bridge.started;
    let Some(claim) = prompt.and_then(|prompt| started.release(root, prompt)) else {
        return;
    };
    started.steered(root, claim);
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
            memory: ensemblr_control::audience::MemoryUse::Off,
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
            memory: ensemblr_control::audience::MemoryUse::Off,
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
        assert!(claimed.brief.unwrap().contains("\"Title task-1\""));
    }

    #[test]
    fn a_claim_briefs_the_message_unless_the_root_was_told_of_its_task() {
        let claimed = claim(&concierge("task-1"), Spelling::Mcp).unwrap();
        let message = Message::text("Go on.");

        let none = claimed.briefed(None, message.clone());
        let brief = claimed.brief.as_deref().unwrap();
        assert_eq!(none.text, format!("{brief}\n\nGo on."));
        let other = claimed.briefed(Some("task-2"), message.clone());
        assert_eq!(other.text, none.text);
        assert_eq!(claimed.briefed(Some("task-1"), message.clone()), message);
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
    fn a_failed_start_forgets_only_its_own_untold_root() {
        let started = Started::default();
        started.record(id(1), by("task-1"));
        started.forget_untold(id(1), &by("task-2"));
        assert_eq!(started.of(id(1)), Some(by("task-1")), "another Task's");
        started.forget_untold(id(1), &by("task-1"));
        assert_eq!(started.of(id(1)), None);

        let told = claim(&concierge("task-1"), Spelling::Mcp).unwrap();
        started.steered(id(1), told);
        started.forget_untold(id(1), &by("task-1"));
        assert_eq!(started.of(id(1)), Some(by("task-1")), "it read the brief");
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
