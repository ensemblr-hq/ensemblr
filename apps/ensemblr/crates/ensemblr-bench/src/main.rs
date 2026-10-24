//! `ensemblr-bench --daemon PATH --scripts DIR [options]`: see the
//! library's docs. Exits 0 when every budget passes, 1 on a miss (one
//! stderr line each), 2 when it couldn't measure.

use std::process::ExitCode;

/// When it couldn't measure.
const COULDNT: u8 = 2;

#[cfg(not(target_os = "linux"))]
fn main() -> ExitCode {
    eprintln!("ensemblr-bench: the bench runs on Linux only for now");
    ExitCode::from(COULDNT)
}

#[cfg(target_os = "linux")]
fn main() -> ExitCode {
    linux::main()
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::PathBuf;
    use std::process::ExitCode;
    use std::time::Duration;

    use clap::{Parser, ValueEnum};
    use ensemblr_bench::{Options, Scenario};

    use super::COULDNT;

    /// ADR 0108's 50-agent scenario against an Ensemblr daemon, measured
    /// against its budgets.
    #[derive(Debug, Parser)]
    #[command(version)]
    struct Cli {
        /// The `ensemblr-daemon` binary.
        #[arg(long)]
        daemon: PathBuf,
        /// The fake's scripts: `apps/ensemblr/bench/scripts`.
        #[arg(long)]
        scripts: PathBuf,
        /// The scenario.
        #[arg(long, value_enum, default_value_t = Shape::Full)]
        scenario: Shape,
        /// Seconds of measured load, instead of the scenario's.
        #[arg(long)]
        load_secs: Option<u64>,
        /// Seconds of measured idle, instead of the scenario's.
        #[arg(long)]
        idle_secs: Option<u64>,
        /// The 30-minute soak, which also judges RSS growth.
        #[arg(long)]
        soak: bool,
        /// How much faster than real time the fake plays.
        #[arg(long, default_value_t = 1.0)]
        rate: f64,
        /// The fake's seed.
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// The fake's slow mode, which must miss the latency budget.
        #[arg(long)]
        slow: bool,
        /// Records a flamegraph of the daemon under load into this SVG.
        #[arg(long)]
        flamegraph: Option<PathBuf>,
        /// Where the temporary root goes (default `/var/tmp`).
        #[arg(long)]
        root: Option<PathBuf>,
        /// Keeps the temporary root after a pass too.
        #[arg(long)]
        keep: bool,
        /// Where `report.json` and `report.md` go.
        #[arg(long, default_value = "target/bench")]
        out: PathBuf,
        /// The display's refresh rate, when the machine can't tell.
        #[arg(long)]
        refresh_hz: Option<f64>,
        /// `ensemblr-app` built with `--features bench`: adds the app's
        /// measures, in a window on this desktop (phase 7).
        #[arg(long)]
        app: Option<PathBuf>,
    }

    #[derive(Debug, Clone, Copy, ValueEnum)]
    enum Shape {
        /// ADR 0108's: 50 Sessions in 10 Workspaces.
        Full,
        /// The gate test's: 10 Sessions in 2 Workspaces, 3 seconds.
        Gate,
    }

    pub(super) fn main() -> ExitCode {
        let cli = Cli::parse();
        let options = match options(cli) {
            Ok(options) => options,
            Err(error) => return couldnt(&error),
        };
        // The client gets its own two workers, as the plan has it.
        let runtime = match tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
        {
            Ok(runtime) => runtime,
            Err(error) => return couldnt(&error),
        };
        let report = match runtime.block_on(ensemblr_bench::run(options)) {
            Ok(report) => report,
            Err(error) => return couldnt(&error),
        };
        println!("{}", report.markdown());
        let misses = report.misses();
        for miss in &misses {
            eprintln!("{miss}");
        }
        if misses.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }

    fn couldnt(error: &dyn std::fmt::Display) -> ExitCode {
        eprintln!("ensemblr-bench: {error}");
        ExitCode::from(COULDNT)
    }

    /// The options `cli` asks for, its paths made absolute.
    fn options(cli: Cli) -> std::io::Result<Options> {
        Ok(Options {
            daemon: std::path::absolute(cli.daemon)?,
            scripts: std::path::absolute(cli.scripts)?,
            scenario: match cli.scenario {
                Shape::Full => Scenario::FULL,
                Shape::Gate => Scenario::GATE,
            },
            load: cli.load_secs.map(Duration::from_secs),
            idle: cli.idle_secs.map(Duration::from_secs),
            soak: cli.soak,
            rate: cli.rate,
            seed: cli.seed,
            slow: cli.slow,
            flamegraph: cli.flamegraph.map(std::path::absolute).transpose()?,
            root: cli.root,
            keep: cli.keep,
            out: cli.out,
            refresh_hz: cli.refresh_hz,
            app: cli.app.map(std::path::absolute).transpose()?,
        })
    }
}
