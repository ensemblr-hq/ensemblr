//! The `ensemblr` skill's plugin (phase 12's §6; Builder C): every file of
//! the Claude Code plugin directory the daemon stages, content-hashed, for
//! `SpawnSettings::skills` (Builder A stages them). Pi loads the same
//! directory's `skills/ensemblr` with `--skill`. Nothing is installed into
//! the user's own setup (Ensemblr 0.2 ADR 0053).
//!
//! The skill names each control tool bare (`ensemblr_<name>`), as Pi holds
//! them, and says that Claude Code, Codex and Muse Code prefix them; its
//! `settings.toml` keys are held to `apps/ensemblr/schemas` by
//! `tests/playbooks.rs`.

/// Each file, by its path inside the plugin directory, and its contents.
pub const FILES: &[(&str, &str)] = &[
    (
        ".claude-plugin/plugin.json",
        include_str!("../assets/plugin/.claude-plugin/plugin.json"),
    ),
    (
        "skills/ensemblr/SKILL.md",
        include_str!("../assets/plugin/skills/ensemblr/SKILL.md"),
    ),
    (
        "skills/ensemblr/references/control-tools.md",
        include_str!("../assets/plugin/skills/ensemblr/references/control-tools.md"),
    ),
    (
        "skills/ensemblr/references/settings-toml.md",
        include_str!("../assets/plugin/skills/ensemblr/references/settings-toml.md"),
    ),
    (
        "skills/ensemblr/references/workspaces-and-git.md",
        include_str!("../assets/plugin/skills/ensemblr/references/workspaces-and-git.md"),
    ),
];
