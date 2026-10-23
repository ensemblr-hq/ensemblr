//! `ensemblr`, the terminal client of the Ensemblr daemon:
//! `ensemblr project add|list|remove`, `ensemblr workspace
//! create|list|rename|archive|restore|delete` and `ensemblr daemon
//! start|stop|logs`, with `--json` on every listing (phase 4, Builder B).
//! Answers go to standard output, everything else to standard error.

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::FAILURE
}
