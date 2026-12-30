//! The origins' registry (phase 12's §3.5; Builder A): mints a token per
//! Harness process and per Workspace's terminals, resolves a request's
//! bearer token to its [`crate::origin::Origin`], and releases them when
//! the process exits or the Workspace is archived. In memory only.
//!
//! Phase 13 (ADRs 0124 and 0126) adds the Concierge Bridge's: one Bridge token per
//! daemon run, for `control.json`, and a Concierge Task token per Concierge
//! Task, minted, renewed and released through the Bridge, at most
//! [`LIVE_TOKENS_MAX`] live. Task tokens and their exact one-use settings
//! permits expire after 120 seconds.
//!
//! A token is 128 bits from the operating system's generator. Resolving
//! compares the presented token with every live one in constant time and
//! never stops early, so how long it takes says nothing about how close a
//! guess came.

use std::fmt;
use std::pin::pin;
use std::sync::{Arc, PoisonError, RwLock, RwLockWriteGuard};
use std::time::Duration;

use ensemblr_bridge::ops::{CONCIERGE_LEASE_MS, LIVE_TOKENS_MAX, SETTINGS_PERMIT_MS};
use ensemblr_core::control::Lineage;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId, SessionId, WorkspaceId};
use ensemblr_policy::Spelling;
use subtle::{Choice, ConstantTimeEq};
use tokio::sync::Notify;
use tokio::time::Instant;

use crate::args::workspace::UpdateAppSettings;
use crate::audience::MemoryUse;
use crate::origin::{LeaseId, Origin, OriginKind, Token};

/// Every live token and whom it stands for.
#[derive(Debug, Default)]
pub struct Registry {
    inner: RwLock<Inner>,
    /// Wakes whoever watches a Concierge lease: one was released or replaced.
    revoked: Notify,
}

#[derive(Debug, Default)]
struct Inner {
    live: Vec<Entry>,
    /// At most one settings permit per live Concierge lease.
    permits: Vec<Permit>,
}

#[derive(Debug)]
struct Entry {
    token: Token,
    origin: Arc<Origin>,
    /// Concierge Task tokens expire; every other origin lives until its
    /// existing lifecycle hook releases it.
    expires: Option<Instant>,
}

struct Permit {
    lease: LeaseId,
    input: UpdateAppSettings,
    expires: Instant,
}

impl fmt::Debug for Permit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Permit { lease: …, input: …, expires: … }")
    }
}

impl Registry {
    /// A fresh token for `origin`. A Session's earlier token goes: one
    /// process holds one. `None` when the system has no randomness to give.
    pub fn mint(&self, origin: Origin) -> Option<Token> {
        let token = fresh()?;
        let session = origin.session();
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        if let Some(session) = session {
            inner
                .live
                .retain(|entry| entry.origin.session() != Some(session));
        }
        inner.live.push(Entry {
            token,
            origin: Arc::new(origin),
            expires: None,
        });
        Some(token)
    }

    /// What the Harness process of `session` may do with the shared memory:
    /// [`MemoryUse::Off`] for one that holds no token.
    #[must_use]
    pub fn memory_use(&self, session: SessionId) -> MemoryUse {
        let inner = self.inner.read().unwrap_or_else(PoisonError::into_inner);
        inner
            .live
            .iter()
            .find(|entry| entry.origin.session() == Some(session))
            .map_or(MemoryUse::Off, |entry| entry.origin.memory)
    }

    /// The token of `workspace`'s terminals in this daemon run, whose root
    /// tree is `tree` (`ws:<workspaceId>:<runId>`), minted the first time
    /// it is asked for.
    pub fn terminal(&self, workspace: WorkspaceId, tree: &str) -> Option<Token> {
        self.standing(
            Some(workspace),
            OriginKind::Terminal {
                tree: tree.to_owned(),
            },
        )
    }

    /// The Bridge token of this daemon run, minted the first time it is
    /// asked for: the one `control.json` holds.
    pub fn bridge(&self) -> Option<Token> {
        self.standing(None, OriginKind::Bridge)
    }

    /// Returns the live token of the origin of `kind`, minting one that never
    /// expires when there is none: a chatless root in `workspace`, spelled
    /// bare. `None` when no token could be made.
    fn standing(&self, workspace: Option<WorkspaceId>, kind: OriginKind) -> Option<Token> {
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        if let Some(entry) = inner.live.iter().find(|entry| entry.origin.kind == kind) {
            return Some(entry.token);
        }
        let token = fresh()?;
        let origin = Origin {
            memory: MemoryUse::Off,
            kind,
            workspace,
            lineage: Lineage::ROOT,
            has_chat_tab: false,
            spelling: Spelling::Bare,
        };
        inner.live.push(Entry {
            token,
            origin: Arc::new(origin),
            expires: None,
        });
        Some(token)
    }

    /// A Concierge Task token for `task`'s Harness process, which drives
    /// Ensemblr as the Concierge for 120 seconds, reaching only `projects`;
    /// the Task's earlier token and permit go, so it holds one lease.
    ///
    /// # Errors
    ///
    /// [`Refused::Full`] when [`LIVE_TOKENS_MAX`] other Tasks hold one, or
    /// [`Refused::NoRandomness`].
    pub fn mint_concierge(
        &self,
        task: &str,
        title: &str,
        projects: Vec<ProjectId>,
    ) -> Result<Token, Refused> {
        let held = |origin: &Origin| matches!(&origin.kind, OriginKind::Concierge { task: own, .. } if own == task);
        let token = fresh().ok_or(Refused::NoRandomness)?;
        let lease = LeaseId::for_token(token);
        let now = Instant::now();
        let mut inner = self.lock();
        prune(&mut inner, now);
        let mut replaced = None;
        inner.live.retain(|entry| {
            if held(&entry.origin) {
                replaced = concierge_lease(&entry.origin);
                false
            } else {
                true
            }
        });
        if let Some(replaced) = replaced {
            inner.permits.retain(|permit| permit.lease != replaced);
            self.revoked.notify_waiters();
        }
        let concierges = inner
            .live
            .iter()
            .filter(|entry| matches!(entry.origin.kind, OriginKind::Concierge { .. }))
            .count();
        if concierges >= LIVE_TOKENS_MAX {
            return Err(Refused::Full);
        }
        let origin = Origin {
            memory: MemoryUse::Off,
            kind: OriginKind::Concierge {
                task: task.to_owned(),
                title: title.to_owned(),
                lease,
                projects,
            },
            workspace: None,
            lineage: Lineage::ROOT,
            has_chat_tab: false,
            spelling: Spelling::Mcp,
        };
        inner.live.push(Entry {
            token,
            origin: Arc::new(origin),
            expires: Some(now + Duration::from_millis(CONCIERGE_LEASE_MS)),
        });
        Ok(token)
    }

    /// A token for one automation run, minted when the run's process
    /// starts and passed to it through `ENSEMBLR_CONTROL_TOKEN`. It reaches
    /// only `project`, never expires on its own, and goes with
    /// [`Self::release_automation`] when the run ends, times out or is
    /// cancelled, or with the daemon (ADR 0251). A run holds one token: a
    /// second mint for the same `run` replaces the first.
    ///
    /// `None` when the system has no randomness to give.
    pub fn mint_automation(
        &self,
        project: ProjectId,
        automation: AutomationName,
        run: AutomationRunId,
    ) -> Option<Token> {
        let token = fresh()?;
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        inner
            .live
            .retain(|entry| entry.origin.automation() != Some(run));
        inner.live.push(Entry {
            token,
            origin: Arc::new(Origin::for_automation(project, automation, run)),
            expires: None,
        });
        Some(token)
    }

    /// `run` ended: its token goes. Whether it had one.
    pub fn release_automation(&self, run: AutomationRunId) -> bool {
        self.release(|origin| origin.automation() == Some(run))
    }

    /// The Concierge Task token `presented` goes, if it is a live one.
    /// Whether it was.
    pub fn release_concierge(&self, presented: &str) -> bool {
        let Some(presented) = Token::parse(presented) else {
            return false;
        };
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        let mut released = None;
        inner.live.retain(|entry| {
            let same: Choice = entry.token.bytes().ct_eq(presented.bytes());
            if bool::from(same)
                && let Some(lease) = concierge_lease(&entry.origin)
            {
                released = Some(lease);
                false
            } else {
                true
            }
        });
        if let Some(released) = released {
            inner.permits.retain(|permit| permit.lease != released);
            self.revoked.notify_waiters();
            true
        } else {
            false
        }
    }

    /// Whether the Concierge Task token behind `lease` is still live.
    #[must_use]
    pub fn holds(&self, lease: LeaseId) -> bool {
        self.expiry(lease).is_some()
    }

    /// Resolves once the Concierge Task token behind `lease` is released,
    /// replaced or runs out; a renewal moves that moment.
    pub async fn lease_ended(&self, lease: LeaseId) {
        loop {
            let mut revoked = pin!(self.revoked.notified());
            revoked.as_mut().enable();
            let Some(expires) = self.expiry(lease) else {
                return;
            };
            tokio::select! {
                () = revoked => {}
                () = tokio::time::sleep_until(expires) => {}
            }
        }
    }

    /// When the lease `lease` runs out, or `None` once its token is no longer
    /// live.
    fn expiry(&self, lease: LeaseId) -> Option<Instant> {
        let now = Instant::now();
        let inner = self.inner.read().unwrap_or_else(PoisonError::into_inner);
        inner
            .live
            .iter()
            .find(|entry| concierge_lease(&entry.origin) == Some(lease))
            .and_then(|entry| entry.expires)
            .filter(|expires| *expires > now)
    }

    /// Starts a live Concierge Task token's 120-second lease again.
    /// Whether it was live and was renewed.
    pub fn renew_concierge(&self, presented: &str) -> bool {
        let Some(presented) = Token::parse(presented) else {
            return false;
        };
        let now = Instant::now();
        let mut inner = self.lock();
        prune(&mut inner, now);
        let mut renewed = false;
        for entry in &mut inner.live {
            let same: Choice = entry.token.bytes().ct_eq(presented.bytes());
            if bool::from(same) && concierge_lease(&entry.origin).is_some() {
                entry.expires = Some(now + Duration::from_millis(CONCIERGE_LEASE_MS));
                renewed = true;
            }
        }
        renewed
    }

    /// Adds one 120-second, one-use permit for the exact parsed settings
    /// `input`, bound to the live Concierge Task token `presented`.
    pub fn permit_concierge_settings(&self, presented: &str, input: UpdateAppSettings) -> bool {
        let Some(presented) = Token::parse(presented) else {
            return false;
        };
        let now = Instant::now();
        let mut inner = self.lock();
        prune(&mut inner, now);
        let mut lease = None;
        for entry in &inner.live {
            let same: Choice = entry.token.bytes().ct_eq(presented.bytes());
            if bool::from(same) {
                lease = concierge_lease(&entry.origin);
            }
        }
        let Some(lease) = lease else { return false };
        // One pending permit per lease keeps the set bounded by the live
        // Concierge token cap and makes a later approval supersede stale
        // intent from the same Task process.
        inner.permits.retain(|permit| permit.lease != lease);
        inner.permits.push(Permit {
            lease,
            input,
            expires: now + Duration::from_millis(SETTINGS_PERMIT_MS),
        });
        true
    }

    /// Consumes the exact parsed settings permit for `origin` once. A
    /// released, replaced or expired lease cannot consume one.
    pub fn consume_concierge_settings(&self, origin: &Origin, input: &UpdateAppSettings) -> bool {
        let Some(lease) = concierge_lease(origin) else {
            return false;
        };
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        let live = inner
            .live
            .iter()
            .any(|entry| concierge_lease(&entry.origin) == Some(lease));
        if !live {
            return false;
        }
        let at = inner
            .permits
            .iter()
            .position(|permit| permit.lease == lease && permit.input == *input);
        at.is_some_and(|at| {
            inner.permits.remove(at);
            true
        })
    }

    /// Whom `presented`, as `Authorization: Bearer` carries it, stands for.
    #[must_use]
    pub fn resolve(&self, presented: &str) -> Option<Arc<Origin>> {
        let presented = Token::parse(presented)?;
        // Every request resolves; a read lock lets them do it at once, and
        // the writers prune what has expired.
        let inner = self.inner.read().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let mut found = None;
        for entry in &inner.live {
            let same: Choice = entry.token.bytes().ct_eq(presented.bytes());
            if bool::from(same) && entry.expires.is_none_or(|expires| expires > now) {
                found = Some(Arc::clone(&entry.origin));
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
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        let before = inner.live.len();
        inner.live.retain(|entry| !gone(&entry.origin));
        inner.live.len() != before
    }

    /// How many tokens are live.
    #[must_use]
    pub fn len(&self) -> usize {
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        inner.live.len()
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
        let mut inner = self.lock();
        prune(&mut inner, Instant::now());
        inner
            .live
            .iter()
            .filter(|entry| workspace.is_none() || entry.origin.workspace == workspace)
            .map(|entry| entry.token)
            .collect()
    }

    fn lock(&self) -> RwLockWriteGuard<'_, Inner> {
        self.inner.write().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The lease `origin` holds, if it is a Concierge Task token: `None` for
/// every other kind of origin.
fn concierge_lease(origin: &Origin) -> Option<LeaseId> {
    match origin.kind {
        OriginKind::Concierge { lease, .. } => Some(lease),
        OriginKind::Session { .. }
        | OriginKind::Terminal { .. }
        | OriginKind::Bridge
        | OriginKind::Automation { .. } => None,
    }
}

fn prune(inner: &mut Inner, now: Instant) {
    let Inner { live, permits } = inner;
    live.retain(|entry| entry.expires.is_none_or(|expires| expires > now));
    permits.retain(|permit| {
        permit.expires > now
            && live
                .iter()
                .any(|entry| concierge_lease(&entry.origin) == Some(permit.lease))
    });
}

/// Why a Concierge Task token wasn't minted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// [`LIVE_TOKENS_MAX`] Concierge Task tokens are live: `denied-quota`.
    Full,
    /// The system gave no randomness: `internal`.
    NoRandomness,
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
    use std::time::Duration;

    use serde_json::json;

    use ensemblr_core::control::Lineage;
    use ensemblr_core::{
        AutomationName, AutomationRunId, HarnessId, ProjectId, SessionId, WorkspaceId,
    };
    use ensemblr_policy::Spelling;

    use ensemblr_bridge::ops::LIVE_TOKENS_MAX;

    use super::{Refused, Registry};
    use crate::Op;
    use crate::args::workspace::{Args as WorkspaceArgs, UpdateAppSettings};
    use crate::args::{OpArgs, parse};
    use crate::origin::{Origin, OriginKind};

    fn session(text: &str) -> SessionId {
        text.parse().unwrap()
    }

    fn workspace() -> WorkspaceId {
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d00".parse().unwrap()
    }

    fn origin(session: SessionId) -> Origin {
        Origin {
            memory: crate::audience::MemoryUse::Off,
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

    fn settings(value: serde_json::Value) -> UpdateAppSettings {
        let OpArgs::Workspace(WorkspaceArgs::UpdateAppSettings(settings)) =
            parse(Op::UpdateAppSettings, value).unwrap()
        else {
            panic!("settings arguments");
        };
        *settings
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
    fn the_bridge_has_one_token_a_run_and_mints_one_per_concierge_task() {
        let registry = Registry::default();
        let bridge = registry.bridge().unwrap();
        assert_eq!(registry.bridge(), Some(bridge));
        assert_eq!(
            registry
                .resolve(&bridge.hex())
                .map(|found| found.kind.clone()),
            Some(OriginKind::Bridge)
        );

        let first = registry
            .mint_concierge("task-1", "Plan", Vec::new())
            .unwrap();
        let linked: Vec<ProjectId> = ["0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70"]
            .iter()
            .filter_map(|id| id.parse().ok())
            .collect();
        let second = registry
            .mint_concierge("task-1", "Plan", linked.clone())
            .unwrap();
        assert!(registry.resolve(&first.hex()).is_none(), "replaced");
        let found = registry.resolve(&second.hex()).unwrap();
        assert_eq!(found.linked(), Some(linked.as_slice()), "the token's scope");
        assert!(matches!(
            found.kind,
            OriginKind::Concierge {
                ref task,
                ref title,
                ..
            } if task == "task-1" && title == "Plan"
        ));
        assert_eq!(found.workspace, None);

        assert!(!registry.release_concierge(&bridge.hex()), "not a Task's");
        assert!(registry.release_concierge(&second.hex()));
        assert!(!registry.release_concierge(&second.hex()));
        assert!(!registry.release_concierge("not a token"));
        assert!(registry.resolve(&second.hex()).is_none());
        assert!(registry.resolve(&bridge.hex()).is_some());
    }

    #[test]
    fn the_sixty_fifth_live_concierge_task_token_is_refused() {
        let registry = Registry::default();
        for task in 0..LIVE_TOKENS_MAX {
            assert!(
                registry
                    .mint_concierge(&format!("t{task}"), "x", Vec::new())
                    .is_ok()
            );
        }
        assert_eq!(
            registry.mint_concierge("one-more", "x", Vec::new()),
            Err(Refused::Full)
        );
        assert!(
            registry.mint_concierge("t0", "again", Vec::new()).is_ok(),
            "replaces its own"
        );
        assert!(registry.terminal(workspace(), "ws:run").is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn a_concierge_task_token_expires_unless_the_bridge_renews_it() {
        let registry = Registry::default();
        let token = registry
            .mint_concierge("task-1", "Plan", Vec::new())
            .unwrap();

        tokio::time::advance(Duration::from_secs(119)).await;
        assert!(registry.resolve(&token.hex()).is_some());
        assert!(registry.renew_concierge(&token.hex()));
        tokio::time::advance(Duration::from_secs(119)).await;
        assert!(registry.resolve(&token.hex()).is_some());
        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(registry.resolve(&token.hex()).is_none());
        assert!(!registry.renew_concierge(&token.hex()));
        assert_eq!(registry.len(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn expired_concierge_tokens_do_not_hold_the_live_quota() {
        let registry = Registry::default();
        for task in 0..LIVE_TOKENS_MAX {
            registry
                .mint_concierge(&format!("t{task}"), "x", Vec::new())
                .unwrap();
        }
        tokio::time::advance(Duration::from_secs(121)).await;
        assert_eq!(registry.len(), 0);
        assert!(registry.mint_concierge("next", "x", Vec::new()).is_ok());
    }

    #[tokio::test(start_paused = true)]
    async fn a_settings_permit_matches_once_and_expires() {
        let registry = Registry::default();
        let token = registry
            .mint_concierge("task-1", "Plan", Vec::new())
            .unwrap();
        let origin = registry.resolve(&token.hex()).unwrap();
        let approved = settings(json!({"general": {"desktopNotifications": false}}));
        let other = settings(json!({"general": {"desktopNotifications": true}}));

        assert!(registry.permit_concierge_settings(&token.hex(), approved.clone()));
        assert!(!registry.consume_concierge_settings(&origin, &other));
        assert!(registry.consume_concierge_settings(&origin, &approved));
        assert!(!registry.consume_concierge_settings(&origin, &approved));

        assert!(registry.permit_concierge_settings(&token.hex(), approved.clone()));
        tokio::time::advance(Duration::from_secs(60)).await;
        assert!(registry.renew_concierge(&token.hex()));
        tokio::time::advance(Duration::from_secs(61)).await;
        assert!(!registry.consume_concierge_settings(&origin, &approved));
    }

    #[test]
    fn a_settings_permit_never_debug_prints_its_approved_input() {
        let registry = Registry::default();
        let token = registry
            .mint_concierge("task-1", "Plan", Vec::new())
            .unwrap();
        let marker = "TOP-SECRET-APPROVED-VALUE";
        let approved = settings(json!({"git": {"branchPrefixCustom": marker}}));

        assert!(registry.permit_concierge_settings(&token.hex(), approved));
        let debug = format!("{registry:?}");
        assert!(!debug.contains(marker), "approved input leaked: {debug}");
        assert!(debug.contains("input: …"), "permit redaction is visible");
    }

    #[tokio::test(start_paused = true)]
    async fn replacement_and_release_drop_a_task_tokens_settings_permit() {
        let registry = Registry::default();
        let input = settings(json!({"general": {"desktopNotifications": false}}));
        let first = registry
            .mint_concierge("task-1", "Plan", Vec::new())
            .unwrap();
        let old_origin = registry.resolve(&first.hex()).unwrap();
        assert!(registry.permit_concierge_settings(&first.hex(), input.clone()));

        let second = registry
            .mint_concierge("task-1", "Again", Vec::new())
            .unwrap();
        let new_origin = registry.resolve(&second.hex()).unwrap();
        assert!(!registry.consume_concierge_settings(&old_origin, &input));
        assert!(!registry.consume_concierge_settings(&new_origin, &input));
        assert!(registry.permit_concierge_settings(&second.hex(), input.clone()));
        assert!(registry.release_concierge(&second.hex()));
        assert!(!registry.consume_concierge_settings(&new_origin, &input));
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

    /// A Project, a name and two runs for the automation tests.
    fn automation_ids() -> (ProjectId, AutomationName, AutomationRunId, AutomationRunId) {
        (
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01".parse().unwrap(),
            AutomationName::new("factory-dispatch").unwrap(),
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d02".parse().unwrap(),
            "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d03".parse().unwrap(),
        )
    }

    #[test]
    fn an_automation_runs_token_resolves_to_its_project_until_the_run_ends() {
        let registry = Registry::default();
        let (project, name, run, other) = automation_ids();
        let token = registry.mint_automation(project, name, run).unwrap();
        let second = registry.mint_automation(project, name, other).unwrap();

        let origin = registry.resolve(&token.hex()).unwrap();
        assert_eq!(origin.linked(), Some(&[project][..]));
        assert_eq!(origin.automation(), Some(run));
        assert_eq!(origin.workspace, None);
        assert_eq!(
            origin
                .lineage
                .automation
                .map(|by| (by.project, by.automation, by.run)),
            Some((project, name, run))
        );
        assert_eq!(registry.len(), 2);

        assert!(registry.release_automation(run));
        assert!(
            registry.resolve(&token.hex()).is_none(),
            "a token is refused after its run ends"
        );
        assert!(
            registry.resolve(&second.hex()).is_some(),
            "another run's token stays"
        );
        assert!(
            !registry.release_automation(run),
            "a second release finds nothing"
        );
    }

    #[test]
    fn minting_again_for_the_same_run_replaces_its_token() {
        let registry = Registry::default();
        let (project, name, run, _) = automation_ids();
        let first = registry.mint_automation(project, name, run).unwrap();
        let again = registry.mint_automation(project, name, run).unwrap();
        assert!(registry.resolve(&first.hex()).is_none());
        assert!(registry.resolve(&again.hex()).is_some());
        assert_eq!(registry.len(), 1);
    }
}
