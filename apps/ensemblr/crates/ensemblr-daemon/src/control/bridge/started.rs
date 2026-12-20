//! Which root Sessions a Concierge Task started (phase 13's linked
//! Projects): a root `start_conversation` opened from a Concierge Task
//! token remembers that Task, is told so in its brief, and every
//! `message_concierge` from its tree names the Task, so Concierge hands the
//! message to it.
//!
//! shortcut: kept in memory for the daemon's run, so after an Ensemblr
//! restart the tree's messages carry no Task and Concierge hands them to its
//! Bridge Task; persist it with the Session's lineage if that matters.

use std::collections::HashMap;
use std::sync::Mutex;

use ensemblr_control::{Origin, Tree};
use ensemblr_core::SessionId;
use ensemblr_policy::Spelling;

use crate::shared::Shared;
use crate::state::lock;

/// The Concierge Task behind a root Session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StartedBy {
    /// Concierge's Task id, opaque.
    pub(crate) task: String,
    /// Its title, fitted, as the mint carried it.
    pub(crate) title: String,
}

/// The roots Concierge Tasks started in this daemon run.
#[derive(Debug, Default)]
pub(crate) struct Started(Mutex<HashMap<SessionId, StartedBy>>);

impl Started {
    /// `root` was started by `by`.
    pub(crate) fn record(&self, root: SessionId, by: StartedBy) {
        lock(&self.0).insert(root, by);
    }

    /// The Task that started `root`, if one did.
    pub(crate) fn of(&self, root: SessionId) -> Option<StartedBy> {
        lock(&self.0).get(&root).cloned()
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

#[cfg(test)]
mod tests {
    use ensemblr_control::OriginKind;
    use ensemblr_core::HarnessId;
    use ensemblr_core::control::{Lineage, SpawnKind};
    use ensemblr_policy::Spelling;

    use super::{Started, StartedBy, brief};
    use ensemblr_control::Origin;

    fn id(n: u8) -> ensemblr_core::SessionId {
        format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
            .parse()
            .unwrap()
    }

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

    #[test]
    fn a_tree_a_concierge_task_started_names_that_task() {
        let started = Started::default();
        let by = StartedBy {
            task: "task-1".to_owned(),
            title: "Plan".to_owned(),
        };
        started.record(id(1), by.clone());
        let child = Lineage::spawned(id(1), Some(&Lineage::ROOT), true, SpawnKind::Child);
        for member in [origin(id(1), Lineage::ROOT), origin(id(2), child)] {
            let ensemblr_control::Tree::Session(root) = member.tree() else {
                panic!("a Session's tree");
            };
            assert_eq!(started.of(root), Some(by.clone()));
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
}
