//! `just bench-profile`'s flamegraph: `perf record` on the daemon while
//! the load runs, then `flamegraph` (cargo-flamegraph) over its data.
//! Release builds have no frame pointers, hence DWARF unwinding; at
//! `perf_event_paranoid` 2 it samples user space only.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::BenchError;
use crate::setup::{command, setup_failed};

/// The longest recording: DWARF stacks make big files.
const LONGEST: Duration = Duration::from_secs(20);

/// A `perf record` running.
#[derive(Debug)]
pub(crate) struct Recording {
    perf: tokio::process::Child,
    data: PathBuf,
    log: PathBuf,
}

/// Starts recording the process `pid` for `load`, at most [`LONGEST`],
/// into `out/perf.data`; perf's output goes to `out/perf.log`.
pub(crate) fn record(pid: u32, load: Duration, out: &Path) -> Result<Recording, BenchError> {
    let data = out.join("perf.data");
    let log = out.join("perf.log");
    let unwritable = |error: std::io::Error| setup_failed(&log.display().to_string(), &error);
    let output = File::create(&log).map_err(unwritable)?;
    let errors = output.try_clone().map_err(unwritable)?;
    let mut perf = command("perf");
    perf.args(["record", "-F", "499", "--call-graph", "dwarf,16384", "-p"])
        .arg(pid.to_string())
        .arg("-o")
        .arg(&data)
        .args(["--", "sleep"])
        .arg(load.min(LONGEST).as_secs().max(1).to_string())
        .stdout(output)
        .stderr(errors);
    let perf = tokio::process::Command::from(perf)
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| BenchError::Setup(format!("perf, from `nix develop`: {error}")))?;
    Ok(Recording { perf, data, log })
}

impl Recording {
    /// Waits for the recording to end, and draws it into `svg`.
    pub(crate) async fn draw(mut self, svg: &Path) -> Result<(), BenchError> {
        let status = self
            .perf
            .wait()
            .await
            .map_err(|error| BenchError::Run(format!("perf: {error}")))?;
        if !status.success() {
            return Err(BenchError::Run(format!(
                "perf record failed ({status}); see {}",
                self.log.display()
            )));
        }
        let mut flamegraph = command("flamegraph");
        flamegraph
            .arg("--perfdata")
            .arg(&self.data)
            .arg("-o")
            .arg(svg);
        let output = tokio::process::Command::from(flamegraph)
            .output()
            .await
            .map_err(|error| BenchError::Run(format!("flamegraph, from `nix develop`: {error}")))?;
        if output.status.success() {
            return Ok(());
        }
        Err(BenchError::Run(format!(
            "flamegraph failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}
