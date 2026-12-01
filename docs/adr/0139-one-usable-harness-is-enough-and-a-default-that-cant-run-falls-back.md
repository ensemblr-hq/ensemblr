# One usable Harness is enough, and a default that can't run falls back

Amended by ADR 0228: "Works · untested version" now means only a version older than the tested ones. A newer one is Ready.

ADR 0110 made Ensemblr ready once any one Harness works. The app still warned about the others: the sidebar footer, Setup and Settings each flagged a Harness that wasn't installed or signed in, so a user who only ever runs Claude Code saw a warning forever. And a default model whose Harness didn't run failed every new Session. A config saved with the plain id `opus` failed the same way once Claude Code was gone, because that id no longer resolved to a Harness at all.

## Decision

**One usable Harness means no warnings anywhere.** While one Harness works, the others read as neutral facts ("Not installed", "Works · untested version") in Setup and Settings, and the footer shows no health warning. A warning appears only when no Harness works.

**A default the user didn't name falls back to a Harness that runs.** When a new Session takes the configured default model and that model's Harness doesn't run, or the id can't be resolved to any Harness, the daemon picks the default of a Harness that does run, as if no default were set. A model the user names for this Session still fails with the reason, so an explicit choice is never swapped for another.

## Considered options

- **Keep failing on an unusable default.** The user sees why, but every new Session fails until they find the setting, and the fix is always the same: pick a Harness that works.
- **Rewrite the saved default.** It would lose the user's choice for good when the Harness comes back.

## Consequences

- `choose` in `ensemblr-daemon`'s `sessions/harnesses.rs` holds the rule, with a test for each case.
- A user whose default Harness stops working gets Sessions on another Harness without being told. The model picker shows which model the Session runs on.
