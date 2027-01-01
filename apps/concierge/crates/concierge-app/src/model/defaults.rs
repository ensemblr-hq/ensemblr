//! What Settings' "Defaults for new Tasks" offers, as plain data: the
//! defaults a change leads to, the question a widening change asks first,
//! and what each Access level and Grant row says (ADR 0040). The model and
//! thinking level rows are in [`models`].
//!
//! The daemon decides: it refuses a Grant below its floor and a level this
//! machine can't sandbox. The pane greys out what it would refuse and says
//! why, and still shows its refusal when it does.

use concierge_client::{AgentSettings, MuseContributorMode, NewTaskDefaults};
use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};
use ensemblr_lang::Msg;

use crate::model::approval::{NEVER_ASK_DETAIL, USE_NEVER_ASK, ask_before};
use crate::model::grants::{LEVELS, describe_level, names, widens_approval};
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
    /// Muse Code's Tasks do this about Contributor mode.
    MuseContributorMode(MuseContributorMode),
    /// A Task's agent can start agents on every Harness, or only its own.
    CrossHarness(bool),
    /// This Harness keeps its own Subagents, or doesn't.
    NativeSubagents(Harness, bool),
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
        DefaultsChange::MuseContributorMode(muse_contributor_mode) => NewTaskDefaults {
            muse_contributor_mode,
            ..from.clone()
        },
        DefaultsChange::CrossHarness(cross_harness) => NewTaskDefaults {
            agents: AgentSettings {
                cross_harness,
                ..from.agents
            },
            ..from.clone()
        },
        DefaultsChange::NativeSubagents(harness, on) => NewTaskDefaults {
            agents: AgentSettings {
                native: from.agents.native.with(harness, on),
                ..from.agents
            },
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

/// What switching `grants` off at `level` says: "Browser control is now off:
/// Sandboxed doesn't permit it." `None` when `grants` is empty.
pub(crate) fn switched_off_note(grants: &[Grant], level: AccessLevel) -> Option<String> {
    let level = ensemblr_ui::labels::access_level(level);
    let args = |key: &'static str| [(key, names(grants).into()), ("level", level.into())];
    match grants {
        [] => None,
        [_] => Some(tr_with("settings-m-defaults-off-one", &args("name"))),
        _ => Some(tr_with("settings-m-defaults-off-many", &args("names"))),
    }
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
/// and neither does a model, thinking level, Harness, Contributor mode or
/// what agents may start, which reach nothing new: an agent has what its Task
/// has at most (ADR 0326).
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
        | DefaultsChange::Harness(_)
        | DefaultsChange::MuseContributorMode(_)
        | DefaultsChange::CrossHarness(_)
        | DefaultsChange::NativeSubagents(..) => None,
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
                    if off.is_empty() {
                        describe_level(level).to_owned()
                    } else {
                        tr_with(
                            "settings-m-defaults-level-switches-off",
                            &[
                                ("note", describe_level(level).into()),
                                ("names", names(&off).into()),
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

/// What Muse Code's Tasks can do about Contributor mode: each choice, its
/// label and what it means, in the order the pane offers them.
pub(crate) const MUSE_CONTRIBUTOR_MODES: [(MuseContributorMode, Msg, Msg); 2] = [
    (
        MuseContributorMode::AsInMuse,
        msg("settings-defaults-contributor-as-in-muse"),
        msg("settings-defaults-contributor-as-in-muse-line"),
    ),
    (
        MuseContributorMode::Off,
        msg("settings-defaults-contributor-off"),
        msg("settings-defaults-contributor-off-line"),
    ),
];

#[cfg(test)]
mod tests {
    use concierge_client::{AgentSettings, MuseContributorMode, NativeSubagents, NewTaskDefaults};
    use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ThinkingLevel};

    use super::{DefaultsChange, apply, confirmation, level_rows, switched_off, switched_off_note};

    /// New-Task defaults at `access` with `grants`, asking before each action
    /// and following the last choice. Returns them with everything else unset.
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
            muse_contributor_mode: MuseContributorMode::default(),
            agents: AgentSettings::default(),
        }
    }

    #[test]
    fn contributor_mode_changes_alone_and_never_asks() {
        let from = defaults(AccessLevel::FolderAccess, vec![Grant::BrowserControl]);
        let off = DefaultsChange::MuseContributorMode(MuseContributorMode::Off);

        assert_eq!(confirmation(&from, &off), None);
        assert_eq!(
            apply(&from, off),
            NewTaskDefaults {
                muse_contributor_mode: MuseContributorMode::Off,
                ..from
            }
        );
    }

    #[test]
    fn what_agents_may_start_changes_alone_and_never_asks() {
        let from = defaults(AccessLevel::FolderAccess, Vec::new());
        let own_only = DefaultsChange::CrossHarness(false);
        let no_native = DefaultsChange::NativeSubagents(Harness::Codex, false);

        assert_eq!(confirmation(&from, &own_only), None);
        assert_eq!(confirmation(&from, &no_native), None);
        let to = apply(&apply(&from, own_only), no_native);
        assert_eq!(
            to,
            NewTaskDefaults {
                agents: AgentSettings {
                    cross_harness: false,
                    native: NativeSubagents {
                        codex: false,
                        ..NativeSubagents::default()
                    },
                },
                ..from
            }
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
    fn a_switched_off_grant_is_named_in_the_language_on_screen() {
        let _language = ensemblr_lang::serial();
        ensemblr_lang::set(ensemblr_lang::Language::Spanish);
        let from = defaults(AccessLevel::FullAccess, vec![Grant::BrowserControl]);

        let row = level_rows(&from, None).remove(0).note;
        let told = switched_off_note(&[Grant::BrowserControl], AccessLevel::Sandboxed);

        for said in [row, told.unwrap()] {
            assert!(said.contains("Control del navegador"), "{said}");
            assert!(!said.contains("Browser control"), "{said}");
        }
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
