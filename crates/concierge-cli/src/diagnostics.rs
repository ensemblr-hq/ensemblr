//! `concierge diagnostics`: the daemon's report, as text for a bug report
//! (ADR 0036).

use concierge_client::Client;
use concierge_client::report::{Report, Section, daemon_sections};

use crate::{CliError, out, render};

/// What the report is called.
const TITLE: &str = "Concierge diagnostics";

/// Prints the CLI's own version, then everything the daemon says about
/// itself and this machine, in the same lines the UIs copy.
pub(crate) async fn diagnostics(client: &Client) -> Result<(), CliError> {
    let diagnostics = client.diagnostics().await?;
    let mut report = Report::new(TITLE);
    report.push(Section::new("CLI").row("Version", env!("CARGO_PKG_VERSION")));
    report.extend(daemon_sections(&diagnostics, render::now_millis()));
    out(&report.to_text());
    Ok(())
}
