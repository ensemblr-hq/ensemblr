# A Codex too old for the gate is too old to run

Applies to both apps. Amends [ADR 0050](0050-the-daemon-checks-claude-code-and-the-setup-screen-helps-sign-in.md), [ADR 0200](0200-concierge-is-ready-when-one-harness-is.md) and [ADR 0228](0228-a-harness-newer-than-the-tested-versions-is-ready.md). PS-528.

Both apps refuse to start a Codex older than 0.166.0, because it can't report the hook that checks its tool calls (ADR 0224, ADR 0299). Their checks still called it ready. Concierge's Setup screen let the user in with "Signed in", and the first message failed. Ensemblr said "Works · untested version" about a Codex that no Session starts on. Muse Code had the same kind of limit and got its own state, "Too old", with ADR 0324.

## Decision

**A Codex older than `ensemblr_codex::OLDEST_SUPPORTED` is "Too old" in both apps**, whatever its sign-in says, as a Muse Code older than 1.5.5 is. It doesn't count as ready. In Concierge it can't open the Main window on its own, and a new Task that names no Harness starts on one that is ready, when there is one. A Task that is on Codex already, or names it, still fails with the message from ADR 0299.

**Its fix is the update.** On macOS the fix is **Update**, and on Linux what a missing Codex offers. For a Codex in Homebrew's `Caskroom`, **Update** runs the cask and OpenAI's installer comes second. `InstallPlan::update_way` decides that for every Harness.

**A version that can't be read is not an old one.** Such a Codex counts as it did before: in Concierge as its sign-in says, with the start saying what is wrong, and in Ensemblr as "Version unreadable".

**Claude Code and Pi keep their warning.** Neither app refuses an old one of those, so ADR 0050's reason not to block on a version number still holds for them.

## Considered options

- **Keep the warning and add Update to it.** The user would still get into Concierge with a Harness that can't run a Task.
- **Have the daemon send "too old" as a field of its own.** Concierge's app already knows which Harnesses have a limit, from ADR 0324, and the wire would change for one more name in that list.

## Consequences

- A user whose only Harness is an old Codex sees Concierge's Setup screen after this update, until Codex is updated. Their Tasks couldn't run before either.
