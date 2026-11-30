# Both apps are Apache-2.0, ship one channel and release together

Amended by ADR 0218 and ADR 0219.

Amends ADR 0068, ADR 0102 and ADR 0127.

Amended by ADR 0221. GitHub builds both apps from a release tag and leaves a draft for publication.

ADR 0102 kept Concierge private: its crates were `LicenseRef-Proprietary`, and the plan was to move the repository to `ensemblr-hq/ensemblr-next` and keep it private. ADR 0127 gave Ensemblr three channels, Release, Canary and Dev, and gave each app its own release tag, `ensemblr-v<version>` and `concierge-v<version>`. ADR 0068 released Concierge alone. The two apps now meet at run time through the Concierge Bridge (ADR 0112), which works only when both sides speak the same version. Neither app updates itself yet, so the user has to keep the two versions in step by hand.

## Decision

**Both apps are Apache-2.0, in this one repository.** Every crate in `apps/concierge/crates/` moved from `LicenseRef-Proprietary` to `Apache-2.0`, and `just boundaries` now requires `Apache-2.0` on every crate. The whole repository goes public under Apache-2.0 at launch. It is not split into a public and a private repository. The crates keep `publish = false`.

**The dependency rules of ADR 0102 stay, for another reason.** They used to keep proprietary code out of the Apache-2.0 crates. Now they keep the apps installable apart: Concierge must install and run without Ensemblr, so nothing in `crates/` or `apps/ensemblr/` depends on a `concierge-*` crate, nothing in `apps/concierge/` depends on one of Ensemblr's own, and the two apps meet only through the Bridge (ADR 0112).

**The clean-room rules of ADR 0103 cover Concierge too.** Concierge's crates take no GPL code in any form, read Zed's GPL crates for ideas only, and add a dependency only under a license `deny.toml` accepts.

**Ensemblr ships one channel, Release.** Canary is gone: no Canary build is made, and the packaging refuses `ENSEMBLR_BUILD_CHANNEL=canary`. Dev stays for local builds only, with its own names (`~/Ensemblr-next`, `ensemblr-next`, `ENSEMBLR_NEXT_`), and is never released. Release keeps the names ADR 0127 gave it.

**One release ships both apps.** Both apps take the workspace `version`. `just release` builds Concierge's AppImage on the Linux machine and both apps' signed, notarized DMGs on the Mac, Ensemblr's from its Release channel. It publishes them under one tag, `v<version>`, as one GitHub Release titled "Concierge and Ensemblr <version>" with one `SHA256SUMS`. `just release-check` runs Ensemblr's Mac preflight as well as Concierge's. Ensemblr has no AppImage yet; Linux users get it from the flake, and TSC-333 still owns the AppImage. The `ensemblr-v` and `concierge-v` tags of ADR 0127 are not used. The Sync server keeps its own `server-v<version>` tags (ADR 0070).

**The apps update together.** Neither app updates itself today. Their versions must match, and the Bridge refuses a mismatch: Concierge shows "Ensemblr X and Concierge Y must match. Update both." An in-app updater that updates both apps at once is future work.

## Considered options

- **Keep Concierge private and split the repository at launch.** Concierge's crates would have to leave the workspace before Ensemblr went public, and the shared crates and the GPUI Kit pin would again be kept in step across two repositories by hand, which ADR 0102 was written to avoid.
- **Keep Canary.** It needs a third namespace, bundle id and feed, all built, tested and supported by one developer. Dev already runs beside Release for trying a change before it ships.
- **Separate tags per app.** Two Releases per version, two checksum files, and nothing on the Releases page that says which Concierge goes with which Ensemblr, when the Bridge accepts only an exact match.
- **Bundle both apps in one package.** Refused: Concierge must install and run without Ensemblr, and one package would make every Concierge user install Ensemblr.

## Consequences

- `scripts/check-crate-boundaries.sh` checks each crate's place and its `Apache-2.0` license; its fixtures say the same.
- Every release bumps the one workspace `version`, and both apps ship at that version even when one of them didn't change.
- A Concierge that talks to an Ensemblr of another version reaches it only to be told to update both.
- `packaging/release.sh` and `packaging/macos/release.sh` build and publish both apps; the Mac builds each DMG for its own architecture.
- The Ensemblr AppImage, and the updater that would keep both apps at one version, are still to come.
