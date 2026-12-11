//! GitHub's side of the pull request monitor: the `gh` commands and the
//! parsing of their JSON (ADR 0239). The monitor above is forge-neutral.

pub(super) mod fetch;
pub(super) mod parse;
pub(super) mod probe;
