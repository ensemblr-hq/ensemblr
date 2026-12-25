# The updater holds the one gate for new work, and a Harness session is one object

Applies to both apps. Amends ADRs 0025, 0087, 0220 and 0247.

Ensemblr's daemon let work in through the shared updater. Concierge's had a gate of its own, built for the idle restart of ADR 0025, and looked at the updater's state as well. Each gate waited ten seconds for work still being recorded, and each decided when to open again after an install. When an exchange failed late, the two could disagree, and a daemon about to stop could take a message.

ADR 0087 put the Harnesses' sessions behind an enum because their trait couldn't be used as `dyn`. Each daemon then forwarded up to 21 methods by hand. Concierge's enum left out one that had a default, so a Stop left Subagents running until someone noticed.

## Decision

**`Updates` in `ensemblr-update` holds the only gate.** A daemon asks it before it takes in a message, a turn, a Run, terminal input, a terminal or a compute job, and holds the guard it gets until the work shows in the daemon's own count. An install closes the gate, waits up to ten seconds for those guards, then asks the daemon for its count and compares it with what the user approved.

**Work still being recorded after ten seconds counts as running work.** If the user approved nothing, the app asks. A hint from the other app is put off until the next start. If the user did approve, the install fails and can be tried again, because a message that isn't recorded yet would be lost.

**The gate opens again in one case: the installed copy is still the one that runs.** Once the copies are exchanged the daemon takes no more work, whether or not the new copy verified.

**Concierge's idle restart closes the same gate.** It closes only when no install is under way, no guard is held and no Task is busy, all checked under one lock. The rest of ADR 0025 stands.

**A running session is a `Box<dyn Session>` in both daemons.** The trait's futures are boxed, which costs one small allocation for each event an actor waits for. A driver's operation may have a default that refuses, since the caller hears that. A fact about a driver has no default, so the compiler asks every driver for it.

**The Claude Code driver repeats an interrupt that came too early.** Claude Code forgets an interrupt sent before its turn starts. The driver sends it again when the turn does, unless a message was written after it. `StopHold` no longer knows about this.

## Considered options

- **A gate beside the updater, owned by each daemon.** The updater must still close it for an install and open it after one, so two locks would hold one answer.
- **A shared crate with the enum over all Harnesses.** It saves one copy of the forwarding. A forgotten method would then hide from both apps.
- **Only removing the default for capabilities.** It prevents the fault that happened, and the next method with a default could repeat it.

## Consequences

- A new kind of work in either daemon needs one call, `admit`, and a place in that daemon's count.
- A Harness that runs in one app can be driven by the other without a line of forwarding.
- A guard held for a long time holds up an install. Concierge's sign-ins and installers hold one while they run, as before.
