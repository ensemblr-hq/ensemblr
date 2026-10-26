//! What the model reads (phase 12's §6; Builder C): each tool's
//! description and the MCP `instructions` (the role playbook), written
//! fresh and rendered with the caller's spelling, so a note names the tool
//! the caller holds. Step 0: the op's name, and no playbook.

use ensemblr_policy::Spelling;

use crate::audience::Audience;
use crate::op::Op;

/// `op`'s description for a caller who spells the tools `spelling`.
#[must_use]
pub fn description(op: Op, spelling: Spelling) -> String {
    let _ = spelling;
    op.name().to_owned()
}

/// The playbook `audience` gets at `initialize` and at open.
#[must_use]
pub fn instructions(audience: &Audience, spelling: Spelling) -> String {
    let _ = (audience, spelling);
    String::new()
}
