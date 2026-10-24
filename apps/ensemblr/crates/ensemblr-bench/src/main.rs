//! `ensemblr-bench --daemon PATH --scripts DIR [options]`: see the
//! library's docs. Exits 0 when every budget passes, 1 on a miss (one
//! stderr line each), 2 when it couldn't measure.

use std::process::ExitCode;

fn main() -> ExitCode {
    eprintln!("ensemblr-bench: not built yet (phase 5, part C)");
    ExitCode::from(2)
}
