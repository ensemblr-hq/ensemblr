//! The `ensemblr` skill's plugin (phase 12's §6; Builder C): every file of
//! the Claude Code plugin directory the daemon stages, content-hashed, for
//! `SpawnSettings::skills` (Builder A stages them). Nothing is installed
//! into the user's own setup (Ensemblr 0.2 ADR 0053).

/// Each file, by its path inside the plugin directory, and its contents.
pub const FILES: &[(&str, &str)] = &[];
