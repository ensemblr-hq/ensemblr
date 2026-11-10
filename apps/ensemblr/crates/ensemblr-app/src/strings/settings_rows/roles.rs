//! Settings' Roles, in Models → Delegation.

use crate::model::settings::roles::Role;

/// A role's name.
pub(crate) const fn name(role: Role) -> &'static str {
    match role {
        Role::Sage => "Sage",
        Role::Coder => "Coder",
        Role::Builder => "Builder",
        Role::Grunt => "Grunt",
        Role::Explorer => "Explorer",
    }
}

/// What a role is for, under its name.
pub(crate) const fn line(role: Role) -> &'static str {
    match role {
        Role::Sage => "Frames a decision and what is uncertain about it.",
        Role::Coder => "Takes an uncertain implementation and proposes the smallest safe change.",
        Role::Builder => "Carries a settled implementation through to working code.",
        Role::Grunt => "Follows a fully specified brief.",
        Role::Explorer => "Reads only, and returns a plan someone can act on.",
    }
}

/// The picker that gives a role one more model.
pub(crate) const ADD: &str = "Add model";
/// The picker with every listed model already in the role.
pub(crate) const ALL_ADDED: &str = "Every model the Harnesses list has this role.";
/// A chip's remove button.
pub(crate) fn remove(model: &str) -> String {
    format!("Take {model} off this role")
}
