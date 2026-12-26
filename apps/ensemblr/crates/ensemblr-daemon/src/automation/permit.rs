//! Whether this Environment may start an automation now. Every start asks
//! [`permit`], under the Project's gate, so a rule about starting is added in
//! one place. It reads local state only.

use ensemblr_core::automation::state::Approval;
use ensemblr_core::{AutomationName, ProjectId};

use super::run::{Refused, logged};
use super::store;
use crate::fleet::runner;
use crate::shared::Shared;

/// The approval `automation` of `project` may start under: this Environment is
/// the one that runs automations (ADR 0276), the Project is still there, the user has the automation on and, with `declared`, what they
/// approved is what is declared.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation about to start.
/// * `declared` - the fingerprint of what would run, once it is known.
///
/// # Errors
///
/// [`Refused::Held`] when this Environment starts nothing now,
/// [`Refused::Unknown`] without the Project, [`Refused::Off`] when the
/// automation isn't on, [`Refused::Changed`] when the approval doesn't cover
/// `declared` and [`Refused::Store`] when the store fails.
pub(super) fn permit(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
    declared: Option<[u8; 32]>,
) -> Result<Approval, Refused> {
    runner::allowed(shared).map_err(Refused::Held)?;
    if !shared.state.records().projects.contains_key(&project) {
        return Err(Refused::Unknown);
    }
    let approval = store::enabled(&shared.state.store(), project)
        .map_err(logged)?
        .remove(&automation)
        .ok_or(Refused::Off)?;
    match declared {
        Some(declared) if !approval.approves(declared) => Err(Refused::Changed),
        _ => Ok(approval),
    }
}
