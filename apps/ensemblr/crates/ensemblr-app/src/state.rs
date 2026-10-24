//! GPUI entities that keep the model current through `ensemblr-client`
//! and send the user's requests to the daemon; they decide nothing. Each
//! module is one part's (phase 7: B `app`, `workspace`, `board`,
//! `fake_daemon` for tests; A `layout`).

pub(crate) mod app;
pub(crate) mod board;
#[cfg(test)]
pub(crate) mod fake_daemon;
pub(crate) mod layout;
pub(crate) mod workspace;
