//! Which root Sessions a Concierge Task started or last steered (phase 13's
//! linked Projects; ADR 0253): a root `start_conversation` opened from a
//! Concierge Task token remembers that Task and is told so in its brief, and
//! a `send_follow_up` from a Concierge Task token makes that Task the
//! reply target of the target's tree, telling the root so when the Task
//! changes. Every `message_concierge` from the tree names the Task, so
//! Concierge hands the message to it.
//!
//! shortcut: kept in memory for the daemon's run, so after an Ensemblr
//! restart the tree's messages carry no Task until the next follow-up
//! restores it, and Concierge hands them to its Bridge Task meanwhile;
//! persist it with the Session's lineage if that matters.

use std::collections::HashMap;
use std::sync::Mutex;

use ensemblr_control::{Origin, OriginKind, Tree};
use ensemblr_core::SessionId;
use ensemblr_policy::Spelling;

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

/// The roots Concierge Tasks started or last steered in this daemon run, and
/// the lock that makes deciding, recording and sending one steer a single
/// step.
#[derive(Debug, Default)]
pub(crate) struct Started {
    /// The recorded Task of each root.
    roots: Mutex<HashMap<SessionId, StartedBy>>,
    /// Held by a Concierge follow-up from its decision to the send it makes,
    /// and by a Concierge review from its adoption check to its record, so two
    /// Tasks never decide on the same record. Never held across a turn wait.
    steering: tokio::sync::Mutex<()>,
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

    /// Puts `previous` back for `root` after a send that failed, but only
    /// while `claimed` is still the recorded Task: another record since is
    /// left alone.
    pub(crate) fn restore(
        &self,
        root: SessionId,
        claimed: &StartedBy,
        previous: Option<StartedBy>,
    ) {
        let mut roots = lock(&self.roots);
        if roots.get(&root) != Some(claimed) {
            return;
        }
        match previous {
            Some(previous) => roots.insert(root, previous),
            None => roots.remove(&root),
        };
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

/// Takes the steering lock for a Concierge `origin`, so deciding, recording
/// and sending of one steer, or one review's adoption, can't interleave with
/// another Task's.
///
/// # Returns
/// The guard for a Concierge Task; `None` for any other caller, which never
/// records a Task.
pub(crate) async fn hold<'a>(
    started: &'a Started,
    origin: &Origin,
) -> Option<tokio::sync::MutexGuard<'a, ()>> {
    match origin.kind {
        OriginKind::Concierge { .. } => Some(started.steering.lock().await),
        _ => None,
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

/// What a follow-up from a Concierge Task to a tree's root does to the tree.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Steer {
    /// The Task to record as the root's reply target once the message is
    /// accepted.
    pub(crate) by: StartedBy,
    /// The steering brief to prefix, when the Task differs from the one
    /// recorded for the root.
    pub(crate) brief: Option<String>,
}

/// What `origin`'s follow-up to a tree rooted at `root` records and says.
///
/// # Arguments
/// `started` is the map to read; `origin` is the caller; `root` is the
/// target's tree root; `spelling` is the root's Harness spelling.
///
/// # Returns
/// `None` for any caller that is no Concierge Task; else the Task to record
/// and, when it differs from the recorded one, the steering brief.
pub(crate) fn steer(
    started: &Started,
    origin: &Origin,
    root: SessionId,
    spelling: Spelling,
) -> Option<Steer> {
    let OriginKind::Concierge { task, title, .. } = &origin.kind else {
        return None;
    };
    let changed = started.of(root).is_none_or(|known| known.task != *task);
    Some(Steer {
        by: StartedBy {
            task: task.clone(),
            title: title.clone(),
        },
        brief: changed.then(|| steering_brief(title, spelling)),
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_control::{LeaseId, OriginKind};
    use ensemblr_core::HarnessId;
    use ensemblr_core::control::{Lineage, SpawnKind};
    use ensemblr_policy::Spelling;

    use super::{Started, StartedBy, brief, steer, steering_brief};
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

    /// Plays one accepted follow-up from `origin` to `root`: what the
    /// daemon does around the send.
    fn follow_up(
        started: &Started,
        origin: &Origin,
        root: ensemblr_core::SessionId,
    ) -> Option<String> {
        let steer = steer(started, origin, root, Spelling::Mcp)?;
        started.record(root, steer.by);
        steer.brief
    }

    #[test]
    fn a_concierge_follow_up_makes_its_task_the_reply_target_of_the_whole_tree() {
        let started = Started::default();
        let brief = follow_up(&started, &concierge("task-1"), id(1));
        assert!(brief.is_some_and(|text| text.contains("\"Title task-1\"")));
        let child = Lineage::spawned(id(1), Some(&Lineage::ROOT), true, SpawnKind::Child);
        for member in [origin(id(1), Lineage::ROOT), origin(id(2), child)] {
            let ensemblr_control::Tree::Session(root) = member.tree() else {
                panic!("a Session's tree");
            };
            assert_eq!(
                started.of(root).map(|by| by.task),
                Some("task-1".to_owned())
            );
        }
    }

    #[test]
    fn a_second_task_replaces_the_first_and_the_same_task_is_briefed_once() {
        let started = Started::default();
        assert!(follow_up(&started, &concierge("task-1"), id(1)).is_some());
        assert!(follow_up(&started, &concierge("task-1"), id(1)).is_none());
        assert!(follow_up(&started, &concierge("task-2"), id(1)).is_some());
        assert_eq!(
            started.of(id(1)).map(|by| by.task),
            Some("task-2".to_owned())
        );
    }

    #[test]
    fn a_session_follow_up_records_nothing() {
        let started = Started::default();
        assert_eq!(
            follow_up(&started, &origin(id(2), Lineage::ROOT), id(1)),
            None
        );
        assert_eq!(started.of(id(1)), None);
    }

    #[test]
    fn the_steering_brief_names_the_task_and_the_tool() {
        let text = steering_brief("Plan", Spelling::Bare);
        assert!(text.contains("\"Plan\" is steering you now"), "{text}");
        assert!(text.contains("`ensemblr_message_concierge`"), "{text}");
    }

    /// A `StartedBy` for `task`.
    fn by(task: &str) -> StartedBy {
        StartedBy {
            task: task.to_owned(),
            title: format!("Title {task}"),
        }
    }

    #[test]
    fn a_failed_send_restores_the_previous_task_only_while_the_claim_is_still_recorded() {
        let started = Started::default();
        let previous = started.record(id(1), by("task-1"));
        assert_eq!(previous, None);
        let before = started.record(id(1), by("task-2"));
        started.restore(id(1), &by("task-2"), before);
        assert_eq!(started.of(id(1)), Some(by("task-1")));

        let before = started.record(id(1), by("task-2"));
        started.record(id(1), by("task-3"));
        started.restore(id(1), &by("task-2"), before);
        assert_eq!(
            started.of(id(1)),
            Some(by("task-3")),
            "another record stays"
        );

        let started = Started::default();
        let before = started.record(id(2), by("task-1"));
        started.restore(id(2), &by("task-1"), before);
        assert_eq!(started.of(id(2)), None, "nothing was recorded before");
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
