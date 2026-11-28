//! A sub-agent's chat tab: the read-only strip in its composer's place,
//! and why the composer's commands don't run there.

use ensemblr_lang::Msg;

use crate::strings::msg;

/// The strip's button.
pub(crate) const PROMOTE: Msg = msg("chat-sub-agent-promote");

/// Its tooltip.
pub(crate) const PROMOTE_TOOLTIP: Msg = msg("chat-sub-agent-promote-tooltip");

/// Between the model and the context gauge.
pub(crate) const BETWEEN: &str = "·";

/// Why a composer command doesn't run on a sub-agent's tab.
pub(crate) const NO_COMPOSER: Msg = msg("chat-sub-agent-no-composer");
