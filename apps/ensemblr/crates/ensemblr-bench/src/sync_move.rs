//! `ensemblr-bench sync-move`: the phase-16 release-mode benchmark for a
//! real Workspace handover through two daemons and one loopback Sync server.

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use ensemblr_bench::{SYNC_MOVE_BUDGET, SyncMoveOptions};

use super::COULDNT;

/// Moves a Workspace with many changed files between two real daemons.
#[derive(Debug, Parser)]
#[command(name = "ensemblr-bench sync-move")]
struct Args {
    /// The release-mode `ensemblr-daemon` binary.
    #[arg(long)]
    daemon: PathBuf,
    /// The fake Harness's scripts directory.
    #[arg(long)]
    scripts: PathBuf,
    /// How many paths the Workspace changes, including its README.
    #[arg(long, default_value_t = 1000)]
    files: usize,
    /// Where the temporary directory goes (default `/var/tmp`).
    #[arg(long)]
    root: Option<PathBuf>,
    /// Keeps the temporary root after a passing run too.
    #[arg(long)]
    keep: bool,
}

/// Runs the benchmark: 0 within budget, 1 on a miss, 2 when it could not
/// measure.
pub(crate) fn main() -> ExitCode {
    let mut output = io::stdout();
    let mut errors = io::stderr();
    run(&mut output, &mut errors)
}

fn run(output: &mut dyn io::Write, errors: &mut dyn io::Write) -> ExitCode {
    match try_run(output, errors) {
        Ok(exit) => exit,
        Err(error) => couldnt(errors, error.as_ref()),
    }
}

fn try_run(
    output: &mut dyn io::Write,
    errors: &mut dyn io::Write,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let args = Args::parse_from(std::env::args_os().skip(1));
    let options = options(args)?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let report = runtime.block_on(ensemblr_bench::run_sync_move(options))?;
    let seconds = report.elapsed.as_secs_f64();
    writeln!(
        output,
        "| measure | value | budget |\n|---|---|---|\n| sync_move_{} | {seconds:.2} s | ≤ {} s |",
        report.files,
        SYNC_MOVE_BUDGET.as_secs()
    )?;
    if let Some(root) = &report.root {
        writeln!(errors, "sync move root: {}", root.display())?;
    }
    if report.passes() {
        Ok(ExitCode::SUCCESS)
    } else {
        writeln!(
            errors,
            "sync_move_{} missed its budget: {seconds:.2} s",
            report.files
        )?;
        Ok(ExitCode::FAILURE)
    }
}

fn couldnt(errors: &mut dyn io::Write, error: &dyn std::fmt::Display) -> ExitCode {
    if writeln!(errors, "ensemblr-bench sync-move: {error}").is_err() {
        // There is no remaining diagnostic channel; the exit code still says
        // the benchmark could not measure.
        return ExitCode::from(COULDNT);
    }
    ExitCode::from(COULDNT)
}

/// Makes CLI paths absolute before the library validates them.
fn options(args: Args) -> io::Result<SyncMoveOptions> {
    Ok(SyncMoveOptions {
        daemon: std::path::absolute(args.daemon)?,
        scripts: std::path::absolute(args.scripts)?,
        files: args.files,
        root: args.root,
        keep: args.keep,
    })
}
