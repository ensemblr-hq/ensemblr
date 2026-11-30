# CI compiles nothing; `just signoff` reports the gates that build

Amended by ADR 0221: CI still compiles nothing for a pull request or a push to `master`, but the release workflow builds on a `v<version>` tag.

Until phase 7, CI ran `nix develop -c just check` in one job on every pull request and every push to `master`, and it took about two minutes. GPUI changed that. The phase 7 pull request run took 13 minutes, 10 of them compiling: Clippy's build of the workspace, then the `test` profile. The next two runs failed on a full disk. GitHub's 2-core Ubuntu runner had 26 MB left when the Cargo cache tried to save after the phase 7 merge, and the phase 6 pull request ran out of space building its doctests after all 550 tests had passed. The Cargo cache hadn't saved since phase 7 changed `Cargo.lock`, so every run compiled GPUI from scratch.

The same `just check` already runs before every pull request on the machine that wrote the change. AGENTS.md makes it the condition for calling work done, and Ensemblr's agents run it through the compute queue. That machine has more cores, a warm `target/` and a disk that doesn't fill up, so CI was repeating the build on worse hardware.

So CI runs `just ci`, the gates that compile nothing: Nix formatting, Rust formatting and `cargo deny`. Clippy, rust-doctor (which runs Clippy), the tests and the doctests run only in `just check`, on the developer's machine. `just signoff` runs `just check` on HEAD and posts the result to GitHub as a commit status named `just check (Linux)`, or `just check (macOS)` on a Mac, so a pull request shows that its gates passed and on which machine. It refuses a dirty working tree, because the status names a commit and that commit has to be what was checked. It also refuses a commit GitHub doesn't have yet. On Linux it sets `CONCIERGE_REQUIRE_SANDBOX=1`, so the escape tests fail instead of skipping when the machine can't start a sandbox.

## Considered options

- **Split CI into parallel jobs, as THE-255 first proposed.** One job builds the tests once with `cargo nextest archive`, N jobs each run a partition of the archive, and Clippy, rust-doctor and cargo-deny get jobs of their own. Wall time drops to roughly the test build, about 7 minutes cold, but every run still compiles GPUI twice, once for Clippy and once for the tests. Each build needs its own Cargo cache of several gigabytes inside the repository's 10 GB cache limit, on runners whose disk has already overflowed twice. Every job also spends about 50 seconds on Nix before it starts, and on a private repository all of it counts against the account's Actions minutes.
- **Free disk space on the runner** by deleting the preinstalled Android SDK, .NET and Haskell toolchains. That fixes the failures and leaves runs at 13 minutes.
- **A self-hosted runner on the developer's machine.** Builds would be local and warm, and CI would keep running every gate. It needs a runner service that is always up, registered with GitHub and running pull request code as the user. `just signoff` gets the same result from a command run by hand.

## Consequences

- AGENTS.md's rule becomes: CI runs `just ci` and nothing else, and a gate that compiles nothing goes in `ci` as well as `check`. CI still never gets its own list of steps.
- Nothing forces a signoff. GitHub's free plan has no branch protection for a private repository, so neither `just ci (Linux)` nor `just check (Linux)` can be required to merge. A pull request without a `just check` status hasn't been checked, and a reviewer has to look for it. Every new commit needs a new signoff, and a squash merge makes a new commit on `master` that carries only `just ci (Linux)`; the signoff stays on the pull request's last commit.
- A signoff is only as good as the machine that ran it. A gate that passes on the developer's NixOS and would fail on Ubuntu can now reach `master`. Phase 12's test matrix is where Ubuntu 24.04 gets covered.
- ADR 0016 said CI sets `CONCIERGE_REQUIRE_SANDBOX=1` for the escape tests. `just signoff` sets it now, on Linux only.
- Phase 12 asks for the escape suite to run green in CI on every pull request and for a scheduled CI job that runs the live smoke test. Phase 13 asks for a macOS CI job that runs `just check`. Both were planned under the old rule; read "CI" there as `just signoff` until those phases are planned again.
- `gh` is in the dev shell for `just signoff`, which uses whatever `gh auth login` stored.
