//! Drives the user's own `claude` CLI over stream-json (ADR 0001).
//!
//! One long-lived `claude -p --input-format stream-json --output-format
//! stream-json` child per Task. The control protocol is reverse-read from the
//! TypeScript SDK and drifts between CLI releases, so it stays behind a small
//! backend trait and nothing outside this crate parses its messages.
