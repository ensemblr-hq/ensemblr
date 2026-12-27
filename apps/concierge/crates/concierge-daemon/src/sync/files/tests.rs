//! Tests of the sync of files: Machines that are daemons' worth of store,
//! layout and Sync server session, all in this process, with the events one
//! writes carried to the other the way a sync round does.

mod folders;
mod project;
mod scratch;
pub(in crate::sync::files) mod support;
mod transcript;
