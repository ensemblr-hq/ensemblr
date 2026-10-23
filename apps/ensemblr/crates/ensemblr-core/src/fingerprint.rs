//! The setup script's fingerprint (Ensemblr 0.2 ADR 0034): the command and
//! the dependency lockfiles a worktree declares. While it is unchanged the
//! setup script doesn't run again. It tracks declared dependencies, not
//! what is installed: deleting `node_modules` doesn't trigger setup.

/// The lockfiles that count, at the worktree's root, in this order. This
/// crate's own list, across ecosystems.
pub const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
    "deno.lock",
    "Cargo.lock",
    "poetry.lock",
    "uv.lock",
    "Pipfile.lock",
    "pdm.lock",
    "go.sum",
    "Gemfile.lock",
    "composer.lock",
    "mix.lock",
    "pubspec.lock",
    "Package.resolved",
    "Podfile.lock",
    "gradle.lockfile",
    "packages.lock.json",
    "flake.lock",
];

/// SHA-256 of `command` and the `present` lockfiles, each a name from
/// [`LOCKFILES`] with its raw bytes, taken in [`LOCKFILES`] order whatever
/// order they come in.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn fingerprint(command: &str, present: &[(&str, &[u8])]) -> [u8; 32] {
    let _ = (command, present);
    unimplemented!()
}
