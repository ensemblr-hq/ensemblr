# A Workspace's port starts a block of ten

Amends ADR 0107 and ADR 0196 on what `ENSEMBLR_PORT` reserves.

ADR 0107 keeps Ensemblr 0.2's `ENSEMBLR_PORT`, one port per Workspace, and ADR 0196 lets the user move the range. A project with two dev servers, such as a web app and its API, or a site and Storybook, needs a second port, and the user wants agents to take `ENSEMBLR_PORT + 1`, then `+ 2`. Single ports made that unsafe: when a Workspace's id pointed at a port already taken, it got the next free one, so one Workspace's `+ 1` was often a sibling's `ENSEMBLR_PORT`.

## Decision

**A new Workspace's `ENSEMBLR_PORT` is the first port of a block of ten that no other Workspace's block overlaps.** `ensemblr_core::port::allocate` splits the range into whole blocks of `BLOCK` (10) ports from its first port. The Workspace's id picks a block, and a clash moves it to the next free block, wrapping. `ENSEMBLR_PORT` through `ENSEMBLR_PORT + 9` belong to that Workspace alone.

**A port allocated before this change still holds the ten ports from it.** Workspaces keep their stored ports, as ADR 0196 requires, and a new block never overlaps `ENSEMBLR_PORT` to `ENSEMBLR_PORT + 9` of an older Workspace, wherever its port sits. Two older Workspaces whose ports are fewer than ten apart can still share ports above the lower one's; archiving either one clears it.

**A port range holds whole blocks.** Ports left over past the last whole block go unused, and a port range variable of fewer than ten ports stops the daemon at start, as an unreadable one does (ADR 0196).

**When no block is free, a new Workspace gets a single port.** Only ports from before blocks can cause it: each one holds ten ports from wherever it sits, so it can block two aligned blocks. The fallback port lies inside no other Workspace's ten, but its own `+ 1` to `+ 9` may be a sibling's. Creating a Workspace fails only when no such port is left.

**One creation chooses a port at a time.** The store keeps ports unique, and with a hundred blocks two creations at once could otherwise choose the same one and fail the second.

**Agents are told.** The playbook's Workspace section and the `ensemblr` skill's settings reference say a dev server binds `${ENSEMBLR_PORT:-<the framework's default>}`, so the same command works outside Ensemblr, and a second or third server takes `ENSEMBLR_PORT + 1` and `+ 2`.

## Considered options

- **Keep one port and document `+ 1`.** No allocation change, but the clash it causes is the common case whenever two ids point near each other.
- **A second variable, such as `ENSEMBLR_PORT_COUNT`.** A fixed block of ten needs none, and scripts already written for `ENSEMBLR_PORT` keep working.
- **Re-allocate existing Workspaces into blocks at start.** That changes `ENSEMBLR_PORT` under running dev servers and files that hold the old port, which ADR 0196 rules out.

## Consequences

- The default range, 41000 to 41999, holds 100 live Workspaces instead of 1,000. A range from ADR 0196's variable holds a tenth as many as before. When every block is taken, creating a Workspace fails as before, and the log says every Workspace port is taken.
