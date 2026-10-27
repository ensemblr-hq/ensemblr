//! The setup script's fingerprint (Ensemblr 0.2 ADR 0034): the command and
//! the dependency lockfiles a worktree declares. While it is unchanged the
//! setup script doesn't run again. It tracks declared dependencies, not
//! what is installed: deleting `node_modules` doesn't trigger setup.

use sha2::{Digest, Sha256};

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
///
/// The digest covers `ensemblr-setup-v1\0`, the command and `\0`, then per
/// lockfile its name, `\0`, its length as a big-endian `u64` and its bytes,
/// so no two inputs run together. Names not in [`LOCKFILES`] don't count.
#[must_use]
pub fn fingerprint(command: &str, present: &[(&str, &[u8])]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"ensemblr-setup-v1\0");
    hasher.update(command.as_bytes());
    hasher.update(b"\0");
    let lockfiles = LOCKFILES
        .iter()
        .filter_map(|name| present.iter().find(|(given, _)| given == name));
    for (name, bytes) in lockfiles {
        hasher.update(name.as_bytes());
        hasher.update(b"\0");
        hasher.update((bytes.len() as u64).to_be_bytes());
        hasher.update(bytes);
    }
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::fingerprint;

    const COMMAND: &str = "bun ci";

    #[test]
    fn the_order_lockfiles_come_in_doesnt_matter() {
        let forward = fingerprint(COMMAND, &[("Cargo.lock", b"a"), ("bun.lock", b"b")]);
        let backward = fingerprint(COMMAND, &[("bun.lock", b"b"), ("Cargo.lock", b"a")]);

        assert_eq!(forward, backward);
    }

    #[test]
    fn another_command_changes_it() {
        let lockfiles: &[(&str, &[u8])] = &[("Cargo.lock", b"a")];

        assert_ne!(
            fingerprint(COMMAND, lockfiles),
            fingerprint("bun install", lockfiles)
        );
    }

    #[test]
    fn an_edited_added_or_removed_lockfile_changes_it() {
        let before = fingerprint(COMMAND, &[("Cargo.lock", b"a")]);

        assert_ne!(before, fingerprint(COMMAND, &[("Cargo.lock", b"b")]));
        assert_ne!(
            before,
            fingerprint(COMMAND, &[("Cargo.lock", b"a"), ("go.sum", b"")])
        );
        assert_ne!(before, fingerprint(COMMAND, &[]));
    }

    #[test]
    fn a_file_that_isnt_a_lockfile_doesnt_count() {
        assert_eq!(
            fingerprint(COMMAND, &[("Cargo.lock", b"a"), ("README.md", b"x")]),
            fingerprint(COMMAND, &[("Cargo.lock", b"a")])
        );
    }

    #[test]
    fn bytes_cant_move_between_the_command_and_a_lockfile() {
        assert_ne!(
            fingerprint("a", &[("Cargo.lock", b"bc")]),
            fingerprint("ab", &[("Cargo.lock", b"c")])
        );
    }
}
