//! `concierge-computer-use-mcp`: the MCP server `claude` starts over stdio
//! for a Task that holds Computer use (ADR 0022).
//!
//! The daemon attaches it with `--mcp-config` and sets
//! `CONCIERGE_CU_SOCKET`, `CONCIERGE_CU_TASK` and `CONCIERGE_CU_TOKEN`. It
//! captures and injects nothing: each tool call goes to the daemon over
//! that socket, and the daemon asks the user, shows the overlay, holds the
//! session and answers. `--version` prints the version, for packaging.

use std::env;
use std::io::{self, Write as _};
use std::process::ExitCode;

use concierge_computer_use::{Forwarder, McpServer};
use tokio::io::BufReader;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if env::args_os()
        .nth(1)
        .is_some_and(|argument| argument == "--version")
    {
        let version = concat!("concierge-computer-use-mcp ", env!("CARGO_PKG_VERSION"));
        return match writeln!(io::stdout().lock(), "{version}") {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    let forwarder = match Forwarder::from_env() {
        Ok(forwarder) => forwarder,
        Err(error) => {
            eprintln!("concierge-computer-use-mcp: {error}");
            return ExitCode::FAILURE;
        }
    };
    let server = McpServer::new(forwarder);
    match server
        .serve(BufReader::new(tokio::io::stdin()), tokio::io::stdout())
        .await
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("concierge-computer-use-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}
