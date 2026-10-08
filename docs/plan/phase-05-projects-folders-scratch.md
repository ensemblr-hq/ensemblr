# Phase 5: Projects, Folders, Scratch and Outputs

- Linear: [THE-240](https://linear.app/theswisscheese/issue/THE-240)
- Milestone: M1 Daemon core
- Depends on: [phase 4](phase-04-daemon-protocol-client.md)
- ADRs: 0004, 0006, 0014
- Crates: `concierge-core`, `concierge-daemon`, `concierge-store`,
  `concierge-client`, `concierge-cli`

## Goal

Tasks can belong to Projects that share Instructions and Memory, attach
Folders, write into their own Scratch, and report the Outputs they made.

## Work

- Each Project gets a directory at
  `$XDG_DATA_HOME/concierge/projects/<project-id>/`. It is named by id, so
  renaming a Project never moves it and Memory stays attached.
- Instructions are that directory's `CLAUDE.md`. Memory is Claude Code's own
  auto-memory for the directory. Concierge adds nothing on top of either.
- Pass every Project Folder and Task Folder with `--add-dir`, never as the
  working directory. Set `CLAUDE_CODE_ADDITIONAL_DIRECTORIES_CLAUDE_MD=1` so a
  Folder's own `CLAUDE.md` loads.
- Each Task gets a Scratch at `$XDG_DATA_HOME/concierge/scratch/<task-id>/`.
  Chats at Sandboxed and Folder access run there, and Chats at Home and Full
  access run in the home directory (the rule from
  [phase 1](phase-01-domain-model-and-ci.md)).
- Outputs are the files a Task created or changed. Take them from its Write
  and Edit tool events plus a before-and-after scan of the Scratch, because
  shell commands write files too. Show them in the Task's file list.
- Project and Folder operations over the protocol and in the CLI: create,
  rename, attach and detach Folders, open Instructions in the user's editor.

## Done when

- Two Tasks in one Project see the same Instructions, and something the first
  one remembers shows up in the second.
- A Cowork task loads its Folder's `CLAUDE.md`.
- Renaming a Project keeps its Memory.
- The Outputs list matches the files on disk after a Task that writes through
  both file tools and the shell.

## Open questions

- Claude Code keeps auto-memory per git repository when the working
  directory is inside one, not per directory. If the data directory sits
  inside a git work tree, such as a home directory kept under git, every
  Project shares one Memory. Make each Project's directory a repository
  root, move the data directory, or document it?
