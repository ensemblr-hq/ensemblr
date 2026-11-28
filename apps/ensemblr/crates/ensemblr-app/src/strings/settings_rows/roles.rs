//! Settings' Roles, in Models → Delegation.

use ensemblr_lang::Msg;

use crate::model::settings::roles::Role;
use crate::strings::{msg, tr, tr_with};

/// A role's name.
pub(crate) fn name(role: Role) -> &'static str {
    match role {
        Role::Sage => tr("settings-rows-roles-sage"),
        Role::Coder => tr("settings-rows-roles-coder"),
        Role::Builder => tr("settings-rows-roles-builder"),
        Role::Grunt => tr("settings-rows-roles-grunt"),
        Role::Explorer => tr("settings-rows-roles-explorer"),
    }
}

/// What a role is for, under its name.
pub(crate) fn line(role: Role) -> &'static str {
    match role {
        Role::Sage => tr("settings-rows-roles-sage-line"),
        Role::Coder => tr("settings-rows-roles-coder-line"),
        Role::Builder => tr("settings-rows-roles-builder-line"),
        Role::Grunt => tr("settings-rows-roles-grunt-line"),
        Role::Explorer => tr("settings-rows-roles-explorer-line"),
    }
}

/// The picker that gives a role one more model.
pub(crate) const ADD: Msg = msg("settings-rows-roles-add");
/// The picker with every listed model already in the role.
pub(crate) const ALL_ADDED: Msg = msg("settings-rows-roles-all-added");
/// A chip's remove button: `model` is the model's name.
pub(crate) fn remove(model: &str) -> String {
    tr_with("settings-rows-roles-remove", &[("model", model.into())])
}
