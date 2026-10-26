//! The one decision (phase 12's §3.6, ADR 0111; Builder B): `decide` folds
//! the table's row, the [`Audience`] and, at dispatch, the [`Moment`] into
//! one [`Verdict`], and `listed` cuts `tools/list` from the same answer, so
//! the list and the refusal can't disagree. The order is the plan's: a
//! retired origin, the Concierge-only and withheld sets, role and depth,
//! the chat tab, delegation, the flags, then Plan Mode
//! (`ensemblr_policy::control::plan_denial`), AFK (`afk_denial`), the
//! Permission mode by the gate, and the always-confirm overlays.
//!
//! Step 0 fails closed: everything is refused and nothing is listed.

use crate::audience::{Audience, AudienceKind, Features, Moment, OpFacts, Verdict};
use crate::envelope::{Code, Envelope};
use crate::op::Op;
use crate::origin::Origin;

/// `op` for `audience`: with no `moment`, only the static axes (what the
/// list shows); with one, everything dispatch acts on.
#[must_use]
pub fn decide(audience: &Audience, moment: Option<&Moment>, op: Op, facts: &OpFacts) -> Verdict {
    let _ = (audience, moment, op, facts);
    Verdict::Refuse(Envelope::new(
        Code::Internal,
        "The control layer's policy isn't built in this version.",
    ))
}

/// Whether `tools/list` shows `op` to `audience`: [`decide`] with no
/// moment allows it, it is an MCP tool, and it isn't withheld as unusable
/// (`sub*`).
#[must_use]
pub fn listed(audience: &Audience, op: Op) -> bool {
    let _ = (audience, op);
    false
}

/// `origin`'s audience, with `features` as they are now.
#[must_use]
pub fn audience(origin: &Origin, features: Features) -> Audience {
    let _ = origin;
    Audience {
        kind: AudienceKind::Leaf,
        has_chat_tab: false,
        delegation: ensemblr_core::control::Delegation::Ensemblr,
        review: false,
        features,
        retired: false,
    }
}
