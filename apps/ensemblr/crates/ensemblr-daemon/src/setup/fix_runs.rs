//! The Installs and Sign-ins in flight (ADR 0199): one slot for each
//! program, filled when the user starts one, updated as the program prints,
//! and emptied when it ends well or the user stops it. A failure stays in
//! its slot, with the last lines, until the user clears it or tries again.
//! Whatever ends a run, its checks run again.

use std::sync::{Arc, Weak};

use ensemblr_core::setup::{CheckId, FixKind, FixRun, Program, RunState, Way};
use ensemblr_harness::LineSink;
use ensemblr_protocol::{Failure, Response};
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::fix_jobs::{CodeSink, Ended, Job};
use super::{Inner, changed, run};
use crate::shared::Shared;

/// The most lines "Show details" keeps.
const DETAILS_KEPT: usize = 200;

/// One program's run.
#[derive(Debug)]
pub(super) struct Slot {
    run: FixRun,
    /// Which start it is, so a late line or end of an older run is dropped.
    token: u64,
    /// Stops it; `None` once it has ended.
    stop: Option<oneshot::Sender<()>>,
}

/// The checks that a run for `program` changes the answer of.
fn checks_of(program: Program) -> Vec<CheckId> {
    match program {
        Program::Git => vec![CheckId::Git],
        Program::Gh => vec![CheckId::GhInstalled, CheckId::GhSignedIn],
        Program::Glab => vec![CheckId::GlabInstalled, CheckId::GlabSignedIn],
        Program::Harness(harness) => vec![CheckId::Harness(harness)],
    }
}

fn invalid(field: &str) -> Failure {
    Failure::InvalidRequest {
        field: field.to_owned(),
    }
}

/// Starts `kind` for `program` the way `way` says → `Done`.
///
/// # Errors
///
/// `invalid_request` when the daemon doesn't do that (an Install off macOS,
/// Pi, a way the program hasn't) or one already runs for the program.
pub(crate) fn start(
    shared: &Arc<Shared>,
    program: Program,
    kind: FixKind,
    way: Way,
) -> Result<Response, Failure> {
    let job = Job::plan(program, kind, way, cfg!(target_os = "macos"))
        .ok_or_else(|| invalid("way: not offered for this program here"))?;
    Handle::try_current().map_err(|_| Failure::Internal)?;
    let (stop, stopped) = oneshot::channel();
    let token = {
        let mut inner = shared.settings.setup.lock();
        if inner
            .fixes
            .get(&program)
            .is_some_and(|slot| slot.run.is_active())
        {
            return Err(invalid("program: a run is already under way"));
        }
        inner.token += 1;
        let token = inner.token;
        inner.fixes.insert(
            program,
            Slot {
                run: FixRun {
                    program,
                    kind,
                    way,
                    state: job.first_state(),
                    details: Vec::new(),
                },
                token,
                stop: Some(stop),
            },
        );
        changed(shared, &mut inner);
        token
    };
    let weak = Arc::downgrade(shared);
    shared.tasks.clone().spawn(async move {
        let Some(shared) = weak.upgrade() else {
            return;
        };
        let sink = line_sink(&weak, program, token);
        let code = code_sink(&weak, program, token);
        let ended = job.run(&shared, sink, code, stopped).await;
        settle(&shared, program, token, ended);
    });
    Ok(Response::Done)
}

/// Stops `program`'s run, or clears the failure it left → `Done`.
///
/// A running job sees the stop and ends, and `settle` empties its slot. A
/// failed one runs nothing, so only its message goes.
///
/// # Errors
///
/// None: a program with no run has nothing to stop.
#[expect(
    clippy::unnecessary_wraps,
    reason = "settings_ops takes every owner's answer as a Result"
)]
pub(crate) fn stop(shared: &Arc<Shared>, program: Program) -> Result<Response, Failure> {
    let mut inner = shared.settings.setup.lock();
    let Some(slot) = inner.fixes.get_mut(&program) else {
        return Ok(Response::Done);
    };
    if let Some(stop) = slot.stop.take() {
        let _heard = stop.send(());
    } else if !slot.run.is_active() {
        inner.fixes.remove(&program);
        changed(shared, &mut inner);
    }
    Ok(Response::Done)
}

/// The sink that shows a run's one-time code, and the page to type it at.
fn code_sink(shared: &Weak<Shared>, program: Program, token: u64) -> CodeSink {
    let shared = Weak::clone(shared);
    Arc::new(move |code, url| {
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let mut inner = shared.settings.setup.lock();
        if let Some(slot) = inner
            .fixes
            .get_mut(&program)
            .filter(|slot| slot.token == token && slot.run.is_active())
        {
            slot.run.state = RunState::Code { code, url };
            changed(&shared, &mut inner);
        }
    })
}

/// The sink a run's program prints to: its lines go into the run's details,
/// and `gh`'s code into its state.
fn line_sink(shared: &Weak<Shared>, program: Program, token: u64) -> LineSink {
    let shared = Weak::clone(shared);
    Arc::new(move |line: &str| {
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let mut inner = shared.settings.setup.lock();
        let Some(slot) = inner
            .fixes
            .get_mut(&program)
            .filter(|slot| slot.token == token)
        else {
            return;
        };
        if !slot.run.is_active() {
            return;
        }
        slot.run.details.push(line.to_owned());
        let extra = slot.run.details.len().saturating_sub(DETAILS_KEPT);
        slot.run.details.drain(..extra);
        if program == Program::Gh
            && slot.run.kind == FixKind::SignIn
            && let Some((code, url)) = device_code(&slot.run.details)
        {
            slot.run.state = RunState::Code { code, url };
        }
        changed(&shared, &mut inner);
    })
}

/// What a run came to: the slot empties, or keeps the failure; the checks
/// run again either way.
fn settle(shared: &Arc<Shared>, program: Program, token: u64, ended: Ended) {
    {
        let mut inner = shared.settings.setup.lock();
        if inner
            .fixes
            .get(&program)
            .is_some_and(|slot| slot.token == token)
        {
            match ended {
                Ended::Done | Ended::Stopped => {
                    inner.fixes.remove(&program);
                }
                Ended::Failed {
                    message,
                    why,
                    lines,
                } => {
                    if let Some(slot) = inner.fixes.get_mut(&program) {
                        slot.run.state = RunState::Failed {
                            message,
                            why,
                            lines,
                        };
                        slot.stop = None;
                    }
                }
            }
            changed(shared, &mut inner);
        }
    }
    run(shared, Some(&checks_of(program)), true);
}

/// `gh auth login --web`'s one-time code and the address to enter it at,
/// from what it printed (stderr, without a terminal):
///
/// ```text
/// ! First copy your one-time code: ABCD-1234
/// Open this URL to continue in your web browser: https://github.com/login/device
/// ```
pub(super) fn device_code(lines: &[String]) -> Option<(String, String)> {
    let after = |marker: &str| {
        lines
            .iter()
            .find_map(|line| {
                line.split_once(marker)
                    .map(|(_, rest)| rest.trim().to_owned())
            })
            .filter(|value| !value.is_empty())
    };
    let code = after("First copy your one-time code:")?;
    let url = after("to continue in your web browser:")?;
    Some((code, url))
}

/// Every program's run, in order, for the report.
pub(super) fn runs(inner: &Inner) -> Vec<FixRun> {
    inner.fixes.values().map(|slot| slot.run.clone()).collect()
}

#[cfg(test)]
mod tests;
