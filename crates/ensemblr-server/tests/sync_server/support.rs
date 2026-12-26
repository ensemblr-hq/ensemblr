//! A server started in this process, and what the tests ask it: the
//! crate's `testing` module, and the binary that only these tests can run.

use std::process::{Command, Output};

use ensemblr_base::MachineId;
use ensemblr_sync::wire::{Held, MachineToken, PullRequest, Pulled};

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

/// Pulls what `server` has for the Machine holding `token`, which saw
/// removals up to `removed_after` and holds each Machine of `holds` up to
/// the sequence beside it, and answers with the page.
///
/// # Panics
///
/// When the server refuses the pull.
#[expect(clippy::unwrap_used, reason = "a refused pull should fail the test")]
pub(crate) fn pull(
    server: &TestServer,
    token: &MachineToken,
    removed_after: Option<u64>,
    holds: &[(MachineId, u64)],
) -> Pulled {
    let holds = holds
        .iter()
        .map(|&(machine, sequence)| Held { machine, sequence })
        .collect();
    server
        .run(server.client().pull(
            token,
            &PullRequest {
                holds,
                shared_applied: None,
                removed_after,
            },
        ))
        .unwrap()
}
