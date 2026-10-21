# A Project's directory is the working directory of its Tasks

Amended by ADR 0090: a Project's Memory is a directory the daemon keeps for every Harness, and Claude Code writes there through `autoMemoryDirectory`. The text below is kept as the record of the earlier decision.

Each Project has a directory owned by the daemon, and every Task in that Project runs `claude` with it as the working directory. Instructions are that directory's `CLAUDE.md`. Memory is Claude Code's own auto-memory for the directory, which works only because the path never changes. Folders are attached with `--add-dir`, never used as the working directory. Everything is plain files: the user can open the Instructions in an editor, and Claude Code does the loading and remembering with nothing extra on our side.

We picked this over storing Instructions and Memory in the daemon's database and injecting them through the system prompt, which would have meant rebuilding something Claude Code already does. We also rejected a `.concierge/` directory inside the user's first Folder, because that writes into the user's own files and doesn't work for a Project with no Folders.

## Consequences

- A Folder's own `CLAUDE.md` isn't read automatically when the Folder comes in through `--add-dir`. The daemon has to turn on Claude Code's option for loading `CLAUDE.md` from additional directories.
- Every sandbox profile can write the Project directory, the same way it can write a Scratch, whatever the Access level.
- Renaming or moving a Project must not move its directory, or the Project loses its Memory.
