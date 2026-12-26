//! The Fleet's views (phase 19, part D6): the parts the Settings section is
//! made of, the dialog that removes a member and the one that chooses the
//! Machine automations run on (ADR 0276). The section itself is
//! `ui::settings::fleet`; "Add to My Fleet" sits on each Environment's card
//! in the Environments pane.

pub(crate) mod choose_machine;
pub(crate) mod parts;
pub(crate) mod remove;
