//! Ensemblr's app for Linux and macOS: GPUI with `gpui-component` (ADR
//! 0105, 0116; Concierge ADR 0005, 0063), a thin client of the daemon
//! through `ensemblr-client`. Everything it shows comes from the daemon; it
//! keeps only view state (ADR 0105) and decides nothing itself.
//!
//! It wears Concierge's frame (ADR 0119, `docs/plan/ensemblr/design-language.md`)
//! from `ensemblr-ui`, and keeps itself in reach with no window open
//! through `ensemblr-desktop`.
//!
//! - `app`: the start (logging, the single instance, the runtime, GPUI,
//!   the theme, keys, menus, the tray, the Main window), the window's
//!   options, and quitting.
//! - `command`: the command table every menu, key and, from phase 15, the
//!   palette come from (ADR 0116; Ensemblr 0.2 ADR 0046).
//! - `model`: what the UI shows, as plain data folded from the daemon's
//!   answers. No GPUI, no I/O.
//! - `state`: GPUI entities that keep the model current through the
//!   client, and the app's own view state, kept between runs.
//! - `strings`: every word the UI shows, one function per area, one arm
//!   per code (ADR 0115).
//! - `ui`: the views.
//! - `runtime`: the tokio runtime the client and the tray run on.
//!
//! Phase 7's contracts (`/tmp/tsc312/plans/phase-07-contracts.md` while it
//! is built) say which Builder owns which file.
#![expect(
    dead_code,
    reason = "phase 7 step 0: the skeleton the Builders fill; the lead removes this once all three are merged"
)]

mod app;
mod command;
mod model;
mod runtime;
mod state;
mod strings;
mod ui;

use std::process::ExitCode;

fn main() -> ExitCode {
    app::run()
}
