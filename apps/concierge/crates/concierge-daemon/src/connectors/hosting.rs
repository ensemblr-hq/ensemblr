//! Running a Task's Programs on this computer on the host, outside its
//! sandbox (ADR 0056).
//!
//! A stdio MCP server inside the sandbox hits every limit of the Access
//! level, and even Full access's sandbox refuses Apple Events (ADR 0185),
//! so whenever a Task runs in a sandbox the daemon starts each Program on
//! this computer the Task gets on the host, with the login shell's `PATH`,
//! and `claude` reaches it through a forwarded port in its place.

use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;

use concierge_core::ConnectorName;
use ensemblr_harness::GroupLedger as _;
use ensemblr_sandbox::{HostedProgram, HostedPrograms, OnStarted};

use super::Plan;
use crate::leftovers::Ledger;
use crate::registry::Shared;

/// The Programs on this computer `plan` gives a Task's `claude` in
/// `working_directory`, running on the host, and their names. `None` when
/// it gets none, or when the daemon can't listen for them: they then start
/// inside the sandbox, as before Connectors.
pub(crate) async fn host(
    shared: &Shared,
    plan: &Plan,
    working_directory: &Path,
) -> Option<(HostedPrograms, Vec<ConnectorName>)> {
    if plan.programs.is_empty() {
        return None;
    }
    let names = plan
        .programs
        .iter()
        .map(|program| program.name.clone())
        .collect();
    let programs = plan
        .programs
        .iter()
        .map(|program| HostedProgram {
            name: program.name.as_str().to_owned(),
            command: program.command.clone(),
            args: program.args.clone(),
            env: program.env.clone(),
        })
        .collect();
    let environment = login_path(shared)
        .map(|path| vec![(OsString::from("PATH"), path)])
        .unwrap_or_default();
    let ledger = Ledger::new(&shared.sandboxing.socket_directory);
    let on_started: OnStarted = Arc::new(move |group| Box::new(ledger.started(group)));
    let started = HostedPrograms::start_recorded(
        programs,
        environment,
        working_directory.to_owned(),
        on_started,
    )
    .await;
    match started {
        Ok(hosted) => Some((hosted, names)),
        Err(error) => {
            tracing::warn!(%error, "couldn't run the Task's Programs on this computer on the host; they start in its sandbox");
            None
        }
    }
}

/// The `PATH` the user's login shell gives `claude`, when the daemon knows
/// it.
fn login_path(shared: &Shared) -> Option<OsString> {
    shared
        .backend
        .as_ref()
        .and_then(|backend| backend.cli().path().cloned())
}
