//! The origins' registry (phase 12's §3.5; Builder A): mints a token per
//! Harness process and per Workspace's terminals, resolves a request's
//! bearer token to its [`crate::origin::Origin`], and releases them when
//! the process exits or the Workspace is archived. In memory only.
//!
//! A token is 128 bits from the operating system's generator. Resolving
//! compares the presented token with every live one in constant time and
//! never stops early, so how long it takes says nothing about how close a
//! guess came.

use std::sync::{Arc, PoisonError, RwLock};

use ensemblr_core::control::Lineage;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_policy::Spelling;
use subtle::{Choice, ConstantTimeEq};

use crate::origin::{Origin, OriginKind, Token};

/// Every live token and whom it stands for.
#[derive(Debug, Default)]
pub struct Registry {
    live: RwLock<Vec<(Token, Arc<Origin>)>>,
}

impl Registry {
    /// A fresh token for `origin`. A Session's earlier token goes: one
    /// process holds one. `None` when the system has no randomness to give.
    pub fn mint(&self, origin: Origin) -> Option<Token> {
        let token = fresh()?;
        let session = origin.session();
        let mut live = self.live.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(session) = session {
            live.retain(|(_, known)| known.session() != Some(session));
        }
        live.push((token, Arc::new(origin)));
        Some(token)
    }

    /// The token of `workspace`'s terminals in this daemon run, whose root
    /// tree is `tree` (`ws:<workspaceId>:<runId>`), minted the first time
    /// it is asked for.
    pub fn terminal(&self, workspace: WorkspaceId, tree: &str) -> Option<Token> {
        let known = |origin: &Origin| matches!(&origin.kind, OriginKind::Terminal { tree: held } if held == tree);
        {
            let live = self.live.read().unwrap_or_else(PoisonError::into_inner);
            if let Some((token, _)) = live.iter().find(|(_, origin)| known(origin)) {
                return Some(*token);
            }
        }
        let mut live = self.live.write().unwrap_or_else(PoisonError::into_inner);
        // Another start may have minted it while this one waited.
        if let Some((token, _)) = live.iter().find(|(_, origin)| known(origin)) {
            return Some(*token);
        }
        let token = fresh()?;
        let origin = Origin {
            kind: OriginKind::Terminal {
                tree: tree.to_owned(),
            },
            workspace: Some(workspace),
            lineage: Lineage::ROOT,
            has_chat_tab: false,
            spelling: Spelling::Bare,
        };
        live.push((token, Arc::new(origin)));
        Some(token)
    }

    /// Whom `presented`, as `Authorization: Bearer` carries it, stands for.
    #[must_use]
    pub fn resolve(&self, presented: &str) -> Option<Arc<Origin>> {
        let presented = Token::parse(presented)?;
        let live = self.live.read().unwrap_or_else(PoisonError::into_inner);
        let mut found = None;
        for (token, origin) in live.iter() {
            let same: Choice = token.bytes().ct_eq(presented.bytes());
            if bool::from(same) {
                found = Some(Arc::clone(origin));
            }
        }
        found
    }

    /// `session`'s Harness process ended: its token goes. Whether it had
    /// one.
    pub fn release_session(&self, session: SessionId) -> bool {
        self.release(|origin| origin.session() == Some(session))
    }

    /// `workspace` was archived or deleted: its terminals' token goes.
    /// Whether it had one.
    pub fn release_workspace(&self, workspace: WorkspaceId) -> bool {
        self.release(|origin| {
            matches!(origin.kind, OriginKind::Terminal { .. })
                && origin.workspace == Some(workspace)
        })
    }

    fn release(&self, gone: impl Fn(&Origin) -> bool) -> bool {
        let mut live = self.live.write().unwrap_or_else(PoisonError::into_inner);
        let before = live.len();
        live.retain(|(_, origin)| !gone(origin));
        live.len() != before
    }

    /// How many tokens are live.
    #[must_use]
    pub fn len(&self) -> usize {
        self.live
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Whether none is.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The live tokens minted in `workspace`, or every one for `None`: what
    /// `redactText` takes out.
    #[must_use]
    pub fn tokens(&self, workspace: Option<WorkspaceId>) -> Vec<Token> {
        self.live
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(_, origin)| workspace.is_none() || origin.workspace == workspace)
            .map(|(token, _)| *token)
            .collect()
    }
}

/// A token from the system's generator.
fn fresh() -> Option<Token> {
    let mut bytes = [0; 16];
    match getrandom::fill(&mut bytes) {
        Ok(()) => Some(Token::from_bytes(bytes)),
        Err(error) => {
            tracing::error!(%error, "the system gave no randomness for a control token");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::control::Lineage;
    use ensemblr_core::{HarnessId, SessionId, WorkspaceId};
    use ensemblr_policy::Spelling;

    use super::Registry;
    use crate::origin::{Origin, OriginKind};

    fn session(text: &str) -> SessionId {
        text.parse().unwrap()
    }

    fn workspace() -> WorkspaceId {
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d00".parse().unwrap()
    }

    fn origin(session: SessionId) -> Origin {
        Origin {
            kind: OriginKind::Session {
                session,
                harness: HarnessId::Fake,
            },
            workspace: Some(workspace()),
            lineage: Lineage::ROOT,
            has_chat_tab: true,
            spelling: Spelling::Mcp,
        }
    }

    #[test]
    fn a_minted_token_resolves_until_its_process_ends() {
        let registry = Registry::default();
        let own = session("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71");
        let token = registry.mint(origin(own)).unwrap();

        assert_eq!(
            registry.resolve(&token.hex()).map(|found| found.session()),
            Some(Some(own))
        );
        assert!(registry.resolve(&"0".repeat(32)).is_none());
        assert!(registry.resolve("not a token").is_none());

        assert!(registry.release_session(own));
        assert!(registry.resolve(&token.hex()).is_none());
        assert!(registry.is_empty());
    }

    #[test]
    fn a_new_process_replaces_its_sessions_token() {
        let registry = Registry::default();
        let own = session("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d71");
        let first = registry.mint(origin(own)).unwrap();
        let second = registry.mint(origin(own)).unwrap();

        assert_ne!(first, second);
        assert!(registry.resolve(&first.hex()).is_none());
        assert!(registry.resolve(&second.hex()).is_some());
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn a_workspaces_terminals_share_one_token_until_it_is_archived() {
        let registry = Registry::default();
        let tree = format!("ws:{}:run", workspace());
        let first = registry.terminal(workspace(), &tree).unwrap();
        let again = registry.terminal(workspace(), &tree).unwrap();

        assert_eq!(first, again);
        let found = registry.resolve(&first.hex()).unwrap();
        assert!(!found.has_chat_tab);
        assert_eq!(found.spelling, Spelling::Bare);
        assert_eq!(registry.tokens(Some(workspace())), [first]);

        assert!(registry.release_workspace(workspace()));
        assert!(registry.resolve(&first.hex()).is_none());
        assert_ne!(registry.terminal(workspace(), &tree), Some(first));
    }
}
