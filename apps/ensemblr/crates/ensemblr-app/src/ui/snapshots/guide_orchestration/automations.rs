//! The menus of Where automations run and of Issue pickup.

use super::super::surface::{Driver, Surface};
use super::super::{automation_machines, pickup};
use super::{built_by, guide};

const SECTION: &str = "pickup-section";

const PANE: &str = "settings-pane";

/// Returns the automations' guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    let at_once = built_by(
        automation_machines::surfaces(),
        "automation-machines-selected",
    );
    let pickups = |name| built_by(pickup::surfaces(), name);
    vec![
        guide(
            "guide-orch-automations-at-once",
            at_once,
            Some(|d| {
                d.scroll_to_top("automation-machines-section", PANE);
                d.click("automation-machines-limit-0");
            }),
        ),
        guide(
            "guide-orch-pickup-add-team",
            pickups("pickup-edited"),
            Some(|d| open(d, "pickup-add-team")),
        ),
        guide(
            "guide-orch-pickup-add-linear-project",
            pickups("pickup-list"),
            Some(|d| open(d, "pickup-add-project")),
        ),
        guide(
            "guide-orch-pickup-add-kaneo-project",
            pickup::kaneo::offered,
            Some(|d| open(d, "pickup-add-kaneo")),
        ),
        guide(
            "guide-orch-pickup-menu-remove",
            pickups("pickup-list"),
            Some(|d| open(d, "pickup-more-0")),
        ),
        guide(
            "guide-orch-pickup-menu-keep",
            pickups("pickup-removed"),
            Some(|d| open(d, "pickup-more-0")),
        ),
    ]
}

/// Scrolls to Issue pickup, then clicks the button probed as `button`.
fn open(d: &mut Driver<'_>, button: &str) {
    d.scroll_to_top(SECTION, PANE);
    d.scroll_into_view(button, PANE);
    d.click(button);
}
