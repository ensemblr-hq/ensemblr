//! What the Access level and Grant pickers offer, as plain data.
//!
//! The daemon decides: it enforces each Grant's floor from `concierge-core`
//! and says which Grants this machine can provide. The pickers grey out what
//! it would refuse and say why, and still show its refusal when it does.

use concierge_client::{GrantAvailability, GrantStatus};
use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness};

/// Every Access level, least reach first.
pub(crate) const LEVELS: [AccessLevel; 4] = [
    AccessLevel::Sandboxed,
    AccessLevel::FolderAccess,
    AccessLevel::HomeAccess,
    AccessLevel::FullAccess,
];

/// What changing a Task's Access level does, for the picker's footer.
pub(crate) fn access_change_note(harness: Harness) -> String {
    format!(
        "Changing it stops {} in this Task; your next message starts it again at the new level.",
        harness.agent()
    )
}

/// What switching a Task's Grant does, for the picker's footer.
pub(crate) fn grant_change_note(harness: Harness) -> String {
    format!(
        "Switching one stops {} in this Task; your next message starts it again with it.",
        harness.agent()
    )
}

/// Why something that widens a Task's reach can't be chosen while a Task
/// uses the computer: its pointer could choose it.
pub(crate) const HELD_BACK: &str = "Not while a Task is using your computer.";

/// Whether moving from `from` to `to` lets a Task do more without asking.
pub(crate) const fn widens_approval(from: ApprovalMode, to: ApprovalMode) -> bool {
    matches!(
        (from, to),
        (
            ApprovalMode::Ask,
            ApprovalMode::Auto | ApprovalMode::NeverAsk
        ) | (ApprovalMode::Auto, ApprovalMode::NeverAsk)
    )
}

/// Whether each Grant works on this machine, as the daemon last said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GrantStatuses {
    /// `None` until the daemon answers.
    statuses: Option<Vec<GrantStatus>>,
}

impl GrantStatuses {
    /// What the daemon answered.
    pub(crate) const fn new(statuses: Vec<GrantStatus>) -> Self {
        Self {
            statuses: Some(statuses),
        }
    }

    /// Why `grant` can't work here, or `None` when it can or the daemon
    /// hasn't said. A Grant the daemon didn't list is left for it to refuse.
    pub(crate) fn unavailable(&self, grant: Grant) -> Option<&str> {
        self.statuses
            .iter()
            .flatten()
            .find(|status| status.grant == grant)
            .and_then(|status| match &status.availability {
                GrantAvailability::Available => None,
                GrantAvailability::Unavailable { reason } => Some(reason.as_str()),
            })
    }
}

/// One Grant in a picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GrantItem {
    pub(crate) grant: Grant,
    /// The Grant is switched on.
    pub(crate) on: bool,
    /// The user can switch it. One that is on can always be switched off.
    pub(crate) enabled: bool,
    /// Why it can't be switched on, or what it does.
    pub(crate) note: String,
}

/// The Grants a picker offers to something at `level` that holds `on`.
pub(crate) fn grant_items(
    level: AccessLevel,
    on: &[Grant],
    statuses: &GrantStatuses,
    harness: Harness,
) -> Vec<GrantItem> {
    Grant::ALL
        .into_iter()
        .map(|grant| {
            let held = on.contains(&grant);
            let blocked = statuses
                .unavailable(grant)
                .map(str::to_owned)
                .or_else(|| (!level.permits(grant)).then(|| needs(grant.minimum_access_level())));
            GrantItem {
                grant,
                on: held,
                enabled: held || blocked.is_none(),
                note: blocked.unwrap_or_else(|| describe_grant(grant, harness)),
            }
        })
        .collect()
}

/// What a Grant below its floor says: the level it needs, "or higher" when
/// there is a higher one.
fn needs(floor: AccessLevel) -> String {
    if floor == AccessLevel::FullAccess {
        format!("Needs {floor}.")
    } else {
        format!("Needs {floor} or higher.")
    }
}

/// `items` while a Computer use session runs: a Grant that is off can't be
/// switched on. Switching one off still can.
pub(crate) fn hold_back_grants(items: Vec<GrantItem>) -> Vec<GrantItem> {
    items
        .into_iter()
        .map(|item| {
            if item.on {
                item
            } else {
                GrantItem {
                    enabled: false,
                    note: HELD_BACK.to_owned(),
                    ..item
                }
            }
        })
        .collect()
}

/// What `grant` lets the agent of `harness` do.
pub(crate) fn describe_grant(grant: Grant, harness: Harness) -> String {
    let agent = harness.agent();
    match grant {
        Grant::BrowserControl => format!("{agent} uses your real, logged-in browser."),
        Grant::ComputerUse => format!(
            "{agent} sees the screen and drives the mouse and keyboard, after you allow it each turn."
        ),
    }
}

/// One Access level in a picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccessItem {
    pub(crate) level: AccessLevel,
    /// It is the current level.
    pub(crate) current: bool,
    /// What it allows.
    pub(crate) note: &'static str,
    /// The Grants held now that this level would switch off.
    pub(crate) switches_off: Vec<Grant>,
    /// It would widen the Task's reach while Claude uses the computer, so
    /// it can't be chosen.
    pub(crate) held_back: bool,
}

impl AccessItem {
    /// The note, with the Grants it would switch off.
    pub(crate) fn detail(&self) -> String {
        if self.held_back {
            return format!("{} {HELD_BACK}", self.note);
        }
        if self.switches_off.is_empty() {
            return self.note.to_owned();
        }
        let grants: Vec<String> = self.switches_off.iter().map(ToString::to_string).collect();
        format!("{} Switches off {}.", self.note, grants.join(" and "))
    }
}

/// The Access levels a picker offers to something at `current` that holds
/// `grants`. Every level is offered: the daemon refuses one this machine
/// can't sandbox, and the picker shows why.
pub(crate) fn access_items(current: AccessLevel, grants: &[Grant]) -> Vec<AccessItem> {
    LEVELS
        .into_iter()
        .map(|level| AccessItem {
            level,
            current: level == current,
            note: describe_level(level),
            switches_off: grants
                .iter()
                .copied()
                .filter(|grant| !level.permits(*grant))
                .collect(),
            held_back: false,
        })
        .collect()
}

/// `items` while a Computer use session runs: a level above the current
/// one can't be chosen. A lower one still can.
pub(crate) fn hold_back_levels(items: Vec<AccessItem>) -> Vec<AccessItem> {
    let current = items
        .iter()
        .find(|item| item.current)
        .map(|item| item.level);
    items
        .into_iter()
        .map(|item| AccessItem {
            held_back: current.is_some_and(|current| item.level > current),
            ..item
        })
        .collect()
}

/// What `level` allows, from the glossary.
pub(crate) const fn describe_level(level: AccessLevel) -> &'static str {
    match level {
        AccessLevel::Sandboxed => "No shell, files only in the Task's Scratch.",
        AccessLevel::FolderAccess => "A contained shell and the attached Folders.",
        AccessLevel::HomeAccess => "Your home directory except secrets, and open network.",
        AccessLevel::FullAccess => "Acts as you, with no containment.",
    }
}

/// A Grants button's label.
pub(crate) fn grants_label(on: &[Grant]) -> String {
    match on {
        [] => "No Grants".to_owned(),
        [grant] => grant.to_string(),
        many => format!("{} Grants", many.len()),
    }
}

/// What the history says when Grants were switched on or off, the Access
/// level staying as it was: "Computer use switched on."
pub(crate) fn grants_changed_notice(on: &[Grant], off: &[Grant]) -> String {
    let names = |grants: &[Grant]| -> String {
        let names: Vec<String> = grants.iter().map(ToString::to_string).collect();
        names.join(" and ")
    };
    match (on, off) {
        ([], []) => "Grants changed.".to_owned(),
        (on, []) => format!("{} switched on.", names(on)),
        ([], off) => format!("{} switched off.", names(off)),
        (on, off) => format!("{} switched on and {} switched off.", names(on), names(off)),
    }
}

/// The Task header's one button for its Access level, Approval mode and
/// Grants: "Full access · Auto", and the Grants after them only when any
/// is on, so the header stays short.
pub(crate) fn reach_label(level: AccessLevel, approval: ApprovalMode, on: &[Grant]) -> String {
    if on.is_empty() {
        format!("{level} · {approval}")
    } else {
        format!("{level} · {approval} · {}", grants_label(on))
    }
}

/// [`reach_label`] for a narrow header: the Access level without "access"
/// and the Approval mode, "Full · Auto"; the Grants stay in the tooltip.
pub(crate) fn short_reach_label(level: AccessLevel, approval: ApprovalMode) -> String {
    let level = level.to_string();
    let level = level.strip_suffix(" access").unwrap_or(&level);
    format!("{level} · {approval}")
}

/// The row of the header's menu that opens the Access levels.
pub(crate) fn access_row(level: AccessLevel) -> String {
    format!("Access level: {level}")
}

/// The row of the header's menu that opens the Approval modes.
pub(crate) fn approval_row(approval: ApprovalMode) -> String {
    format!("Approval mode: {approval}")
}

/// The row of the header's menu that opens the Grants: the one that is on
/// by name, or how many are, so the row stays short enough for its menu.
pub(crate) fn grants_row(on: &[Grant]) -> String {
    match on {
        [] => "Grants: None".to_owned(),
        [grant] => format!("Grants: {grant}"),
        many => format!("Grants: {} on", many.len()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_narrow_header_names_the_level_without_access() {
        use super::short_reach_label;
        use concierge_core::{AccessLevel, ApprovalMode};
        assert_eq!(
            short_reach_label(AccessLevel::FullAccess, ApprovalMode::Auto),
            "Full · Auto"
        );
        assert_eq!(
            short_reach_label(AccessLevel::Sandboxed, ApprovalMode::Ask),
            "Sandboxed · Ask"
        );
    }

    use concierge_client::{GrantAvailability, GrantStatus};
    use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness};

    use super::{
        GrantStatuses, access_change_note, access_items, describe_grant, grant_change_note,
        grant_items, grants_label,
    };

    fn available() -> GrantStatuses {
        GrantStatuses::new(
            Grant::ALL
                .into_iter()
                .map(|grant| GrantStatus {
                    grant,
                    availability: GrantAvailability::Available,
                })
                .collect(),
        )
    }

    fn item(items: &[super::GrantItem], grant: Grant) -> &super::GrantItem {
        items.iter().find(|item| item.grant == grant).unwrap()
    }

    #[test]
    fn what_a_task_says_its_reach_does_names_the_agent_of_its_harness() {
        assert_eq!(
            access_change_note(Harness::ClaudeCode),
            "Changing it stops Claude in this Task; your next message starts it again at the new level."
        );
        assert_eq!(
            grant_change_note(Harness::Codex),
            "Switching one stops Codex in this Task; your next message starts it again with it."
        );
        assert_eq!(
            describe_grant(Grant::BrowserControl, Harness::ClaudeCode),
            "Claude uses your real, logged-in browser."
        );
        assert_eq!(
            describe_grant(Grant::BrowserControl, Harness::Codex),
            "Codex uses your real, logged-in browser."
        );
    }

    #[test]
    fn a_grant_below_its_floor_is_greyed_out_and_names_the_level_it_needs() {
        let items = grant_items(
            AccessLevel::HomeAccess,
            &[],
            &available(),
            Harness::ClaudeCode,
        );

        assert!(item(&items, Grant::BrowserControl).enabled);
        let computer_use = item(&items, Grant::ComputerUse);
        assert!(!computer_use.enabled);
        assert_eq!(computer_use.note, "Needs Full access.");
    }

    #[test]
    fn a_grant_this_machine_cant_provide_is_greyed_out_with_the_daemons_reason() {
        let statuses = GrantStatuses::new(vec![GrantStatus {
            grant: Grant::ComputerUse,
            availability: GrantAvailability::Unavailable {
                reason: "This desktop has no RemoteDesktop portal.".to_owned(),
            },
        }]);

        let items = grant_items(AccessLevel::FullAccess, &[], &statuses, Harness::ClaudeCode);

        let computer_use = item(&items, Grant::ComputerUse);
        assert!(!computer_use.enabled);
        assert_eq!(
            computer_use.note,
            "This desktop has no RemoteDesktop portal."
        );
        assert!(item(&items, Grant::BrowserControl).enabled);
    }

    #[test]
    fn a_grant_that_is_on_can_always_be_switched_off() {
        let items = grant_items(
            AccessLevel::Sandboxed,
            &[Grant::BrowserControl],
            &available(),
            Harness::ClaudeCode,
        );

        let browser = item(&items, Grant::BrowserControl);
        assert!(browser.on && browser.enabled);
    }

    #[test]
    fn before_the_daemon_answers_only_the_floor_greys_a_grant_out() {
        let items = grant_items(
            AccessLevel::FullAccess,
            &[],
            &GrantStatuses::default(),
            Harness::ClaudeCode,
        );

        assert!(items.iter().all(|item| item.enabled));
    }

    #[test]
    fn a_lower_level_says_which_grants_it_switches_off() {
        let items = access_items(
            AccessLevel::FullAccess,
            &[Grant::BrowserControl, Grant::ComputerUse],
        );

        let detail = |level| {
            items
                .iter()
                .find(|item| item.level == level)
                .unwrap()
                .detail()
        };
        assert!(
            detail(AccessLevel::Sandboxed)
                .ends_with("Switches off Browser control and Computer use.")
        );
        assert!(detail(AccessLevel::HomeAccess).ends_with("Switches off Computer use."));
        assert!(!detail(AccessLevel::FullAccess).contains("Switches off"));
        assert_eq!(items.iter().filter(|item| item.current).count(), 1);
    }

    #[test]
    fn the_grants_button_names_one_grant_and_counts_more() {
        assert_eq!(grants_label(&[]), "No Grants");
        assert_eq!(grants_label(&[Grant::ComputerUse]), "Computer use");
        assert_eq!(
            grants_label(&[Grant::ComputerUse, Grant::BrowserControl]),
            "2 Grants"
        );
    }

    #[test]
    fn a_grant_switched_on_or_off_is_named_with_the_way_it_went() {
        use super::grants_changed_notice;

        assert_eq!(
            grants_changed_notice(&[Grant::ComputerUse], &[]),
            "Computer use switched on."
        );
        assert_eq!(
            grants_changed_notice(&[], &[Grant::BrowserControl]),
            "Browser control switched off."
        );
        assert_eq!(
            grants_changed_notice(&[Grant::BrowserControl, Grant::ComputerUse], &[]),
            "Browser control and Computer use switched on."
        );
        assert_eq!(
            grants_changed_notice(&[Grant::ComputerUse], &[Grant::BrowserControl]),
            "Computer use switched on and Browser control switched off."
        );
    }

    #[test]
    fn the_header_names_the_level_and_mode_and_grants_only_when_on() {
        use super::{access_row, approval_row, grants_row, reach_label};

        assert_eq!(
            reach_label(AccessLevel::FullAccess, ApprovalMode::Auto, &[]),
            "Full access · Auto"
        );
        assert_eq!(
            reach_label(
                AccessLevel::FolderAccess,
                ApprovalMode::Ask,
                &[Grant::BrowserControl]
            ),
            "Folder access · Ask · Browser control"
        );
        assert_eq!(
            reach_label(
                AccessLevel::FullAccess,
                ApprovalMode::Ask,
                &[Grant::BrowserControl, Grant::ComputerUse]
            ),
            "Full access · Ask · 2 Grants"
        );
        assert_eq!(
            access_row(AccessLevel::HomeAccess),
            "Access level: Home access"
        );
        assert_eq!(approval_row(ApprovalMode::Ask), "Approval mode: Ask");
        assert_eq!(grants_row(&[]), "Grants: None");
        assert_eq!(grants_row(&[Grant::ComputerUse]), "Grants: Computer use");
        assert_eq!(
            grants_row(&[Grant::BrowserControl, Grant::ComputerUse]),
            "Grants: 2 on"
        );
    }

    #[test]
    fn during_a_session_only_what_narrows_a_task_can_be_chosen() {
        let grants = super::hold_back_grants(grant_items(
            AccessLevel::FullAccess,
            &[Grant::BrowserControl],
            &available(),
            Harness::ClaudeCode,
        ));
        assert!(item(&grants, Grant::BrowserControl).enabled);
        let computer_use = item(&grants, Grant::ComputerUse);
        assert!(!computer_use.enabled);
        assert_eq!(computer_use.note, super::HELD_BACK);

        let levels = super::hold_back_levels(access_items(AccessLevel::FolderAccess, &[]));
        let held: Vec<AccessLevel> = levels
            .iter()
            .filter(|item| item.held_back)
            .map(|item| item.level)
            .collect();
        assert_eq!(held, [AccessLevel::HomeAccess, AccessLevel::FullAccess]);
        assert!(levels[3].detail().ends_with(super::HELD_BACK));

        assert!(super::widens_approval(
            ApprovalMode::Ask,
            ApprovalMode::Auto
        ));
        assert!(!super::widens_approval(
            ApprovalMode::Auto,
            ApprovalMode::Ask
        ));
        for (from, to) in [
            (ApprovalMode::Ask, ApprovalMode::NeverAsk),
            (ApprovalMode::Auto, ApprovalMode::NeverAsk),
        ] {
            assert!(super::widens_approval(from, to), "{from} to {to}");
            assert!(!super::widens_approval(to, from), "{to} to {from}");
        }
        assert!(!super::widens_approval(
            ApprovalMode::NeverAsk,
            ApprovalMode::NeverAsk
        ));
    }
}
