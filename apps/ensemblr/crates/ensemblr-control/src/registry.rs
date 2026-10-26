//! The origins' registry (phase 12's §3.5; Builder A): mints a token per
//! Harness process and per Workspace's terminals, resolves a request's
//! bearer token to its [`crate::origin::Origin`], and releases them when
//! the process exits or the Workspace is archived. In memory only.

/// Every live token and whom it stands for.
#[derive(Debug, Default)]
pub struct Registry {}
