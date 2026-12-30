# Instructions and Memory merge three ways, and a conflict keeps the older version beside them

Amended by ADR 0090: a Project's Memory is the directory the daemon keeps for it, no longer the `memory` folder under `~/.claude/projects`; the merge is unchanged. The text below is kept as the record of the earlier decision.

Amended by ADR 0320: the index of a Memory, `MEMORY.md`, takes the lines of both versions instead of keeping one as a conflict copy, and a version this Machine sent merges with one made apart from it from the last version both come from.

A Project's Instructions are the `CLAUDE.md` in its directory, and its Memory is what Claude Code's auto-memory keeps for that directory (ADR 0006). Both are plain files that the user, Claude, or both change on any of the Account's Machines, often between syncs. ADR 0065 kept ADR 0009's rule for them. Try a 3-way merge first. When the same lines changed on both sides, the newer version wins, the other is kept as `CLAUDE.conflict-<machine>.md`, and the Project shows a badge. This records how the daemon carries that out.

## Decision

**A Project's files are its Instructions, their conflict copies, and its Memory.** These are `CLAUDE.md` and every `CLAUDE.conflict-*.md` in the Project's directory, and every file in the `memory` folder of the Project directory's entry under `~/.claude/projects`, where Claude Code keeps auto-memory. Each goes up as a blob (ADR 0074), and a `ProjectFileStored` event names it relative to one of those two places, with its content (stored, too large, or removed) and the version it was made from.

**Each Machine remembers the version it last agreed with the log on.** That is the base, kept per file in the store's meta, which never syncs. The daemon looks at a Project's files when a turn of one of its Tasks ends, when the daemon starts, and on every sync round. A file whose size and modification time haven't changed since it was last hashed isn't read again. Then:

- The file here is still the base, and the log has a newer version: the newer version is written here.
- The file here changed, and the log still has the base: the file goes up, with the base as what it was made from.
- Both changed: the daemon fetches the base and merges the three line by line. A clean merge is written here and goes up, made from the log's version.
- Both changed, and the same lines differ: the newer version wins. The log's version is as new as its event's clock reading; the one here, as its file's modification time. The winner becomes the file, and if it is the one here, it goes up. The loser is written beside it as `CLAUDE.conflict-<machine>.md`. For a Memory file it is `<name>.conflict-<machine>.md`, named for the Machine whose version lost, and it syncs like any other Project file.
- A file removed on one side and changed on the other keeps the change.
- The log's newest version was made from an older base than the version before it. Two Machines changed the file from the same base, and the second sent its change late, after being offline. The two are merged by the same rules, so the earlier change isn't silently lost under the later one, and the file here doesn't have to be the version this Machine sent: an edit made since still merges from the version the log's newest was made from. Any Machine that notices this does the merge, and the result goes up like any other change.
- A file this Machine couldn't see isn't a removed file. A Memory folder that isn't there, a directory that couldn't be read, a file that couldn't be read and a Memory with more files than a pass reads each say nothing about the files they should hold, so no removal goes up and nothing is deleted. A file that changed here since the pass read it isn't replaced; the next pass sees it as the change it is. When there is no room for another Conflict copy, the conflict stays as it is rather than a version being given up without one.

**A conflict copy is the badge.** A Project shows a badge while its directory or its Memory holds a conflict copy, and the daemon lists them in the Project's info. The user reads the copy, keeps what they want in the file, and deletes the copy. Deleting it syncs like any other change, so the badge goes away on every Machine.

**The merge is `diffy`'s.** It merges three texts line by line and says when the same lines conflict. It is a small crate under MIT or Apache-2.0, with no dependencies of its own beyond a terminal-colour crate for its own diff printing.

## Considered options

- **The newer version always wins.** Simple, but an edit made on a laptop that synced late would vanish without a trace, and Instructions are the user's own writing.
- **Keep every conflicting version, and never merge.** Every edit made on two Machines between syncs would become a conflict, even when they touched different paragraphs, which is the common case.
- **A text CRDT.** It would merge every edit, but it needs every keystroke as an event, and these files are edited in the user's own editor and by Claude Code, not through Concierge.
- **Name the conflict copy after the Machine whose version won.** The copy holds the version that lost, so it is named for the Machine that wrote that version, the way ADR 0065 spells it.

## Consequences

- A conflict copy in the Memory folder is a Markdown file Claude may come across while it reads its Memory. `MEMORY.md` doesn't list it, so Claude doesn't load it by itself.
- The comparison of "newer" trusts the modification time of a file here. An editor that keeps old modification times can lose a conflict it should have won, and the losing version is still kept in the copy.
- A Project's other files, such as `.mcp.json` and Claude Code's settings in its directory, don't sync. They configure that Machine's Claude Code.
