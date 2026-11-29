//! What Settings' "Defaults for new Tasks" offers, as plain data: the
//! defaults a change leads to, the question a widening change asks first,
//! and what each Access level and Grant row says (ADR 0040). The model and
//! thinking level rows are in [`models`].
//!
//! The daemon decides: it refuses a Grant below its floor and a level this
//! machine can't sandbox. The pane greys out what it would refuse and says
//! why, and still shows its refusal when it does.

use concierge_client::NewTaskDefaults;
use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};
use ensemblr_lang::Msg;

use crate::model::approval::{NEVER_ASK_DETAIL, USE_NEVER_ASK, ask_before};
use crate::model::grants::{LEVELS, describe_level, widens_approval};
use crate::words::{msg, tr, tr_with};

pub(crate) mod models;

/// What the pane says first, with the command in backticks.
pub(crate) const APPLIES_TO: Msg = msg("settings-m-defaults-applies-to");

/// What the "Follow my last choice" switch does.
pub(crate) const FOLLOW_NOTE: Msg = msg("settings-m-defaults-follow-note");

/// One change the user makes to the defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DefaultsChange {
    /// New Tasks start at this Access level.
    Access(AccessLevel),
    /// New Tasks start in this Approval mode.
    Approval(ApprovalMode),
    /// This Grant is on, or off, from the start.
    Grant(Grant, bool),
    /// Switching a Task's level or mode makes it the default, or doesn't.
    Follow(bool),
    /// New Tasks start on this model, or on Claude Code's default.
    Model(Option<String>),
    /// New Tasks think at this level, or at Claude Code's default.
    Thinking(Option<ThinkingLevel>),
    /// New Tasks run on this Harness.
    Harness(Harness),
}

/// The defaults `change` turns `from` into. A level that doesn't permit a
/// Grant switches that Grant off.
pub(crate) fn apply(from: &NewTaskDefaults, change: DefaultsChange) -> NewTaskDefaults {
    match change {
        DefaultsChange::Access(access) => NewTaskDefaults {
            access,
            grants: from
                .grants
                .iter()
                .copied()
                .filter(|grant| access.permits(*grant))
                .collect(),
            ..from.clone()
        },
        DefaultsChange::Approval(approval_mode) => NewTaskDefaults {
            approval_mode,
            ..from.clone()
        },
        DefaultsChange::Grant(grant, on) => NewTaskDefaults {
            grants: Grant::ALL
                .into_iter()
                .filter(|held| {
                    if *held == grant {
                        on
                    } else {
                        from.grants.contains(held)
                    }
                })
                .collect(),
            ..from.clone()
        },
        DefaultsChange::Follow(follow_last_choice) => NewTaskDefaults {
            follow_last_choice,
            ..from.clone()
        },
        DefaultsChange::Model(model) => NewTaskDefaults {
            model,
            ..from.clone()
        },
        DefaultsChange::Thinking(thinking_level) => NewTaskDefaults {
            thinking_level,
            ..from.clone()
        },
        DefaultsChange::Harness(harness) => NewTaskDefaults {
            harness: Some(harness),
            ..from.clone()
        },
    }
}

/// The Grants `from` holds that `to` no longer does.
pub(crate) fn switched_off(from: &NewTaskDefaults, to: &NewTaskDefaults) -> Vec<Grant> {
    from.grants
        .iter()
        .copied()
        .filter(|grant| !to.grants.contains(grant))
        .collect()
}

/// What switching `grants` off says: "Browser control is now off: Sandboxed
/// doesn't permit it."
pub(crate) fn switched_off_note(grants: &[Grant], level: AccessLevel) -> Option<String> {
    let names: Vec<String> = grants.iter().map(ToString::to_string).collect();
    match names.as_slice() {
        [] => None,
        [one] => Some(tr_with(
            "settings-m-defaults-off-one",
            &[
                ("name", one.as_str().into()),
                ("level", ensemblr_ui::labels::access_level(level).into()),
            ],
        )),
        many => Some(tr_with(
            "settings-m-defaults-off-many",
            &[
                ("names", and_list(many).into()),
                ("level", ensemblr_ui::labels::access_level(level).into()),
            ],
        )),
    }
}

/// `names` as one phrase: each joined to the next with "and".
fn and_list(names: &[String]) -> String {
    names
        .iter()
        .cloned()
        .reduce(|joined, next| {
            tr_with(
                "settings-m-defaults-and",
                &[("first", joined.into()), ("second", next.into())],
            )
        })
        .unwrap_or_default()
}

/// The question a widening change asks before it is saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Confirmation {
    pub(crate) title: String,
    pub(crate) detail: &'static str,
    /// The confirm button's label, naming the action.
    pub(crate) confirm: String,
}

/// The question `change` asks first, when it widens what every new Task
/// can do: Full access, Auto, or a Grant switched on. Lowering never asks,
/// and neither does a model, thinking level or Harness, which reach nothing
/// new.
pub(crate) fn confirmation(
    from: &NewTaskDefaults,
    change: &DefaultsChange,
) -> Option<Confirmation> {
    match change {
        &DefaultsChange::Access(AccessLevel::FullAccess)
            if from.access != AccessLevel::FullAccess =>
        {
            Some(Confirmation {
                title: tr("settings-m-defaults-full-title").to_owned(),
                detail: tr("settings-m-defaults-full-detail"),
                confirm: tr("settings-m-defaults-full-confirm").to_owned(),
            })
        }
        &DefaultsChange::Approval(to) if ask_before(from.approval_mode, to).is_some() => {
            Some(Confirmation {
                title: tr("settings-m-defaults-never-ask-title").to_owned(),
                detail: NEVER_ASK_DETAIL.into(),
                confirm: USE_NEVER_ASK.to_string(),
            })
        }
        &DefaultsChange::Approval(to) if widens_approval(from.approval_mode, to) => {
            Some(Confirmation {
                title: tr("settings-m-defaults-auto-title").to_owned(),
                detail: tr("settings-m-defaults-auto-detail"),
                confirm: tr("settings-m-defaults-auto-confirm").to_owned(),
            })
        }
        &DefaultsChange::Grant(grant, true) if !from.grants.contains(&grant) => {
            Some(Confirmation {
                title: tr_with(
                    "settings-m-defaults-grant-title",
                    &[("grant", ensemblr_ui::labels::grant(grant).into())],
                ),
                detail: match grant {
                    Grant::BrowserControl => tr("settings-m-defaults-grant-detail-browser"),
                    Grant::ComputerUse => tr("settings-m-defaults-grant-detail-computer"),
                },
                confirm: tr_with(
                    "settings-m-defaults-grant-confirm",
                    &[("grant", ensemblr_ui::labels::grant(grant).into())],
                ),
            })
        }
        DefaultsChange::Access(_)
        | DefaultsChange::Approval(_)
        | DefaultsChange::Grant(..)
        | DefaultsChange::Follow(_)
        | DefaultsChange::Model(_)
        | DefaultsChange::Thinking(_)
        | DefaultsChange::Harness(_) => None,
    }
}

/// One Access level row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LevelRow {
    pub(crate) level: AccessLevel,
    /// It is the default.
    pub(crate) chosen: bool,
    /// The user can choose it.
    pub(crate) enabled: bool,
    /// What it allows, the Grants it would switch off, or why it can't be
    /// chosen.
    pub(crate) note: String,
}

/// The Access level rows for `defaults`. `no_sandbox` is why this machine
/// can't sandbox a Task, when it can't: every level below Full access is
/// then greyed out with it.
pub(crate) fn level_rows(defaults: &NewTaskDefaults, no_sandbox: Option<&str>) -> Vec<LevelRow> {
    LEVELS
        .into_iter()
        .map(|level| {
            let chosen = level == defaults.access;
            let blocked = no_sandbox.filter(|_| level < AccessLevel::FullAccess && !chosen);
            let note = blocked.map_or_else(
                || {
                    let off =
                        switched_off(defaults, &apply(defaults, DefaultsChange::Access(level)));
                    let names: Vec<String> = off.iter().map(ToString::to_string).collect();
                    if names.is_empty() {
                        describe_level(level).to_owned()
                    } else {
                        tr_with(
                            "settings-m-defaults-level-switches-off",
                            &[
                                ("note", describe_level(level).into()),
                                ("names", and_list(&names).into()),
                            ],
                        )
                    }
                },
                str::to_owned,
            );
            LevelRow {
                level,
                chosen,
                enabled: blocked.is_none(),
                note,
            }
        })
        .collect()
}

/// What each Approval mode does, in the order the pane offers them.
pub(crate) const APPROVAL_MODES: [(ApprovalMode, Msg); 3] = [
    (ApprovalMode::Ask, msg("settings-m-defaults-mode-ask")),
    (ApprovalMode::Auto, msg("settings-m-defaults-mode-auto")),
    (
        ApprovalMode::NeverAsk,
        msg("settings-m-defaults-mode-never-ask"),
    ),
];

#[cfg(test)]
mod tests {
    use concierge_client::NewTaskDefaults;
    use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};

    use super::{DefaultsChange, apply, confirmation, level_rows, switched_off, switched_off_note};

    fn defaults(access: AccessLevel, grants: Vec<Grant>) -> NewTaskDefaults {
        NewTaskDefaults {
            access,
            approval_mode: ApprovalMode::Ask,
            grants,
            follow_last_choice: true,
            model: None,
            thinking_level: None,
            harness: None,
            account: None,
        }
    }

    #[test]
    fn picking_a_harness_sets_it_for_new_tasks_and_asks_nothing() {
        let from = defaults(AccessLevel::FolderAccess, vec![]);

        let to = apply(&from, DefaultsChange::Harness(Harness::Codex));

        assert_eq!(to.harness, Some(Harness::Codex));
        assert_eq!(
            confirmation(&from, &DefaultsChange::Harness(Harness::Codex)),
            None
        );
    }

    #[test]
    fn lowering_the_level_switches_off_the_grants_it_no_longer_permits() {
        let from = defaults(
            AccessLevel::FullAccess,
            vec![Grant::BrowserControl, Grant::ComputerUse],
        );

        let to = apply(&from, DefaultsChange::Access(AccessLevel::FolderAccess));

        assert_eq!(to.grants, [Grant::BrowserControl]);
        assert_eq!(switched_off(&from, &to), [Grant::ComputerUse]);
        assert_eq!(
            switched_off_note(&switched_off(&from, &to), to.access).as_deref(),
            Some("Computer use is now off: Folder access doesn't permit it.")
        );
    }

    #[test]
    fn a_grant_switched_on_keeps_the_order_every_picker_uses() {
        let from = defaults(AccessLevel::FullAccess, vec![Grant::ComputerUse]);

        let to = apply(&from, DefaultsChange::Grant(Grant::BrowserControl, true));

        assert_eq!(to.grants, [Grant::BrowserControl, Grant::ComputerUse]);
        let off = apply(&to, DefaultsChange::Grant(Grant::ComputerUse, false));
        assert_eq!(off.grants, [Grant::BrowserControl]);
    }

    #[test]
    fn only_a_change_that_widens_asks_first() {
        let folder = defaults(AccessLevel::FolderAccess, Vec::new());
        let full = defaults(AccessLevel::FullAccess, vec![Grant::BrowserControl]);
        let auto = NewTaskDefaults {
            approval_mode: ApprovalMode::Auto,
            ..folder.clone()
        };
        let never = NewTaskDefaults {
            approval_mode: ApprovalMode::NeverAsk,
            ..folder.clone()
        };

        let asks = [
            (&folder, DefaultsChange::Access(AccessLevel::FullAccess)),
            (&folder, DefaultsChange::Approval(ApprovalMode::Auto)),
            (&folder, DefaultsChange::Approval(ApprovalMode::NeverAsk)),
            (&auto, DefaultsChange::Approval(ApprovalMode::NeverAsk)),
            (&folder, DefaultsChange::Grant(Grant::BrowserControl, true)),
            (&full, DefaultsChange::Grant(Grant::ComputerUse, true)),
        ];
        for (from, change) in asks {
            assert!(confirmation(from, &change).is_some(), "{change:?}");
        }
        let quiet = [
            (&folder, DefaultsChange::Access(AccessLevel::HomeAccess)),
            (&full, DefaultsChange::Access(AccessLevel::Sandboxed)),
            (&full, DefaultsChange::Access(AccessLevel::FullAccess)),
            (&folder, DefaultsChange::Approval(ApprovalMode::Ask)),
            (&never, DefaultsChange::Approval(ApprovalMode::Auto)),
            (&never, DefaultsChange::Approval(ApprovalMode::Ask)),
            (&never, DefaultsChange::Approval(ApprovalMode::NeverAsk)),
            (&full, DefaultsChange::Grant(Grant::BrowserControl, false)),
            (&full, DefaultsChange::Grant(Grant::BrowserControl, true)),
            (&folder, DefaultsChange::Follow(false)),
            (&folder, DefaultsChange::Model(Some("opus".to_owned()))),
            (&folder, DefaultsChange::Thinking(Some(ThinkingLevel::Max))),
        ];
        for (from, change) in quiet {
            assert_eq!(confirmation(from, &change), None, "{change:?}");
        }
    }

    #[test]
    fn the_model_and_thinking_level_change_alone() {
        let from = defaults(AccessLevel::HomeAccess, vec![Grant::BrowserControl]);

        let opus = apply(&from, DefaultsChange::Model(Some("opus".to_owned())));
        let max = apply(&opus, DefaultsChange::Thinking(Some(ThinkingLevel::Max)));

        assert_eq!(
            max,
            NewTaskDefaults {
                model: Some("opus".to_owned()),
                thinking_level: Some(ThinkingLevel::Max),
                ..from.clone()
            }
        );
        let back = apply(&max, DefaultsChange::Model(None));
        assert_eq!(apply(&back, DefaultsChange::Thinking(None)), from);
    }

    #[test]
    fn the_question_names_what_every_new_task_gets() {
        let folder = defaults(AccessLevel::FolderAccess, Vec::new());

        let asked =
            confirmation(&folder, &DefaultsChange::Grant(Grant::BrowserControl, true)).unwrap();

        assert_eq!(asked.title, "Start every new Task with Browser control?");
        assert_eq!(asked.confirm, "Switch on Browser control");
    }

    #[test]
    fn without_a_sandbox_only_full_access_and_the_current_level_stay_open() {
        let rows = level_rows(
            &defaults(AccessLevel::FolderAccess, Vec::new()),
            Some("bubblewrap isn't installed"),
        );

        let enabled: Vec<(AccessLevel, bool)> =
            rows.iter().map(|row| (row.level, row.enabled)).collect();
        assert_eq!(
            enabled,
            [
                (AccessLevel::Sandboxed, false),
                (AccessLevel::FolderAccess, true),
                (AccessLevel::HomeAccess, false),
                (AccessLevel::FullAccess, true),
            ]
        );
        assert_eq!(rows[0].note, "bubblewrap isn't installed");
    }

    #[test]
    fn a_level_row_names_the_grants_it_would_switch_off() {
        let rows = level_rows(
            &defaults(AccessLevel::FullAccess, vec![Grant::ComputerUse]),
            None,
        );

        assert!(rows[2].note.ends_with("Switches off Computer use."));
        assert!(!rows[3].note.contains("Switches off"));
    }
}
