//! What Approve leaves for the turn that implements its plan: that turn's
//! prompt and the plan's path. The daemon reads it from memory as each turn
//! starts, and keeps a copy in `local_settings`, written in the decision's
//! own transaction, so a restart before that turn reached its Harness
//! keeps it.

use ensemblr_core::SessionId;
use ensemblr_core::message::PromptId;
use rusqlite::Transaction;
use serde::{Deserialize, Serialize};

use crate::shared::Shared;
use crate::store::{self, StoreError};

/// The `local_settings` keys approvals are kept under, before the Session's
/// id.
const KEY: &str = "plan_approval/";

/// An approved plan waiting for the turn that implements it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Approval {
    /// Approve's own prompt, which alone takes it; `None` when that turn
    /// couldn't start, so the Session's next prompt takes it.
    pub(crate) prompt: Option<PromptId>,
    /// The plan's file, as the Session reaches it.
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

/// Every approval kept in the store, by Session. A row that doesn't read is
/// left out and logged.
pub(super) fn load(shared: &Shared) -> Vec<(SessionId, Approval)> {
    let rows = shared.state.store().read(|sql| {
        let mut select =
            sql.prepare("SELECT key, value FROM local_settings WHERE key LIKE ?1 || '%'")?;
        let rows = select
            .query_map([KEY], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    });
    let rows = rows.unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read the plans' approvals");
        Vec::new()
    });
    rows.into_iter()
        .filter_map(|(key, value)| {
            let session = key.strip_prefix(KEY)?.parse::<SessionId>().ok()?;
            match serde_json::from_str::<Approval>(&value) {
                Ok(approval) => Some((session, approval)),
                Err(error) => {
                    tracing::warn!(%session, %error, "a plan's approval doesn't read");
                    None
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::SessionId;
    use ensemblr_core::message::PromptId;

    use super::{Approval, load, store};
    use crate::control::ops::workspace::tests::fixture::Fixture;

    #[tokio::test]
    async fn a_kept_approval_outlives_memory_until_it_is_spent() {
        let fixture = Fixture::new().await;
        let shared = &fixture.shared;
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(7));
        let approval = Approval {
            prompt: Some(PromptId::from_uuid(uuid::Uuid::from_u128(8))),
            path: ".context/plans/p.md".to_owned(),
        };

        store(shared, session, Some(&approval));
        let kept = load(shared);
        store(shared, session, None);

        assert_eq!(kept, [(session, approval)]);
        assert_eq!(load(shared), []);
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
