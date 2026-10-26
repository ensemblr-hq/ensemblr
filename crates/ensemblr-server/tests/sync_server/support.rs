//! A server started in this process, and what the tests ask it: the
//! crate's `testing` module, and the binary that only these tests can run.

use std::process::{Command, Output};

pub(crate) use ensemblr_server::testing::{
    Answer, PUSH_INTERVAL, PushSocket, TestServer, Web, address, assert_none, machine,
};

/// Runs the `concierge-server` binary against a test server's database.
pub(crate) trait Cli {
    fn cli(&self, args: &[&str]) -> Output;
}

impl Cli for TestServer {
    #[expect(
        clippy::unwrap_used,
        reason = "a binary that doesn't start should fail the test"
    )]
    fn cli(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_concierge-server"))
            .arg("--config")
            .arg(self.config_file())
            .args(args)
            .output()
            .unwrap()
    }
}
