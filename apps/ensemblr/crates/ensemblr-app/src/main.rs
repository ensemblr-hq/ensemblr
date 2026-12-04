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

mod app;
mod askpass;
mod command;
mod model;
mod runtime;
mod state;
mod strings;
mod ui;

use std::process::ExitCode;

/// jemalloc, not the system's malloc: glibc's kept the memory GPUI's
/// background threads freed in an arena each, and the app's RSS reached
/// 1.1 GB over the bench while its live heap peaked at 300 MB (ADR 0120).
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

/// jemalloc's options, which it reads from this symbol when it starts: one
/// arena for every thread, as the daemon's, and on Linux a thread that
/// returns freed pages while the app sits idle (ADR 0118, 0120).
#[cfg(target_os = "linux")]
#[expect(
    unsafe_code,
    reason = "jemalloc finds its options under this exported C name"
)]
#[unsafe(export_name = "_rjem_malloc_conf")]
static MALLOC_CONF: &[u8; 33] = b"narenas:1,background_thread:true\0";

/// jemalloc's options: one arena for every thread (ADR 0118, 0120). Its
/// background thread is Linux's only.
#[cfg(not(target_os = "linux"))]
#[expect(
    unsafe_code,
    reason = "jemalloc finds its options under this exported C name"
)]
#[unsafe(export_name = "_rjem_malloc_conf")]
static MALLOC_CONF: &[u8; 10] = b"narenas:1\0";

/// Starts the app, forwarding old macOS CLI invocations and answering SSH
/// askpass requests before claiming the app's single instance.
fn main() -> ExitCode {
    #[cfg(target_os = "macos")]
    if let Err(error) = exec_legacy_cli() {
        eprintln!("ensemblr: could not start ensemblr-cli: {error}");
        return ExitCode::FAILURE;
    }
    if askpass::wanted() {
        return askpass::run();
    }
    tree_sitter_in_jemalloc();
    app::run()
}

/// Replaces a legacy CLI invocation with the bundled CLI, preserving its arguments.
///
/// # Errors
/// Returns an error if the bundle path cannot be resolved or if exec fails.
#[cfg(target_os = "macos")]
fn exec_legacy_cli() -> std::io::Result<()> {
    use std::os::unix::process::CommandExt as _;

    let mut args = std::env::args_os();
    if !args.next().as_deref().is_some_and(is_legacy_cli_name) {
        return Ok(());
    }

    let executable = std::env::current_exe()?;
    let executable = ensemblr_update::mac::resolved_macos_executable(&executable)
        .ok_or_else(|| std::io::Error::other("could not resolve the app executable path"))?
        .canonicalize()?;
    Err(
        std::process::Command::new(executable.with_file_name("ensemblr-cli"))
            .args(args)
            .exec(),
    )
}

/// Returns whether `argv0` names the former bundled CLI exactly.
#[cfg(target_os = "macos")]
fn is_legacy_cli_name(argv0: &std::ffi::OsStr) -> bool {
    std::path::Path::new(argv0).file_name() == Some("ensemblr".as_ref())
}

/// Distinguishes old CLI invocations from the app and its current CLI.
#[cfg(all(test, target_os = "macos"))]
#[test]
fn legacy_cli_name_is_case_sensitive() {
    assert!(is_legacy_cli_name("ensemblr".as_ref()));
    assert!(is_legacy_cli_name(
        "/Applications/Ensemblr.app/Contents/MacOS/ensemblr".as_ref()
    ));
    assert!(!is_legacy_cli_name(
        "/Applications/Ensemblr.app/Contents/MacOS/Ensemblr".as_ref()
    ));
    assert!(!is_legacy_cli_name("ensemblr-cli".as_ref()));
}

/// tree-sitter allocates through C's malloc unless told otherwise, and its
/// parses on GPUI's background threads left glibc an arena of retained
/// pages each: the app's RSS held 300 MB that jemalloc never saw (ADR 0120).
/// Its allocations go to jemalloc too, set before anything parses, so
/// nothing tree-sitter frees was allocated by the other.
#[expect(
    unsafe_code,
    reason = "tree-sitter's allocator is a C global, set once before any parse"
)]
fn tree_sitter_in_jemalloc() {
    // SAFETY: first thing in `main`, before any thread or tree-sitter object
    // exists; jemalloc's four functions have the signatures tree-sitter's
    // hooks take, and free what the other three allocate.
    unsafe {
        tree_sitter::set_allocator(
            Some(tikv_jemalloc_sys::malloc),
            Some(tikv_jemalloc_sys::calloc),
            Some(tikv_jemalloc_sys::realloc),
            Some(tikv_jemalloc_sys::free),
        );
    }
}
