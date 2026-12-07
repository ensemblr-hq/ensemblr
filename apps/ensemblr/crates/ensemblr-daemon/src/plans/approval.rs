//! What Approve leaves for the turn that implements its plan: that turn's
//! prompt and the plan's path. The daemon reads it from memory as each turn
//! starts, and keeps a copy in `local_settings`, written in the decision's
//! own transaction, so a restart before that turn reached its Harness
//! keeps it, and a Move carries it with its Session.

use ensemblr_core::SessionId;
use ensemblr_core::message::PromptId;
use rusqlite::{Connection, Transaction};
use serde::{Deserialize, Serialize};

use crate::shared::Shared;
use crate::store::{self, StoreError};

/// The `local_settings` keys approvals are kept under, before the Session's
/// id.
const KEY: &str = "plan_approval/";

/// Each kept approval, and whether the prompt it is bound to still waits in
/// its Session's queue.
const KEPT: &str = "SELECT key, value, EXISTS (
     SELECT 1 FROM queued_messages AS queued
     WHERE queued.session = substr(kept.key, length(?1) + 1)
     AND CASE WHEN json_valid(queued.message) THEN json_extract(queued.message, '$.prompt_id') END
         = CASE WHEN json_valid(kept.value) THEN json_extract(kept.value, '$.prompt') END)
 FROM local_settings AS kept WHERE substr(kept.key, 1, length(?1)) = ?1";

/// An approved plan waiting for the turn that implements it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Approval {
    /// Approve's own prompt, which alone takes it; `None` when that turn
    /// couldn't start, so the Session's next prompt takes it.
    pub(crate) prompt: Option<PromptId>,
    /// The plan's file, relative to the Workspace's root worktree; the
    /// preamble names it as the Session reaches it.
    pub(crate) path: String,
}

impl Approval {
    /// Whether the turn of `prompt` takes it.
    pub(crate) fn for_prompt(&self, prompt: Option<PromptId>) -> bool {
        self.prompt.is_none() || self.prompt == prompt
    }
}

/// `session`'s key in `local_settings`.
fn key(session: SessionId) -> String {
    format!("{KEY}{session}")
}

/// Writes `approval` as `session`'s in `sql`, or clears it for `None`.
///
/// # Errors
///
/// What writing the row fails with.
pub(super) fn keep(
    sql: &Transaction<'_>,
    session: SessionId,
    approval: Option<&Approval>,
) -> Result<(), StoreError> {
    let value = approval
        .map(serde_json::to_string)
        .transpose()
        .map_err(|error| StoreError::Encode(error.to_string()))?;
    store::put_local_setting(sql, &key(session), value.as_deref())
}

/// Writes `approval` as `session`'s in its own transaction, or clears it
/// for `None`; a failure is logged, the copy in memory still serving.
pub(super) fn store(shared: &Shared, session: SessionId, approval: Option<&Approval>) {
    let kept = shared
        .state
        .store()
        .local(|sql| keep(sql, session, approval));
    if let Err(error) = kept {
        tracing::warn!(%session, %error, "couldn't keep a plan's approval");
    }
}

/// Every approval kept in the store, by Session. One bound to a prompt
/// that no longer waits in its Session's queue comes back unbound: the
/// daemon stopped before that prompt reached its Harness and nothing sends
/// it again, so the Session's next prompt takes the plan. A row that
/// doesn't read is left out and logged.
pub(super) fn load(shared: &Shared) -> Vec<(SessionId, Approval)> {
    let rows = shared.state.store().read(|sql| {
        let mut select = sql.prepare(KEPT)?;
        let rows = select
            .query_map([KEY], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    });
    let rows = rows.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read the plans' approvals");
        Vec::new()
    });
    rows.into_iter()
        .filter_map(|(key, value, queued)| {
            let session = key.strip_prefix(KEY)?.parse::<SessionId>().ok()?;
            let approval = parsed(session, &value)?;
            let prompt = approval.prompt.filter(|_| queued);
            Some((session, Approval { prompt, ..approval }))
        })
        .collect()
}

/// The approval `value` holds for `session`; `None`, logged, when it
/// doesn't read.
fn parsed(session: SessionId, value: &str) -> Option<Approval> {
    serde_json::from_str(value)
        .inspect_err(|error| tracing::warn!(%session, %error, "a plan's approval doesn't read"))
        .ok()
}

/// The approvals kept for `sessions` in `sql`, for a Move's package.
///
/// # Errors
///
/// What reading a row fails with.
pub(crate) fn of(
    sql: &Connection,
    sessions: &[SessionId],
) -> Result<Vec<(SessionId, Approval)>, StoreError> {
    let mut out = Vec::new();
    for &session in sessions {
        let approval =
            store::local_setting(sql, &key(session))?.and_then(|value| parsed(session, &value));
        out.extend(approval.map(|approval| (session, approval)));
    }
    Ok(out)
}

/// Replaces the approvals kept for `sessions` in `sql` with `approvals`,
/// any of another Session left out: a Move's arrival writes its package's,
/// its departure clears the source's.
///
/// # Errors
///
/// What writing a row fails with.
pub(crate) fn replace(
    sql: &Transaction<'_>,
    sessions: &[SessionId],
    approvals: &[(SessionId, Approval)],
) -> Result<(), StoreError> {
    for &session in sessions {
        let approval = approvals
            .iter()
            .find(|(owner, _)| *owner == session)
            .map(|(_, approval)| approval);
        keep(sql, session, approval)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::message::PromptId;
    use rusqlite::params;

    use super::{Approval, load, of, replace, store};
    use crate::control::ops::workspace::tests::fixture::Fixture;

    /// An approval of `.context/plans/p.md` bound to prompt `n`.
    fn bound(n: u128) -> Approval {
        Approval {
            prompt: Some(PromptId::from_uuid(uuid::Uuid::from_u128(n))),
            path: ".context/plans/p.md".to_owned(),
        }
    }

    #[tokio::test]
    async fn a_kept_approval_outlives_memory_until_it_is_spent() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(7));
        let unbound = Approval {
            prompt: None,
            ..bound(8)
        };

        store(shared, session, Some(&unbound));
        let kept = load(shared);
        store(shared, session, None);

        assert_eq!(kept, [(session, unbound)]);
        assert_eq!(load(shared), []);
    }

    #[tokio::test]
    async fn a_kept_approval_stays_bound_only_while_its_prompt_is_queued() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let queued = SessionId::from_uuid(uuid::Uuid::from_u128(7));
        let lost = SessionId::from_uuid(uuid::Uuid::from_u128(9));
        let prompt = bound(8).prompt.unwrap();
        shared
            .state
            .store()
            .local(|sql| {
                sql.execute(
                    "INSERT INTO queued_messages (session, position, text, parked, message) \
                     VALUES (?1, 0, 'go', 1, ?2)",
                    params![
                        queued.to_string(),
                        serde_json::json!({ "text": "go", "prompt_id": prompt }).to_string()
                    ],
                )?;
                Ok(())
            })
            .unwrap();

        store(shared, queued, Some(&bound(8)));
        store(shared, lost, Some(&bound(8)));
        let mut kept = load(shared);
        kept.sort_by_key(|(session, _)| *session);

        let unbound = Approval {
            prompt: None,
            ..bound(8)
        };
        assert_eq!(kept, [(queued, bound(8)), (lost, unbound)]);
    }

    #[tokio::test]
    async fn a_move_carries_the_approvals_of_its_sessions_alone() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let moving = SessionId::from_uuid(uuid::Uuid::from_u128(7));
        let staying = SessionId::from_uuid(uuid::Uuid::from_u128(9));
        store(shared, moving, Some(&bound(8)));
        store(shared, staying, Some(&bound(10)));

        let packed = shared.state.store().read(|sql| of(sql, &[moving])).unwrap();
        shared
            .state
            .store()
            .local(|sql| replace(sql, &[moving], &[]))
            .unwrap();
        let left = load(shared);
        shared
            .state
            .store()
            .local(|sql| replace(sql, &[moving], &packed))
            .unwrap();

        assert_eq!(packed, [(moving, bound(8))]);
        assert_eq!(
            left.iter().map(|(session, _)| *session).collect::<Vec<_>>(),
            [staying]
        );
        assert_eq!(load(shared).len(), 2);
    }

    #[test]
    fn an_approval_goes_with_its_own_prompt_or_any_once_unbound() {
        let own = PromptId::from_uuid(uuid::Uuid::from_u128(1));
        let other = PromptId::from_uuid(uuid::Uuid::from_u128(2));
        let bound = Approval {
            prompt: Some(own),
            path: ".context/plans/p.md".to_owned(),
        };
        let unbound = Approval {
            prompt: None,
            ..bound.clone()
        };

        assert!(bound.for_prompt(Some(own)));
        assert!(!bound.for_prompt(Some(other)));
        assert!(!bound.for_prompt(None));
        assert!(unbound.for_prompt(Some(other)) && unbound.for_prompt(None));
        let read: Approval = serde_json::from_str(&serde_json::to_string(&bound).unwrap()).unwrap();
        assert_eq!(read, bound);
    }
}
