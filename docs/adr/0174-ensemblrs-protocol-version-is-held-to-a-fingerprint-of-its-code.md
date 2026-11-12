# Ensemblr's protocol version is held to a fingerprint of its code

Ensemblr's handshake welcomes a client only on the daemon's own `PROTOCOL_VERSION`, and `ensemblr-protocol` says any change to a message after the handshake raises it. Nothing checked that. In the first two weeks of November 2026 about 25 commits changed `ensemblr-protocol/src` and left the version at 20. An updated app then met a daemon still running the old build, the launchd agent or systemd unit, and the handshake welcomed it. The first request the old daemon couldn't read closed the whole connection: every subscription dropped, the app reconnected, and the next such request dropped it again. The "Daemon needs a restart" screen, which `ClientError::Incompatible` shows, never appeared.

## Decision

**The version goes to 21**, for the changes since 20.

**A test in `ensemblr-protocol` holds the version to a fingerprint of the crate's code.** `src/handshake/fingerprint.rs` records the pair `(version, fingerprint)`. The fingerprint is a 64-bit FNV-1a hash of every `.rs` file under `src/` except that one, in path order, each file's relative path and its lines trimmed. Blank lines, lines that start with `//` and the `pub const PROTOCOL_VERSION` line are left out, so rewording a doc comment needs no new version and raising the version doesn't change the fingerprint. The test fails when either half of the pair differs from the code, and its message names the next version and the fingerprint to record. Changing a message therefore means raising the version and recording both in the same change.

FNV-1a is written out in the test, because `std`'s hasher may change between Rust releases.

## Considered options

- **The daemon's build id in the hello**, so a client refuses any daemon built from another commit. It catches every skew, but a rebuild that changed nothing on the wire would also force a daemon restart. The user chose the fingerprint alone.
- **Both.** Rejected with the build id.

## Consequences

- The fingerprint covers `ensemblr-protocol` only. A change to an `ensemblr-core` type that a message carries, such as a timeline entry or a Session record, still needs the version raised by hand.
- A formatting change that touches code lines, a `rustfmt` upgrade say, changes the fingerprint and asks for a new version. That costs a daemon restart, and nothing else.
- Only one person or agent should change `ensemblr-protocol` at a time, because two changes made in parallel each record their own pair and conflict on merge.
