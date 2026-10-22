# A Project's Memory is the daemon's, for every Harness, and Concierge Skills reach each Harness from the log

THE-307 made Pi the third Harness. Memory was still Claude Code's auto-memory for the Project's directory (ADR 0006, 0072, 0075), so a Codex or Pi Task never saw what a Claude Code Task in the same Project remembered, and the other way round. Skills lived in each Harness's home, and a skill written for one wasn't seen by the others. A Codex Task didn't get the Project's Instructions either: Codex reads `AGENTS.md`, and the Instructions are `CLAUDE.md`. THE-308 asked for one Memory and one set of Skills that every Harness reads, and a place in the app and the CLI to manage both.

## Decision

**A Project's Memory is a directory the daemon keeps: `memory/<project-id>/` in its data directory.** It keeps the shape Claude Code's auto-memory already has. Each thing remembered is a Markdown file whose front matter holds `name`, `description` and `type`, and the index, `MEMORY.md`, has a line for each file. A Task outside a Project gets no Memory from Concierge, and each Harness does there what it did before.

**Claude Code writes there through `autoMemoryDirectory`.** The daemon adds the setting to the settings it already layers over the user's with `--settings`: inline at Full access, and in the sandbox's settings file below it. Claude Code takes this setting from flag settings before the user's and the Project's own, and only a managed policy outranks it. Its auto-memory works as before, with its own prompt and index, in the new place.

**Codex and Pi are told where it is.** Concierge's appended system prompt, which is developer instructions for Codex and `--append-system-prompt` for Pi, names the directory, says what to save and in what form, and carries the first 200 lines of the index, as much as Claude Code loads. They read and write the files with their own tools.

**The daemon imports Claude Code's Memory once.** When it first needs a Project's Memory directory and finds none, it copies the plain files from the Project directory's entry under `~/.claude/projects` into a staging directory, then renames that into place. A sync pass never sees half an import. A sync pass, a Task's launch and the Memory tab all go through this step before they look at the directory. Claude Code's own directory is left as it was.

**Sync doesn't change.** `ProjectFileStored` names a Memory file relative to the Memory directory (ADR 0075), so the events and the merge stay the same and only the directory's place on each Machine moved. A Machine that imported its old files finds them equal to the versions it last agreed with the log on, so nothing goes up again.

**The sandbox shows a Task its own Project's Memory, writable, and no other.** `Places` gains the Memory directory. `Reach` shows it writable inside the data directory, which stays hidden, and every other Project's Memory with it. A Task could leave a link in the directory's place, so `Reach` shows the Memory only when no link is on its way, the daemon removes such a link before it looks at the Memory, and neither the sync nor the Memory tab reads through a link inside it.

**The daemon reads, writes and deletes a Memory file for the user.** `ReadMemoryFile`, `WriteMemoryFile` and `DeleteMemoryFile` sit beside `ProjectMemory`. A name is a single Markdown file name, never a path, and the daemon doesn't read or write through a link in the Memory. A write goes to a new file that is then renamed into place. Deleting a file also drops the lines of `MEMORY.md` that link to it. The Project screen's Memory tab opens a file in the user's editor and deletes one; `concierge memory` lists, shows, writes and deletes. Writing is refused while Computer use runs. Deleting a Project deletes its Memory.

**A Concierge Skill is a `SKILL.md` kept in the log.** Its front matter is the Agent Skills format all three Harnesses read: `name`, made of lowercase letters, digits and single hyphens, up to 64 of them, and `description`, up to 1024 characters. The whole file is at most 64 KiB. The name is the Skill's key. New events in a `skill` group carry it: `saved`, `enabled` and `deleted`. The store projects the current set, and Machines sync the events like Automation events, so the last write by the log's clock wins for each name. They reach the Account's Machines and never a Task's Collaborators. A Skill is one file, and one that needs more keeps it in a Folder it names.

**The daemon writes the enabled Skills to `skills/` in its data directory, as a Claude Code plugin.** The directory holds `.claude-plugin/plugin.json` and a `skills/<name>/SKILL.md` for each enabled Skill. The daemon rebuilds it from the store when it starts and after every Skill event, whether this Machine or another made it. Claude Code loads it with `--plugin-dir`, so its Skills show as `concierge:<name>`. Codex gets the `skills` directory as an extra root through `skills/extraRoots/set`, before its thread starts. Pi gets it with `--skill`, and looks for a `SKILL.md` in each directory under it. Each Harness still loads its own skills as it always has, and nothing is written to the user's home.

**Below Full access the Skills are read-only.** `Reach` shows the Skills directory read-only to every Harness, so a Task can't plant a Skill that the next unsandboxed Task loads.

**The user manages Skills in Settings and with `concierge skill`.** `ListSkills` returns the Concierge Skills, each on or off, and the skills of each installed Harness, read from its home: `~/.claude/skills` (`$CLAUDE_CONFIG_DIR/skills` when that is set) for Claude Code, the `skills` of Codex's home and `~/.agents/skills` for Codex, and the `skills` of Pi's home for Pi. `ReadSkill`, `SaveSkill`, `SetSkillEnabled` and `DeleteSkill` change them. `SaveSkill` renames a Skill when the text gives a different name from the one being edited. Saving a Skill or turning one on is refused while Computer use runs.

**A Task makes a Skill through the user.** At Full access the system prompt offers `concierge skill save`, as it offers `concierge automation create`. Below Full access the sandbox hides the daemon's socket, so the prompt tells the Task to write the `SKILL.md` in its Scratch. The user opens it from the Task's Outputs and chooses Add to Skills, which opens it in the Skill editor, where they read it and save it.

**Codex reads the Project's Instructions.** Each thread's `config` sets `project_doc_fallback_filenames` to `CLAUDE.md`, so Codex reads that file wherever a directory has no `AGENTS.md`. Pi already loads `CLAUDE.md`.

`PROTOCOL_VERSION` goes to 34.

## Considered options

- **Keep the Memory in `~/.claude/projects/<entry>/memory` and point Codex and Pi at it.** Nothing would move and nothing would need importing. But the Memory would stay in one Harness's home, tied to how Claude Code encodes the path, and out of reach when `$CLAUDE_CONFIG_DIR` points elsewhere (ADR 0072).
- **Mirror Claude Code's directory and a shared one.** The daemon would copy changes both ways: a second copy of every file, and a second merge beside the one ADR 0075 already runs.
- **A Memory tool the daemon serves over MCP.** Every Harness would call the same tools. But Claude Code's auto-memory would then be a second store, and below Full access the sandbox refuses the socket such a server would talk to the daemon on. ADR 0006 chose plain files.
- **Skills as files the user edits in place, merged three ways like Memory.** Only the daemon and the user write Skills, so a merge buys little, and whether a Skill is on has no file to live in.
- **Copying Concierge Skills into each Harness's own skills directory.** Every Harness would find them with no flags, but Concierge would write into the user's own setup, and a Skill deleted in Concierge could stay behind there. ADR 0089 turned down `pi install` for the same reason.
- **A tool a Task below Full access calls to save a Skill once the user approves it.** It needs a way out of the sandbox to the daemon, which ADR 0017 closes. A draft in the Scratch keeps the user's review without one.

## Consequences

- What a Task in a Project remembers, on any Harness, reaches the next process of every Task in that Project, on any Harness.
- A Codex or Pi Task is told the index as it stood when its process started. A memory another Task saves meanwhile reaches it with its next process, as it does for Claude Code.
- An `autoMemoryDirectory` set by a managed policy wins over Concierge's, and Claude Code's Memory then goes there.
- The import runs once per Project on each Machine. A `claude` the user runs outside Concierge in the Project's directory afterwards still writes to the old directory, which Concierge no longer reads or syncs.
- A Concierge Skill can share a name with one of a Harness's own. Claude Code keeps them apart with the `concierge:` prefix. Pi loads the user's own first and drops the second one, and Codex applies its own rules.
- A running Task reads a Skill's file when it uses the Skill, so it sees an edit made meanwhile and loses a Skill turned off or deleted. A Skill added meanwhile reaches the Task's next process. The warm spare started before a change to the Skills is discarded, so the next new Chat gets them.
- A Task's launch makes the Memory directory when it isn't there, as Claude Code made its own on its first save. If someone deletes the directory by hand on a Machine that had synced files in it, the next pass reads the files as removed there and sends the removals.
- When the daemon can't write the Skills directory, saving a Skill says so: the Skill is kept and syncs, but new Tasks on this Machine don't get it until a later write succeeds.
- Skills travel inside the log's events, which is why they are capped at 64 KiB. A longer one fails to save and says why.
- Codex reads `CLAUDE.md` only where it looks for `AGENTS.md`: the working directory and the directories above it up to a repository's root. A Folder's `CLAUDE.md` still doesn't reach a Codex Task.
- A Codex release that drops `skills/extraRoots/set` starts its Tasks without Concierge Skills, and the daemon logs why.

Update (ADR 0097): a Skill lives in one Account or on This Machine only and syncs with it, but loads in every Task on the Machine. Between Accounts, too, the Skill changed last wins a name.
