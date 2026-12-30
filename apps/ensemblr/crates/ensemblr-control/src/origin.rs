//! Who a token stands for (phase 12's §3.5, ADR 0111): the token decides
//! who is calling, never the agent. A token is 128 random bits, held in
//! memory only, 32 lowercase hex digits on the wire; its `Debug` never
//! shows it. The registry that mints and resolves them is Builder A's
//! ([`crate::registry`]).

use std::fmt;

use ensemblr_base::hex;
use ensemblr_core::control::Lineage;
use ensemblr_core::{
    AutomationName, AutomationRef, AutomationRunId, HarnessId, ProjectId, SessionId, WorkspaceId,
};
use ensemblr_policy::{Role, Spelling};

use crate::audience::MemoryUse;

/// A control token.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Token([u8; 16]);

impl Token {
    /// The token of `bytes`, which must be random (A mints them).
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Its bytes, for a constant-time comparison.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// As `Authorization: Bearer` and `ENSEMBLR_CONTROL_TOKEN` carry it.
    #[must_use]
    pub fn hex(&self) -> String {
        hex::encode(&self.0)
    }

    /// The token `text` spells: exactly 32 lowercase hex digits.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        hex::decode(text).map(Self)
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Token(…)")
    }
}

/// The opaque identity of one Concierge Task token lease. It never goes
/// on the wire, and its `Debug` never shows it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct LeaseId([u8; 16]);

impl LeaseId {
    /// An identity from random bytes. The registry uses the token's bytes,
    /// so replacing a token always replaces its lease identity too.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    pub(crate) const fn for_token(token: Token) -> Self {
        Self(token.0)
    }
}

impl fmt::Debug for LeaseId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("LeaseId(…)")
    }
}

/// What kind of caller a token stands for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum OriginKind {
    /// A Session's Harness process: minted when it starts, released when
    /// it exits.
    Session {
        /// The Session.
        session: SessionId,
        /// Its Harness.
        harness: HarnessId,
    },
    /// A Workspace's terminals: every interactive shell of the Workspace in
    /// this daemon run.
    Terminal {
        /// `ws:<workspaceId>:<daemonRunId>`, its root tree.
        tree: String,
    },
    /// A Concierge Task's Harness process, driving Ensemblr as the
    /// Concierge: minted by the Bridge token for one process, released when
    /// it stops, gone with this daemon run (ADR 0124).
    Concierge {
        /// Concierge's Task id, as text: opaque, 1 to 64 letters, digits
        /// or hyphens.
        task: String,
        /// The Task's title as Concierge gave it, fitted: what Ensemblr
        /// shows of who asked.
        title: String,
        /// This token lease's identity, binding short-lived approvals to
        /// this process rather than only to its reusable Task id.
        lease: LeaseId,
        /// The Ensemblr Projects the Task links that Ensemblr has, no two
        /// the same: the token reaches only them (the linked Projects).
        projects: Vec<ProjectId>,
    },
    /// The Concierge daemon, by the token `control.json` holds: one per
    /// daemon run, which may call only the Bridge's operations (ADR 0124 and
    /// ADR 0126).
    Bridge,
    /// One run of a Project automation, driving Ensemblr from the command
    /// it runs: minted when the run's process starts, revoked when the run
    /// ends, times out or is cancelled, gone with this daemon run (ADR
    /// 0251). It reaches only its own Project.
    Automation {
        /// The Project that declares the automation.
        project: ProjectId,
        /// The automation's name.
        automation: AutomationName,
        /// This run.
        run: AutomationRunId,
    },
}

/// Who a token stands for, fixed when it is minted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The kind of caller.
    pub kind: OriginKind,
    /// Its Workspace; `None` for the Concierge, which names one per call,
    /// and for the Bridge.
    pub workspace: Option<WorkspaceId>,
    /// A Session's lineage, as its `SessionOpened` recorded it; a root's
    /// for a terminal and the Concierge.
    pub lineage: Lineage,
    /// It has a chat tab (every Session does).
    pub has_chat_tab: bool,
    /// How it spells the tools, for every note that names one.
    pub spelling: Spelling,
    /// What it may do with the shared memory, settled at its launch.
    pub memory: MemoryUse,
}

/// A guardrail's key: the tree whose budgets a call spends.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tree {
    /// A Session's tree, by its root.
    Session(SessionId),
    /// A Workspace's terminals in this daemon run.
    Workspace(String),
    /// A Concierge Task, by its id: its budgets count per Ensemblr run
    /// (`concierge:<runId>:<task>` in the ledger).
    Concierge(String),
    /// The Bridge, which spends no budget.
    Bridge,
    /// One automation run: its budgets count per run (ADR 0251).
    Automation(AutomationRunId),
}

impl Origin {
    /// The caller a run of `automation` of `project` is (ADR 0251): no
    /// Workspace, no chat tab, bare tool names, and `run` in its lineage.
    #[must_use]
    pub const fn for_automation(
        project: ProjectId,
        automation: AutomationName,
        run: AutomationRunId,
    ) -> Self {
        Self {
            kind: OriginKind::Automation {
                project,
                automation,
                run,
            },
            workspace: None,
            lineage: Lineage {
                automation: Some(AutomationRef {
                    project,
                    automation,
                    run,
                    pickup: false,
                }),
                ..Lineage::ROOT
            },
            has_chat_tab: false,
            spelling: Spelling::Bare,
            memory: MemoryUse::Off,
        }
    }

    /// The Session it is, if it is one.
    #[must_use]
    pub const fn session(&self) -> Option<SessionId> {
        match self.kind {
            OriginKind::Session { session, .. } => Some(session),
            OriginKind::Terminal { .. }
            | OriginKind::Concierge { .. }
            | OriginKind::Bridge
            | OriginKind::Automation { .. } => None,
        }
    }

    /// The Projects a Concierge Task token or an automation run's token
    /// reaches; `None` for every other caller, which this scope doesn't
    /// bind.
    #[must_use]
    pub fn linked(&self) -> Option<&[ProjectId]> {
        match &self.kind {
            OriginKind::Concierge { projects, .. } => Some(projects),
            OriginKind::Automation { project, .. } => Some(std::slice::from_ref(project)),
            OriginKind::Session { .. } | OriginKind::Terminal { .. } | OriginKind::Bridge => None,
        }
    }

    /// Whether the token reaches `project`: always, but for a Concierge Task
    /// token whose Task doesn't link it and an automation run's token of
    /// another Project.
    #[must_use]
    pub fn reaches(&self, project: ProjectId) -> bool {
        self.linked().is_none_or(|linked| linked.contains(&project))
    }

    /// The automation run the token stands for, if it is one.
    #[must_use]
    pub const fn automation(&self) -> Option<AutomationRunId> {
        match self.kind {
            OriginKind::Automation { run, .. } => Some(run),
            _ => None,
        }
    }

    /// The tree its budgets count against: a Session's root (itself for a
    /// root, and for a leaf with no proven root).
    #[must_use]
    pub fn tree(&self) -> Tree {
        match &self.kind {
            OriginKind::Session { session, .. } => Tree::Session(self.lineage.tree_root(*session)),
            OriginKind::Terminal { tree } => Tree::Workspace(tree.clone()),
            OriginKind::Concierge { task, .. } => Tree::Concierge(task.clone()),
            OriginKind::Bridge => Tree::Bridge,
            OriginKind::Automation { run, .. } => Tree::Automation(*run),
        }
    }

    /// Its role for phase 11's Plan Mode denials: a terminal, the
    /// Concierge, the Bridge and an automation run act as roots; a
    /// sub-agent whose lineage isn't proven is a leaf.
    #[must_use]
    pub const fn role(&self) -> Role {
        match (&self.kind, self.lineage.depth, self.lineage.root) {
            (OriginKind::Session { .. }, 0, _)
            | (
                OriginKind::Terminal { .. }
                | OriginKind::Concierge { .. }
                | OriginKind::Bridge
                | OriginKind::Automation { .. },
                ..,
            ) => Role::Root,
            (OriginKind::Session { .. }, 1, Some(_)) => Role::Manager,
            (OriginKind::Session { .. }, ..) => Role::Leaf,
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::control::{Lineage, SpawnKind};
    use ensemblr_core::{HarnessId, SessionId};
    use ensemblr_policy::{Role, Spelling};

    use super::{LeaseId, Origin, OriginKind, Token, Tree};

    #[test]
    fn a_token_is_32_hex_digits_and_never_debug_printed() {
        let token = Token::from_bytes([0xab; 16]);
        assert_eq!(token.hex(), "ab".repeat(16));
        assert_eq!(Token::parse(&token.hex()), Some(token));
        assert_eq!(format!("{token:?}"), "Token(…)");
        assert_eq!(
            format!("{:?}", LeaseId::from_bytes([0xab; 16])),
            "LeaseId(…)"
        );
        for bad in ["", "AB".repeat(16).as_str(), "zz".repeat(16).as_str(), "ab"] {
            assert_eq!(Token::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_sessions_tree_and_role_come_from_its_lineage() {
        let id = |text: &str| text.parse::<SessionId>().ok();
        let (Some(root), Some(own)) = (
            id("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70"),
            id("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71"),
        ) else {
            panic!("ids parse");
        };
        let child = Lineage::spawned(root, Some(&Lineage::ROOT), true, SpawnKind::Child);
        let origin = |lineage| Origin {
            memory: crate::audience::MemoryUse::Off,
            kind: OriginKind::Session {
                session: own,
                harness: HarnessId::Fake,
            },
            workspace: None,
            lineage,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        };
        assert_eq!(origin(child).tree(), Tree::Session(root));
        assert_eq!(origin(child).role(), Role::Manager);
        let unproven = Lineage::spawned(root, None, true, SpawnKind::Child);
        assert_eq!(origin(unproven).role(), Role::Leaf);
        assert_eq!(origin(Lineage::ROOT).role(), Role::Root);
    }

    #[test]
    fn an_automation_runs_budgets_count_per_run_and_it_reaches_its_project_alone() {
        let project: ensemblr_core::ProjectId =
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap();
        let run = |n: u128| -> ensemblr_core::AutomationRunId {
            format!("0192f2a0-7c1e-7d3a-9b4e-{n:012x}").parse().unwrap()
        };
        let origin = |n| Origin {
            memory: crate::audience::MemoryUse::Off,
            kind: OriginKind::Automation {
                project,
                automation: ensemblr_core::AutomationName::new("factory-dispatch").unwrap(),
                run: run(n),
            },
            workspace: None,
            lineage: Lineage::ROOT,
            has_chat_tab: false,
            spelling: Spelling::Bare,
        };
        assert_eq!(origin(1).tree(), Tree::Automation(run(1)));
        assert_ne!(origin(1).tree(), origin(2).tree(), "two runs, two trees");
        assert_eq!(origin(1).role(), Role::Root);
        assert_eq!(origin(1).linked(), Some(&[project][..]));
        assert_eq!(origin(1).session(), None);
        assert_eq!(origin(1).automation(), Some(run(1)));
    }
}
