//! Builder A: an event as it goes to the server and comes back (ADR 0098):
//! the envelope the server reads (the Subject's id in `task` and `scope`,
//! the key id `<kind>@<epoch>`, `starts_task` for a Workspace's `Created`,
//! the Collaborator fields, every blob [`ensemblr_core::sync::SyncEvent::blobs`]
//! names) and the payload sealed under the Subject's key.
