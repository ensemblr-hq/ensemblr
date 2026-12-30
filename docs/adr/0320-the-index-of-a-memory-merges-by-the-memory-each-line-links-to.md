# The index of a Memory merges by the memory each line links to

Applies to Concierge. Amends [ADR 0075](0075-instructions-and-memory-merge-three-ways-and-a-conflict-keeps-the-older-version-beside-them.md). PS-521.

Every Task that saves a memory adds a line to the end of its Project's `MEMORY.md`. When Tasks on two Machines each saved one between syncs, both had changed the same place, so the merge of ADR 0075 called it a conflict. The newer index won, the other became a Conflict copy, and its lines were missing from the index later Tasks read, though both memories were fine.

## Decision

**`MEMORY.md` at the top of a Memory takes the lines of both versions.** The daemon first merges it as it merges any other file. When that conflicts, or would leave other lines for a memory than the rules below, it matches the lines of the base and the two versions by the Memory file they link to:

- A line one side added is kept, and one a side removed is gone unless the other side changed it.
- When both sides changed the line of one memory, the newer version's line is kept. Newer means what it means in ADR 0075.
- A line that links to no Memory file is matched by its text. Two different edits of one are both kept.
- When one of the two versions has more than one line that links to a file, those lines are matched by their text too, so that none is dropped for another.
- The older version's additions come before the newer one's. When the newer version moved lines, for example under headings, its order is kept.

**A version this Machine sent merges with one made apart from it from the last version both come from.** This is for every file of ADR 0075. The daemon used to take the version the log's newest one was made from as the base. A Machine that saved twice made its second version from its first, which the other never had, so what the first added looked removed there and was dropped. The daemon now follows the versions in the log back to the last one in common. When there is none, the merge has no base.

A version comes from the one its event names, and from the same Machine's version before it, because a merge names only the log's version and not the one it took in here. That second step isn't taken once another Machine has made a version from that one: the Machine may have gone over to a version without its own by then, and its lines would look removed. The version that was sent is found by its content, so the same text sent by two Machines is one version, and a Machine that signed in again still finds its own.

**The rest of ADR 0075 stands.** The index still syncs as a file, and no event or field changes. The Instructions and every other Memory file still get a Conflict copy when the same lines differ. So does an index that isn't text or is over 4 MiB.

## Considered options

- **Build `MEMORY.md` on each Machine from the memories, and stop syncing it.** It could never conflict. But Claude Code writes the file on its own prompt, older versions of Concierge would go on sending it, and lines that name no memory would need a place of their own.
- **Keep every line of both versions.** This needs no base, but a line removed on one Machine would come back from the other, and a memory whose line changed would be listed twice.

## Consequences

- When both sides reworded one memory's line, the older wording is lost without a copy. The memory's own file still gets a Conflict copy if it conflicts.
- A line only one side added can end up under a heading only the other side added. No line is lost.
- With three or more Machines, a line one of them removed can come back when the log doesn't show that a merge took the removal in. A line nobody removed isn't dropped.
- When the server doesn't hold the base, the merge has none, as in ADR 0075. A line that one side removed since then comes back.
- A Machine on an older version of Concierge still makes a Conflict copy when it is the one that merges. Copies made before this change stay until the user deletes them.
