//! What the control layer keeps in the log (phase 12, ADR 0111): a
//! Session's lineage, recorded once on `SessionOpened` so who may steer and
//! wait on whom survives a restart, and the id of a confirmation the user
//! answers.
//!
//! A chat tab is a Session (phase 12 Q17): a sub-agent the control layer
//! spawns is a Session of the caller's Workspace whose lineage names its
//! parent, its tree's root and its depth.

use serde::{Deserialize, Serialize};

use crate::{AutomationRef, SessionId};

/// The deepest a delegation tree goes: a root at 0, its managers at 1,
/// their leaves at 2 (ADR 0111).
pub const MAX_DEPTH: u8 = 2;

/// How a root delegates, pinned when it opens (ADR 0111): through
/// Ensemblr's control tools, or its Harness's own sub-agents. Every
/// descendant delegates through Ensemblr.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Delegation {
    /// `ensemblr_start_conversation` and the rest.
    #[default]
    Ensemblr,
    /// Claude Code's `Agent`; Ensemblr's spawn ops are withheld.
    Native,
}

/// How a Session was spawned through the control layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpawnKind {
    /// A sub-agent, one level below its parent.
    Child,
    /// A peer orchestrator: a root of its own, started by another.
    Peer,
    /// A review (`ensemblr_start_review`): a root that may not open a
    /// review itself.
    Review,
}

/// Where a Session sits in its delegation tree.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Lineage {
    /// The Session that spawned it; `None` for one the user opened.
    #[serde(default)]
    pub parent: Option<SessionId>,
    /// Its tree's root; `None` for a root (depth 0), and for a leaf whose
    /// parent couldn't be proven.
    #[serde(default)]
    pub root: Option<SessionId>,
    /// 0 for a root, 1 for a manager, 2 for a leaf.
    #[serde(default)]
    pub depth: u8,
    /// How it delegates.
    #[serde(default)]
    pub delegation: Delegation,
    /// How it was spawned; `None` for one the user opened.
    #[serde(default)]
    pub spawn: Option<SpawnKind>,
    /// The automation run that started this root, when one did (ADR 0251).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automation: Option<AutomationRef>,
}

impl Lineage {
    /// A Session the user opened, delegating through Ensemblr.
    pub const ROOT: Self = Self {
        parent: None,
        root: None,
        depth: 0,
        delegation: Delegation::Ensemblr,
        spawn: None,
        automation: None,
    };

    /// The lineage of a root Session that a run of `automation` starts.
    #[must_use]
    pub const fn started_by(automation: AutomationRef) -> Self {
        Self {
            spawn: Some(SpawnKind::Peer),
            automation: Some(automation),
            ..Self::ROOT
        }
    }

    /// The lineage of what `caller` spawns as `spawn`, given the caller's
    /// own lineage when it is known and whether it sits in the Workspace
    /// the spawn opens in. A peer or a review is a root of its own. A child
    /// sits one below its parent, unless the parent is unknown, in another
    /// Workspace, a descendant without a root, or already at
    /// [`MAX_DEPTH`]: then it is a depth-2 leaf with no root (fail closed,
    /// ADR 0111).
    #[must_use]
    pub fn spawned(
        caller: SessionId,
        of_caller: Option<&Self>,
        same_workspace: bool,
        spawn: SpawnKind,
    ) -> Self {
        let born = Self {
            parent: Some(caller),
            spawn: Some(spawn),
            ..Self::ROOT
        };
        if spawn != SpawnKind::Child {
            return born;
        }
        match of_caller {
            Some(parent)
                if same_workspace
                    && parent.depth < MAX_DEPTH
                    && (parent.depth == 0 || parent.root.is_some()) =>
            {
                Self {
                    root: Some(parent.root.unwrap_or(caller)),
                    depth: parent.depth + 1,
                    ..born
                }
            }
            _ => Self {
                depth: MAX_DEPTH,
                ..born
            },
        }
    }

    /// Whether this is a sub-agent `parent` opened itself, one level down:
    /// not a peer or a review it spawned.
    #[must_use]
    pub fn is_child_of(&self, parent: SessionId) -> bool {
        self.parent == Some(parent) && self.spawn == Some(SpawnKind::Child)
    }

    /// The root of its tree: its own `id` for a root.
    #[must_use]
    pub fn tree_root(&self, id: SessionId) -> SessionId {
        if self.depth == 0 {
            id
        } else {
            self.root.unwrap_or(id)
        }
    }
}

ensemblr_base::id! {
    /// Identifies a confirmation the control layer waits on: a control
    /// write under Approval required, a peer, a frontier model, a settings
    /// change.
    ConfirmationId
}

crate::id::as_string!(ConfirmationId);

#[cfg(test)]
mod tests {
    use super::{Lineage, MAX_DEPTH, SpawnKind};
    use crate::{AutomationName, AutomationRef, AutomationRunId, ProjectId, SessionId};

    fn id(n: u128) -> SessionId {
        SessionId::from_uuid(ensemblr_base::__private::Uuid::from_u128(n))
    }

    #[test]
    fn a_child_sits_one_below_its_parent_in_the_same_tree() {
        let root = id(1);
        let manager = Lineage::spawned(root, Some(&Lineage::ROOT), true, SpawnKind::Child);
        assert_eq!((manager.depth, manager.root), (1, Some(root)));
        let leaf = Lineage::spawned(id(2), Some(&manager), true, SpawnKind::Child);
        assert_eq!(
            (leaf.depth, leaf.root, leaf.parent),
            (2, Some(root), Some(id(2)))
        );
        assert_eq!(leaf.tree_root(id(3)), root);
        assert_eq!(Lineage::ROOT.tree_root(root), root);
    }

    #[test]
    fn an_unproven_parent_makes_a_rootless_leaf() {
        let deep = Lineage {
            depth: MAX_DEPTH,
            root: Some(id(1)),
            ..Lineage::ROOT
        };
        let rootless = Lineage {
            depth: 1,
            root: None,
            ..Lineage::ROOT
        };
        for (parent, same) in [
            (None, true),
            (Some(&Lineage::ROOT), false),
            (Some(&deep), true),
            (Some(&rootless), true),
        ] {
            let child = Lineage::spawned(id(9), parent, same, SpawnKind::Child);
            assert_eq!((child.depth, child.root), (MAX_DEPTH, None));
        }
    }

    #[test]
    fn a_peer_and_a_review_are_roots_of_their_own() {
        for spawn in [SpawnKind::Peer, SpawnKind::Review] {
            let opened = Lineage::spawned(id(1), None, false, spawn);
            assert_eq!(
                (opened.depth, opened.root, opened.spawn),
                (0, None, Some(spawn))
            );
        }
    }

    #[test]
    fn an_old_event_reads_as_a_root() {
        let read: Lineage = serde_json::from_str("{}").unwrap_or(Lineage {
            depth: 9,
            ..Lineage::ROOT
        });
        assert_eq!(read, Lineage::ROOT);
    }

    #[test]
    fn a_lineage_names_the_automation_run_that_started_it_and_older_logs_still_read() {
        let old: Lineage = serde_json::from_str(r#"{"depth":0}"#).unwrap();
        assert_eq!(old, Lineage::ROOT);
        assert_eq!(
            serde_json::to_string(&Lineage::ROOT).unwrap(),
            r#"{"parent":null,"root":null,"depth":0,"delegation":"ensemblr","spawn":null}"#,
            "a Session no automation started writes what it always wrote"
        );
        let started = Lineage {
            automation: Some(AutomationRef {
                project: ProjectId::from_uuid(ensemblr_base::__private::Uuid::from_u128(1)),
                automation: AutomationName::new("factory-dispatch").unwrap(),
                run: AutomationRunId::from_uuid(ensemblr_base::__private::Uuid::from_u128(2)),
                pickup: false,
            }),
            ..Lineage::ROOT
        };
        let json = serde_json::to_string(&started).unwrap();
        assert_eq!(serde_json::from_str::<Lineage>(&json).unwrap(), started);
        assert!(json.contains("factory-dispatch"));
    }
}
