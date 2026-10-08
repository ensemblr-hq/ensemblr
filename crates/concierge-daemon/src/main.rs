//! The headless daemon (ADR 0003).
//!
//! Owns every Task, every `claude` child process, the Automation scheduler
//! and storage. Runs as a launchd agent on macOS and a systemd user unit on
//! Linux; the UIs connect to it over a local socket.

fn main() {}
