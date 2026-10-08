//! Runs the whole `claude` process inside an OS sandbox scoped to a Task's
//! Access level (ADR 0004).
//!
//! bubblewrap or Landlock on Linux, Seatbelt (`sandbox-exec`) on macOS. Each
//! platform's profiles live in their own module behind
//! `#[cfg(target_os = "...")]`; the public API is the same on both.
