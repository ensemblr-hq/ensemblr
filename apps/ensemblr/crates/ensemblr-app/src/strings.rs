//! Every word the UI shows (ADR 0115: one module, the daemon sends codes):
//! one function per thing named, one match arm per code, so a new code
//! doesn't compile until it has its words. The tray, the menus, the palette
//! and the notifications use the same functions.
//!
//! The words themselves are in the catalogue, `locales/<language>/`, one
//! Fluent file per module here, in every language the UI ships (ADR 0212).
//! A module names each message by a literal id, `<file>-<name>`, through
//! [`msg`], [`tr`] or [`tr_with`].

pub(crate) mod activity_marks;
pub(crate) mod agent;
pub(crate) mod appearance;
pub(crate) mod automation_machines;
pub(crate) mod automations;
pub(crate) mod automations_page;
pub(crate) mod base_picker;
pub(crate) mod board;
pub(crate) mod chat;
pub(crate) mod child_worktrees;
pub(crate) mod commands;
pub(crate) mod config_diag;
pub(crate) mod control;
pub(crate) mod control_calls;
pub(crate) mod copy;
pub(crate) mod create_from;
pub(crate) mod dictation;
pub(crate) mod environments;
pub(crate) mod failures;
pub(crate) mod fixes;
pub(crate) mod fleet;
pub(crate) mod folders;
pub(crate) mod forge;
pub(crate) mod integrations;
pub(crate) mod issue_links;
pub(crate) mod memory;
pub(crate) mod moving;
pub(crate) mod notices;
pub(crate) mod notifications;
pub(crate) mod onboarding;
pub(crate) mod open_in;
pub(crate) mod palette;
pub(crate) mod picker;
pub(crate) mod pickup;
pub(crate) mod repo_settings;
pub(crate) mod review;
pub(crate) mod settings;
pub(crate) mod settings_rows;
pub(crate) mod setup;
pub(crate) mod shell;
pub(crate) mod shortcuts;
pub(crate) mod sidebar;
pub(crate) mod terminals;
pub(crate) mod tray;
pub(crate) mod work_state;
pub(crate) mod worktree_marks;

#[cfg(test)]
mod case;

ensemblr_lang::catalogue!(
    languages: ["en", "de", "es", "fr", "it", "ru", "el", "ja", "ko", "zh-Hans", "zh-Hant"],
    files: [
        "activity_marks",
        "agent",
        "agent-connectors",
        "agent-files",
        "agent-modes",
        "appearance",
        "automation_machines",
        "automations",
        "automations_page",
        "base_picker",
        "board",
        "chat",
        "chat-activity",
        "chat-composer",
        "chat-pictures",
        "chat-problems",
        "chat-status",
        "chat-sub_agent",
        "chat-tabs",
        "chat-timeline",
        "child_worktrees",
        "commands",
        "config_diag",
        "control",
        "control_calls",
        "copy",
        "create_from",
        "dictation",
        "environments",
        "failures",
        "fixes",
        "fleet",
        "folders",
        "integrations",
        "integrations-linear",
        "integrations-kaneo",
        "integrations-secrets",
        "integrations-trackers",
        "issue_links",
        "memory",
        "moving",
        "notices",
        "notifications",
        "onboarding",
        "open_in",
        "palette",
        "picker",
        "pickup",
        "repo_settings",
        "review",
        "review-agents",
        "review-checks",
        "review-dialogs",
        "review-panel",
        "review-said",
        "review-surface",
        "settings",
        "settings_rows",
        "settings_rows-labels",
        "settings_rows-options",
        "settings_rows-roles",
        "settings_rows-text_generation",
        "setup",
        "shell",
        "shortcuts",
        "sidebar",
        "terminals",
        "tray",
        "work_state",
        "worktree_marks",
    ],
);

#[cfg(test)]
mod catalogue_tests {
    #[test]
    fn every_language_has_every_message_the_code_names() {
        let problems = ensemblr_lang::check::catalogue(
            env!("CARGO_MANIFEST_DIR"),
            super::CATALOGUE_LANGUAGES,
            super::CATALOGUE_FILES,
        );
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}
