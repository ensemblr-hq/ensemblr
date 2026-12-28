# A Project has a screen, and the daemon lists its Outputs, Memory and Instructions

Amended by ADR 0090: `ProjectMemory` lists the Memory the daemon keeps for every Harness, and the Memory tab opens and deletes its files. The text below is kept as the record of the earlier decision.

Amended by ADR 0297: detaching a Project's Folder stops a working Task at once. The text below is kept as the record of the earlier decision.

Projects had no screen of their own. The sidebar row folded open to show the Project's Tasks, and its menu held Rename, Instructions, Connectors…, Attach Folder and Delete…. Nothing in the app could detach a Project Folder, list the Outputs of a whole Project, list a Project's Automations, or show its Memory (THE-294).

## Decision

**A Project opens on a screen in the Main window, built like the Automation screen.** `Selection::Project` sits next to Task, Automation and Settings. Clicking a Project's row in the sidebar opens it. The folder at the start of the row, which turns into a chevron under the pointer, still folds the row. The screen has the Project's name, edited in place, New Task, and a menu with Rename and Delete…. Under them are seven tabs: Tasks, Outputs, Folders, Automations, Instructions, Memory and Connectors. THE-294 put the last three on one tab. Each got its own, so the Instructions have room to be read, and Connectors sit on a tab of their own as they do on the Automation screen. Each tab is a column of the sections, groups and rows Settings uses. The tab a Project last showed is remembered until the app quits.

**The daemon answers three new requests.** `ProjectOutputs` returns the Outputs of every Task in the Project, archived ones included, each with its Task. Work files and files deleted since are left out (ADR 0057). The newest come first, by the file's modification time, which the daemon reads anyway to drop deleted files. `PreviewInstructions` returns the first 16 KiB of the Project's `CLAUDE.md` and never creates the file. `ProjectMemory` lists the Markdown files in Claude Code's auto-memory for the Project's directory, `~/.claude/projects/<entry>/memory` (ADR 0006): the index, `MEMORY.md`, first, each file with the `description:` from its front matter. `PROTOCOL_VERSION` goes to 24.

**Tasks and Automations come from what the app already has.** The Tasks tab and the Automations tab filter the lists the app keeps by Project. `ListAutomations` gets no Project filter.

**Detaching a Project Folder asks first.** The question says how many of the Project's Tasks lose the Folder. When one of them is on a turn, it says that Task keeps the Folder until its next message: the daemon marks a running `claude` stale and starts it again before the next message, as it does when the Project's Folders change in any other way. It also says that nothing on disk is deleted.

## Considered options

- **The app calls `Outputs` once per Task and merges the answers.** Behaviour belongs in the daemon (ADR 0002, 0003), and a Project with many Tasks would cost a round trip for each.
- **A time column on the `outputs` table for the order.** It needs a migration and a rebuild of the projections. The daemon already reads each file's metadata, and the modification time says when the file last changed, which is what the list is for.
- **The app reads `CLAUDE.md` and the Memory directory itself.** The app runs on the same machine, but where Claude Code keeps a Project's Memory is the daemon's knowledge (`claude_projects_entry`, which Storage uses too).
- **Leaving Memory out and filing a follow-up.** THE-294 allowed it if the daemon had nothing to report. It can find the directory, so the section is there, with an empty state until Claude saves something.
- **Keeping each Project's tab in the layout file, as the Automation screen does.** It would change the file's format for little: a Project's screen opens on its Tasks after a restart.

## Consequences

- A click on a Project's row opens its screen instead of folding it. Folding moves to the folder at the start of the row.
- The sidebar menu's Connectors… dialog stays, for a change made without leaving the open Task. The Connectors tab shows the same Connectors.
- A Project Folder's chip in the Task view still has no Detach. Detaching it there would take it from every other Task in the Project, so the Folders tab is the one place to do it, behind its question.
- The Outputs list follows the files on disk: a file something else touched since moves up.
- The Outputs tab has one row per Task's change, so a file in a Project Folder that several Tasks changed shows once for each, with its Task.
- The Memory is read from `~/.claude`, as Storage reads Claude Code's files. With `$CLAUDE_CONFIG_DIR` pointing elsewhere, neither finds them.
- A Project deleted by another client closes its screen when the next Project list arrives.
