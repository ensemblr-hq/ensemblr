# Machines sync with each other directly, without a server

A user's Machines (for example, the Mac and the Linux box) pair once by exchanging keys. After that, their daemons sync over the LAN or Tailscale, encrypted end to end, with nothing in between. Projects, their Instructions and Memory, Automations and Task history all replicate.

- **Metadata and history** travel as an append-only event log. It's the same log the daemon already keeps for Task history (ADR 0007), so these never conflict.
- **Instructions and Memory** are plain files (ADR 0006). If both Machines change the same file, we try a 3-way merge first. If the same lines changed on both sides, the newer version wins and the other is saved next to it as `CLAUDE.conflict-<machine>.md`, and the Project shows a badge.
- **Folders** are paths that only make sense on one Machine, so each Project maps its Folders to a local path per Machine.
- **Tasks from the other Machine** open read-only. "Continue here" copies the Claude Code session over and resumes it locally.
- **Automations** have a Home machine and only run there. The other Machine can ask it to run one now over the peer link, which rules out a schedule firing twice.

We considered syncing through a folder the user already syncs (Syncthing, iCloud) and decided against it, because SQLite on a synced filesystem and file-level conflicts are fragile. We also turned down a self-hosted sync server, since it means one more thing for a personal tool to keep running. The downside of going peer to peer is that both Machines have to be online at the same time before changes cross over.
