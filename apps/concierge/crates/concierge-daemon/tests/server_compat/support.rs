//! A Sync server started in this process, from `ensemblr-server`'s
//! `testing` feature.

pub(crate) use ensemblr_server::testing::{TestServer, address, assert_none, machine};
