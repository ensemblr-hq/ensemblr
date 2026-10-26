//! Builder B (phase 16): the file mechanics Concierge's daemon and
//! Ensemblr's share, moved from Concierge's `sync/files/disk.rs` and the
//! stateless half of `transcript.rs`: opening without following links,
//! temporary files beside their target (each app names its own prefix),
//! paths kept inside a folder, hashing, and a transcript's append-only
//! parts. Concierge's Task and store glue stays in its daemon.
