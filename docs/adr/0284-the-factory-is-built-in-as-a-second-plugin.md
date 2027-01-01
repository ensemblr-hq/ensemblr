# The factory is built in, as a second plugin

Applies to Ensemblr. Folds in what still holds of the factory's own ADRs 0020 (it runs on Ensemblr alone) and 0021 (triage is batched under a master issue). Amended by [ADR 0290](0290-a-pickups-workspace-gets-a-name-of-its-own.md): `implement` names its Workspace. Extended by [ADR 0332](0332-afk-and-the-factory-bring-in-the-base-whenever-it-has-moved.md): the delivery steps bring in the base again after CI.

The factory was a Claude Code plugin in a repository of its own, `ensemblr-factory`: skills that take tracker issues to pull requests, build an app from a source and install a repository's contract files. A user had to install it, it ran only on Claude Code, and it loaded skills from its author's own setup. Issue pickup (ADR 0275) starts Sessions on whatever Harness the user picked as the default, so the pickup's prompt could reach Codex or Pi as plain text.

## Decision

**Ensemblr ships it as a second bundled plugin named `factory`**, beside the `ensemblr` plugin, from `ensemblr-control/assets/factory/`. `ensemblr_control::factory::FILES` holds the files, and a test keeps that table equal to the folder. There is no new dependency and no build script. Concierge gets no factory: it has no repositories and no Issue pickup.

**One command form works on all three Harnesses**: `/factory:maintain`, `/factory:build` and `/factory:adopt`. Claude Code and Codex take it natively. Pi has no namespaces, so its driver translates between `/factory:<skill>` and Pi's own names. All three skills are started by a person or a pickup: they are marked so that no model starts them on its own, and a Session that never uses them pays no context for them.

**A command the Session can't run is refused.** On Pi and Codex the driver checks that the Harness loaded Ensemblr's own `SKILL.md`. When it is missing or unreadable, or a skill of the user's has its name, the message is neither sent nor queued and the user is told, so it reaches no other skill and no model as plain text. The Session also records the command and the reason as a notice in its chat, because a queued message and a pickup's first one have nobody waiting for an answer. A Session refused on its first message goes idle, so it doesn't count against the pickup's limit; its issue stays held. Codex is asked for its skill list once more when the first request times out. The Session itself starts and takes every other message. Claude Code answers an unknown command by itself.

**A slash command leads its turn, so the turn's one-time notes stay pending.** A Harness may handle a command without its model reading the rest of the turn. A restore, a child worktree and a Continue are therefore said again until a plain turn has carried them.

**There is no alias for `/ensemblr-factory:`.** A pickup's prompt is part of what the user approved (ADR 0275), so Ensemblr does not quietly send an old prompt to other instructions. `/factory:adopt` rewrites the two old prompts, and both automations have to be turned on again.

**The text stands on its own.** It needs nothing installed beyond Ensemblr. What it used from other skills is written into it in a few lines, and a skill the user has may still be used. It names no model family: each job maps to one of Ensemblr's advisory roles, and the model comes from the user's settings. Where it used a council of two vendors, a risky change now gets two fresh reviewers, on two vendors when the user allows delegation across Harnesses and on one otherwise.

**Inside a factory run its delivery steps win** over Ensemblr's AFK delivery steps; never merging and the hard-block rule still hold.

### What the factory does

- `maintain` works the issues of its Workspace. `explore` triages one issue or a batch and writes nothing but comments, statuses and, for two or more `ready` issues of one place, a master issue. `implement` delivers one issue, or a master and its sub-issues, as one pull request. The user merges and closes.
- `build` turns one source into a whole app on a pack, with sub-agents doing the building and judging.
- `adopt` installs the repo contract. It never overwrites a value the repository set, except an old factory prompt.
- Commands live in the target's `AGENTS.md`, and `.ensemblr-factory/verify.md` keeps its name. Scratch lives in `.context/factory/`.

### Triage is batched under a master issue

Pickup hands all ready issues, at most 20, to one `explore` Session (ADR 0281). One Session sees repeats and dependencies between them, and one build replaces a pull request per issue. The master's body is an index, one line per sub-issue in build order, and it says what gets built. The triage marker stays on an issue until its verdict is written, so a run that dies loses nothing. A master marked ready is never extended. An issue whose author cannot write to the repository goes under no master, since the agent's account writes the master and its marker would approve the outsider's request. Linear and Kaneo name no author, so there an issue counts as one only when its description or comments show outside intake, such as a synced forge issue or an intake by email or chat. Its times can't be compared, and where it would be marked ready or given back after a block it is parked for a person to mark. `adopt` proposes no marker that issues land in by themselves: a marker is what a person set.

## What was left behind

The retro that patched the factory itself (in the app the files are a copy nobody patches), the migration from the old Node engine, the factory's earlier ADRs, its acceptance and verification files (the checks worth keeping are a manual list in phase 34), the rule against AI attribution (Ensemblr has a setting for that), and the `[prompts]` and Git overrides in the settings template.

## A user of the old plugin

Run `/factory:adopt` in each adopted repository, merge it, turn `explore` and `implement` on again, and remove the `ensemblr-factory` plugin.

## Limits

- No code checks what an agent writes. Protected paths, the review rounds and "never close an issue" are instructions, and the user's review before the merge is the last check.
- The flags that keep a skill from starting by itself do not stop an agent that reads the files or sends the command to another Session.

## Amendment: triage closes unused work

[ADR 0308](0308-triage-closes-an-issue-that-needs-no-work.md) allows only a `/factory:maintain explore` root run to cancel an untouched issue or mark it a duplicate with its original linked. The skill comments first; completed states remain refused. The user still merges and completes delivered work.
