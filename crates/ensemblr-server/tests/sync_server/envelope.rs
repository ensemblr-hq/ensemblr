//! Events as a Machine sends them: an envelope the server reads and a
//! payload it doesn't (ADR 0098). Concierge's events, sealed as its daemon
//! sends them, are in `concierge-daemon`'s `server_compat` tests.

pub(crate) use ensemblr_server::testing::{opaque, scope};
