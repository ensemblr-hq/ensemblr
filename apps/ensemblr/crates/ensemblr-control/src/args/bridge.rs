//! The arguments of the Ensemblr Bridge's operations (phase 13, Builder A;
//! ADR 0124, amended by ADR 0126). The structs are `ensemblr_bridge`'s, so Ensemblr parses
//! exactly what Concierge sends, and [`Args::check`] calls their own
//! checks.

pub use ensemblr_bridge::ops::{
    ApproveConciergeSettings, ListConciergeProjects, ListSharedMemories, MintConciergeToken,
    ReleaseConciergeToken, RenewConciergeToken, TakeConciergeMessages,
};

pub use ensemblr_bridge::updates::ExchangeUpdates;

use super::invalid;
use crate::envelope::Envelope;

/// The Bridge's arguments, by op.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// `mintConciergeToken`.
    MintConciergeToken(MintConciergeToken),
    /// `releaseConciergeToken`.
    ReleaseConciergeToken(ReleaseConciergeToken),
    /// `takeConciergeMessages`.
    TakeConciergeMessages(TakeConciergeMessages),
    /// `approveConciergeSettings`.
    ApproveConciergeSettings(ApproveConciergeSettings),
    /// `renewConciergeToken`.
    RenewConciergeToken(RenewConciergeToken),
    /// `exchangeUpdates`.
    ExchangeUpdates(ExchangeUpdates),
    /// `listConciergeProjects`.
    ListConciergeProjects(ListConciergeProjects),
    /// `listSharedMemories`.
    ListSharedMemories(ListSharedMemories),
}

impl Args {
    /// The limits the wire sets: a Task id and a fitted title, a token's
    /// spelling, a wait and the acknowledgements' size.
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule.
    pub fn check(&self) -> Result<(), Envelope> {
        let checked = match self {
            Self::MintConciergeToken(args) => args.check(),
            Self::ReleaseConciergeToken(args) => args.check(),
            Self::TakeConciergeMessages(args) => args.check(),
            Self::ApproveConciergeSettings(args) => args.check(),
            Self::RenewConciergeToken(args) => args.check(),
            Self::ExchangeUpdates(args) => args.check(),
            Self::ListConciergeProjects(_) | Self::ListSharedMemories(_) => Ok(()),
        };
        checked.map_err(invalid)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::args::{OpArgs, parse};
    use crate::envelope::Code;
    use crate::op::Op;

    fn refused(op: Op, args: serde_json::Value) -> Option<Code> {
        parse(op, args).err().map(|envelope| envelope.code)
    }

    #[test]
    fn the_bridges_arguments_are_the_wires_and_strict() {
        let minted = parse(
            Op::MintConciergeToken,
            json!({"task": "t-1", "title": "Plan", "projects": ["p-1"]}),
        );
        assert!(matches!(minted, Ok(OpArgs::Bridge(_))), "{minted:?}");
        assert_eq!(
            refused(
                Op::MintConciergeToken,
                json!({"task": "t-1", "title": "Plan", "projects": []})
            ),
            Some(Code::InvalidArgs)
        );
        assert!(parse(Op::ListConciergeProjects, json!({})).is_ok());
        assert_eq!(
            refused(Op::ListConciergeProjects, json!({"all": true})),
            Some(Code::InvalidArgs)
        );
        assert_eq!(
            refused(
                Op::MintConciergeToken,
                json!({"task": "t 1", "title": "x", "projects": ["p"]})
            ),
            Some(Code::InvalidArgs)
        );
        assert_eq!(
            refused(
                Op::MintConciergeToken,
                json!({"task": "t", "title": " x", "projects": ["p"]})
            ),
            Some(Code::InvalidArgs)
        );
        assert_eq!(
            refused(Op::ReleaseConciergeToken, json!({"token": "short"})),
            Some(Code::InvalidArgs)
        );
        assert!(parse(Op::TakeConciergeMessages, json!({})).is_ok());
        assert_eq!(
            refused(Op::TakeConciergeMessages, json!({"waitMs": 61_000})),
            Some(Code::InvalidArgs)
        );
        assert_eq!(
            refused(Op::TakeConciergeMessages, json!({"since": 1})),
            Some(Code::InvalidArgs)
        );
        assert!(
            parse(
                Op::ApproveConciergeSettings,
                json!({"token": "0123456789abcdef0123456789abcdef", "input": {}})
            )
            .is_ok()
        );
        assert_eq!(
            refused(
                Op::ApproveConciergeSettings,
                json!({"token": "0123456789abcdef0123456789abcdef", "input": null})
            ),
            Some(Code::InvalidArgs)
        );
        assert!(
            parse(
                Op::RenewConciergeToken,
                json!({"token": "0123456789abcdef0123456789abcdef"})
            )
            .is_ok()
        );
    }
}
