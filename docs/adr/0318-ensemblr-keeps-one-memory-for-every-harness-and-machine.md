# Ensemblr keeps one memory for every Harness and Machine

Applies to Ensemblr, and to Concierge where it reads Ensemblr's memories. Amends ADR 0112, ADR 0121 and ADR 0124. ADR 0198 now holds only while Shared memory is off. Amended by [ADR 0321](0321-the-daemon-takes-a-claude-code-plan-only-from-a-call-its-gate-passed.md): eight calls may wait per tool, not eight per Session.

Claude Code, Codex and Pi each kept what they learned to themselves, on the Machine they ran on. Counted on two Machines, 182 and 201 memories made 379 distinct ones, so each Machine knew about half of what the user had taught its agents.

## Decision

**The daemon keeps the memory in its store, and agents reach it only through tools.** `ensemblr_save_memory`, `ensemblr_recall_memory` and `ensemblr_delete_memory` work on every Harness. `recallMemory`, retired by ADR 0112, is back. There is no memory folder, because a folder an agent can write is a way round every rule below.

**A memory is kept for all repositories or for one.** A repository is named by its normalised `origin`, as Issue links are (ADR 0278). A clone without `origin` keeps its memories on its Machine, under its Project; once it has one, they move to that repository by themselves, the next time the daemon resolves where a Workspace's memories belong. Only one Machine holds them until then, so nothing is doubled. A clone that can't be read is refused a save and is never filed under its Project instead. A memory brought in from a Harness's files whose folder fits no one repository is Unfiled. It is in no index; `recall_memory` with a `query` or `names` finds it and marks it `unsorted` with the old folder's name, so sorting is optional. An agent may file one under its repository, by saving for the repository with its id in `replaces`. Only the user deletes one unfiled.

**A row that can cross the Fleet never changes.** An edit saves a new row and deletes the old one in one transaction. A deletion blanks the content and keeps the id, for good. Machines of a Fleet then merge by union, and a deleted row always wins, so no clock decides anything. An import's id is a hash of its place and content, so two Machines that import one file make one row, and a deleted one stays deleted.

**Who saved a memory names no Machine**, only the Harness or the user, and when. The user has no Machines to manage here: the memory is simply everywhere.

**One list per place, and no Machine to pick.** You → Memory asks this Machine's daemon and has the switch, what is kept for all repositories and one Unsorted row. Repository → Memory lists one place: a repository with an `origin` held here or by a Fleet member is read from this Machine's copy, also while that member sleeps, and a clone without `origin` or a computer outside the Fleet asks the daemon that holds it. A daemon that can't be reached is said so, and nothing is written elsewhere. Unsorted is the Unfiled folders alone. A repository with no Project anywhere isn't shown: no Session loads its memories, and they are back when it is.

**One dialog, one save.** A memory is a summary, details and Applies to. Its name and type are the agents': a new one from Settings is named by the start of its summary, and an edit keeps both. Save sends the final content and place in one request, done in one transaction. A change of place alone keeps who saved it and when, and nothing changed writes nothing.

**The launch settles who may save.** A Session the user opened saves for its repository and for all repositories. Its sub-agents, peers and roots that an agent or a Concierge Task started save for its repository only. A review, a Session an automation started and everything under either only recall. A parent that can't be proven counts as one of those. Terminals, Concierge Tasks and the Bridge have no memory tools.

**A memory write asks nothing.** Under Approval required it runs unasked, and Read only and Plan Mode refuse it (amends ADR 0121). A native sub-agent calls under its root's token, so the gate refuses its save or deletion for all repositories. If a user's own hook denies a call that the gate passed, its note stays until the turn ends, so an identical call in that turn would be done once.

**A save with a secret is refused,** and an import has the secret replaced. The daemon checks the values it knows and the shapes of common tokens.

**The index travels with a turn.** Each Harness process is told it in the preamble of its first turn that carries one, and again after a compaction. It isn't in the system prompt, which Claude Code and Codex keep from a conversation's first start. A change made while a process runs isn't pushed to it; `recall_memory` without arguments answers the current index. A caller who may save is also reminded to in every turn's preamble, outside Plan Mode and Read only. Without that line no Harness saved a correction in the probe; with it Claude Code saved 5 of 5, Codex 1 of 5 and Pi 2 of 5, on their cheapest models.

**One switch, Shared memory, and one reading of it per launch.** A launch reads the switch through `memory::on`, and a store that can't be read fails the launch instead of guessing. The launch puts its answer in `SpawnSettings::native_memory`, and everything about a running process reads that field, so one process never mixes two answers and a change counts from the next start. With the switch off a Session launches as before: its Harness's own memory, no index, no memory tools and ADR 0198's rule.

**The switch is the Fleet's, and lives in the store.** It is one row holding the value and a count of its changes, not a key of `config.json`, so no file edit, locked setting or "Copy settings to…" touches it. The app turns it with a request of its own, and each change adds one to the count. The two sides of a memory exchange say theirs with every page of ids, also with nothing remembered and while off. The higher count wins and off wins a tie, and the loser records the winner's pair in the transaction that read its own. A Machine that never changed it holds (0, on). Turning it on, from either side, starts the import. No clock and no Machine name takes part.

**With the switch on, a Harness's own memory is off,** and the gate refuses file tools that write into Claude Code's memory folder, naming `ensemblr_save_memory`.

**The app's Review Changes is marked a review while the switch is on,** so it only recalls. A Concierge Task then takes over only a review a Task started.

**Concierge reads the memories kept for all repositories,** through an operation on the Bridge (amends ADR 0124). It writes none of them.

## Considered

- **Claude Code's built-in memory in a shared folder.** It keeps Claude's habits, but writes pass none of the rules, and Codex and Pi would only be asked.
- **A new kind of item in the Fleet's exchange of ADR 0259.** That exchange stops while a keyring is locked and sends everything in one frame, and an older release that finds an unknown key can't read any stamp. The memory has its own two requests.
- **The index in the system prompt,** as a file for Claude Code and Pi. A resume of Claude Code or Codex keeps the first one.

## Consequences

Text on a web page or in an issue that gets itself saved can steer later Sessions on every Machine. Against it stand who may save, the playbook's rule never to save what only a page or an issue says, and that every save shows in the timeline and in Settings with who saved it. A root saves for all repositories unasked, so this risk is taken, not removed.

A shell command or a patch the gate can't see can still write a Harness's old folder. A `claude` run in a terminal keeps its native memory, which the import picks up.

A clone whose `origin` changes leaves its memories in the old group until the user moves them; only gaining a first `origin` takes them along. A git `insteadOf` rule that rewrites an `origin` to a local path keeps that repository's memories on this Machine.

Concierge sends the current all-repositories snapshot with each Task process’s first ordinary message, replacing earlier blocks (which remain in conversation history); an unavailable snapshot makes no claim of deletion, and only a successful send consumes it.

A Claude Code save or deletion for all repositories also consumes one matching authorization recorded by its root’s passed tool hook; at most eight wait per Session, unused ones end with the turn, and a call without one is refused on either control endpoint.
