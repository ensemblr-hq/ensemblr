//! `ensemblr-bench --daemon PATH --scripts DIR [options]`: see the
//! library's docs. Exits 0 when every budget passes, 1 on a miss (one
//! stderr line each), 2 when it couldn't measure.
//!
//! `ensemblr-bench print-lines [--per-second N] [--stamp-every N]` is the
//! run script the bench's terminals run (phase 9).

use std::process::ExitCode;

/// When it couldn't measure.
const COULDNT: u8 = 2;

fn main() -> ExitCode {
    cli::main()
}

/// `ensemblr-bench checkpoint …` (phase 11).
#[cfg(target_os = "linux")]
mod checkpoint;

mod cli {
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
    #[expect(
        clippy::struct_excessive_bools,
        reason = "each is one independent switch of the command line"
    )]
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
        /// Seconds of warm-up, instead of the scenario's.
        #[arg(long)]
        warm_up_secs: Option<u64>,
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
        /// Adds the Concierge load: a poller on the Bridge token and 50
        /// agents messaging it once a minute (phase 13).
        #[arg(long)]
        concierge: bool,
        /// Leaves the second Environment out of an app run (phase 19, B9).
        #[arg(long)]
        no_second_environment: bool,
    }

    /// The bench's terminals' run script: stamped, coloured lines on a
    /// fixed schedule, until its terminal goes.
    #[derive(Debug, Parser)]
    #[command(name = "ensemblr-bench print-lines")]
    struct PrintLines {
        /// Lines a second.
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=10_000))]
        per_second: u32,
        /// Stamp every this many lines; 0 stamps none.
        #[arg(long, default_value_t = 5)]
        stamp_every: u32,
    }

    #[derive(Debug, Clone, Copy, ValueEnum)]
    enum Shape {
        /// ADR 0108's: 50 Sessions in 10 Workspaces.
        Full,
        /// The gate test's: 10 Sessions in 2 Workspaces, 3 seconds.
        Gate,
    }

    pub(super) fn main() -> ExitCode {
        if std::env::args_os()
            .nth(1)
            .is_some_and(|first| first == "print-lines")
        {
            let printer = PrintLines::parse_from(std::env::args_os().skip(1));
            // A write fails once its terminal is gone, which ends it.
            let _gone = ensemblr_bench::print_lines(printer.per_second, printer.stamp_every);
            return ExitCode::SUCCESS;
        }
        if std::env::args_os()
            .nth(1)
            .is_some_and(|word| word == "checkpoint")
        {
            return checkpoint();
        }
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

    #[cfg(target_os = "linux")]
    fn checkpoint() -> ExitCode {
        super::checkpoint::main()
    }

    #[cfg(not(target_os = "linux"))]
    fn checkpoint() -> ExitCode {
        couldnt(&"checkpoint runs on Linux only")
    }

    /// The options `cli` asks for, its paths made absolute.
    fn options(cli: Cli) -> std::io::Result<Options> {
        #[cfg(target_os = "macos")]
        if cli.flamegraph.is_some() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "flamegraphs run on Linux only",
            ));
        }
        Ok(Options {
            daemon: std::path::absolute(cli.daemon)?,
            scripts: std::path::absolute(cli.scripts)?,
            scenario: match cli.scenario {
                Shape::Full => Scenario::FULL,
                Shape::Gate => Scenario::GATE,
            },
            warm_up: cli.warm_up_secs.map(Duration::from_secs),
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
            printer: Some(std::env::current_exe()?),
            concierge: cli.concierge,
            no_second: cli.no_second_environment,
        })
    }

    #[cfg(test)]
    mod tests {
        use std::time::Duration;

        use clap::Parser;

        use super::{Cli, options};

        #[test]
        fn the_cli_maps_the_warm_up_override() {
            let cli = Cli::try_parse_from([
                "ensemblr-bench",
                "--daemon",
                "/x/ensemblr-daemon",
                "--scripts",
                "/x/scripts",
                "--warm-up-secs",
                "60",
            ])
            .unwrap();
            let options = options(cli).unwrap();

            assert_eq!(options.warm_up, Some(Duration::from_secs(60)));
        }

        #[test]
        fn the_second_environment_is_left_out_on_request() {
            let base = ["ensemblr-bench", "--daemon", "/x/d", "--scripts", "/x/s"];
            let with = options(Cli::try_parse_from(base).unwrap()).unwrap();
            let without = options(
                Cli::try_parse_from(base.into_iter().chain(["--no-second-environment"])).unwrap(),
            )
            .unwrap();

            assert!(!with.no_second);
            assert!(without.no_second);
        }

        #[cfg(target_os = "macos")]
        #[test]
        fn a_flamegraph_is_refused_before_the_mac_benchmark_starts() {
            let cli = Cli::try_parse_from([
                "ensemblr-bench",
                "--daemon",
                "/x/ensemblr-daemon",
                "--scripts",
                "/x/scripts",
                "--flamegraph",
                "/x/flamegraph.svg",
            ])
            .unwrap();

            let error = options(cli).unwrap_err();

            assert_eq!(error.to_string(), "flamegraphs run on Linux only");
        }
    }
}
