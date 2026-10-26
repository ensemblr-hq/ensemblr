//! What the compute queue holds (phase 12's §4): a tolerant lex; the
//! wrappers `env`, `time`, `nice`, `sudo`, `timeout` stripped; the runners
//! `bunx`, `npx`, `pnpm dlx`, `python -m` unwrapped; package-manager
//! scripts normalised to `run <script>`; `bash -c`, `sh -c` and `nix
//! develop -c` recursed into; then the built-in list, the user's
//! `extraPatterns`, and `exemptPatterns`, which win. A pattern is a token
//! prefix with `*` inside a token.

use ensemblr_core::queue::QueueSettings;

/// A command the queue holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeavyMatch {
    /// What matched, as the queue's panel labels the job: `cargo test`,
    /// `run build`.
    pub label: String,
}

/// Whether `command` is heavy under `settings`. A disabled queue holds
/// nothing.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 11 step 0: Builder A implements"
)]
pub fn heavy(command: &str, settings: &QueueSettings) -> Option<HeavyMatch> {
    let _ = (command, settings);
    unimplemented!("phase 11, Builder A")
}
