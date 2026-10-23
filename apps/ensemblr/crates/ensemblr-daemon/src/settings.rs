//! A worktree's `.ensemblr/settings.toml` read through
//! `ensemblr_core::settings`, the layers assembled for it, and the writers
//! of `[scripts]` and `[infisical]`, which touch only a live Workspace's
//! worktree, never the Project's own checkout (phase 4, Builder C).
