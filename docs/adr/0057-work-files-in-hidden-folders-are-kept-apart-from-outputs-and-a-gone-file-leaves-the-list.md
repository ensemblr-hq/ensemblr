# Work files in hidden folders are kept apart from Outputs, and a gone file leaves the list

On 2026-10-12 a Task that drove Playwright ended with 129 Outputs ([THE-279](https://linear.app/theswisscheese/issue/THE-279)). 80 of them were Playwright's own snapshots and logs in `longlane-forms/.playwright-cli/`, a hidden folder in the Task's Scratch. The report and the screenshots the user had asked for were buried among them, in the Outputs panel and in the timeline's "files created" cards alike. Outputs recorded every file the Scratch scan or a file tool saw (ADR 0014), hidden folders included, and a file that had been deleted since stayed in the list.

## Decision

**A file in a work folder is a Work file, not an Output.** A work folder is a folder whose name starts with a dot, or one named `node_modules` or `__pycache__`. Only the folders below the place the file is in count. That place is the deepest of the Task's Scratch, its Folders, its Project's Folders and its Project's directory that holds the file. So a Folder the user keeps inside a hidden directory still has Outputs, and so does the Scratch, which sits in the hidden `~/.local`. A file outside all of those places is an Output, because there is nothing to judge it against. A hidden file outside a work folder, such as a `.gitignore` the user asked for, is an Output too. The rule lives in `concierge_core::is_work_file`.

**Every Scratch has a work folder, `.work`.** `Layout::prepare_scratch` makes it along with the Scratch, so every launch and the warm spare get one. If a file with that name is in the way, the Task runs without a work folder rather than failing to start. The prompt's Scratch sentence (ADR 0036) asks Claude to keep the files only it needs there, such as snapshots, logs and one-off scripts, and to point any tool that lets it choose an output folder at it, as Playwright does. It also says the user isn't shown anything in a folder whose name starts with a dot. The sentence is in the part every Task at a level shares, so it doesn't break the prompt cache. A Chat at Full access stays under 1,300 characters.

**The daemon records Work files and judges them as it sends them.** The store, its events and its projections don't change: the scan and the file tools record Work files the same way they record Outputs. `EntryKind::Output` and `OutputInfo` gain `work_file`. The daemon sets it from the file's path, and the Task's places as they are at that moment, each time it sends a history page, a live entry or the Outputs list. Records already in the store, such as the 80 from THE-279's Task, are judged the same way, so they are hidden without a migration. `PROTOCOL_VERSION` is 21.

**Clients keep Work files out of sight but within reach.** The timeline's turn cards leave them out of both the count and the file chips, and a turn that made only Work files gets no card. The Outputs panel lists the Outputs and, under them, a folded "Work files (N)" section that opens to list the Work files. The panel shows whenever a Task has either. "@" doesn't offer Work files: its walk already skipped hidden folders, and now the Outputs it lists first leave them out as well. `concierge outputs` lists the Outputs and says how many Work files there are besides; `--work-files` lists those instead. Following a Task in the terminal leaves them out.

**The Scratch scan counts Work files separately.** It reads up to 10,000 other files and up to 1,000 Work files. Once it passes 1,000 Work files it stops going into work folders and reports none of their files, but it still reports the Outputs. Before this, a `node_modules` of 30,000 files in the Scratch stopped the scan at its cap, and that turn reported no Outputs at all.

**A file that is gone leaves the Outputs.** `Request::Outputs` lists only files that are still there. The Linux UI's Task view checks whether each of its Task's Outputs and Work files exists every 3 seconds, and straight away when the history names a new one. It does this on GPUI's background executor, the same way it already reads files for previews (ADR 0031). A file it hasn't checked yet counts as there, so nothing flickers. A gone file leaves the Outputs panel, its count and the header button's count. Its chip in the turn's card stays: the card records what the turn did, and it still counts the file. But the chip fades, reads "Missing" and doesn't open. If the file comes back, from the trash for example, the chip comes back with a new preview.

**Storage lists the work folder on its own.** A Task with a work folder gets a `WorkFolder` item. The Scratch's size already counts it, so neither the Task's size nor the totals add it again. It can be moved to the trash by itself, and "Clean up deleted Tasks" takes it along with the Scratch. Work files in the Scratch aren't listed one by one. Work files in a Folder are, the same way Outputs outside the Scratch are.

## Considered options

- **Not recording Work files at all.** The store would hold less, but the "Work files" section would be empty for every new Task, and the records already in the store would still need hiding when read.
- **Judging a file once, when it is recorded, and storing the result in the event.** That needs a new field in the store's events, plus a fallback for old records that would have to judge them when read anyway. And attaching a Folder later wouldn't change how its earlier files were judged. Judging when sending keeps one rule in one place.
- **Hiding Work files in each client.** Both UIs and the CLI would need the same rule (ADR 0002, 0003). The daemon sends the judgement instead.
- **Recording a deletion when the scan sees a file go.** That would only catch files that disappear from the Scratch, and only at the end of a turn. A file the user deletes in a file manager, or an Output in a Folder, would stay listed.
- **Watching the files with inotify in the UI.** It would see a deletion at once, but it needs one watch per directory and drops events when its queue overflows (ADR 0014). Checking a few hundred paths every 3 seconds costs next to nothing.
- **Treating hidden files the same as hidden folders.** That would hide a `.env` or `.gitignore` the user asked for. THE-279 asked for folders only.

## Consequences

- The Outputs list and the panel no longer keep a file that is gone, which ADR 0014 said they did. Storage still lists a gone Output, as ADR 0051 says.
- A file is judged by the Task's places as they are now. Once a Folder is detached, a Work file in it counts as an Output, because nothing is left to judge it against.
- The history still holds an event for every Work file, and the timeline skips them. A Task that writes hundreds of snapshots a turn grows its history by that much.
- The Linux Task view stats every Output and Work file of its Task every 3 seconds. A Task with thousands of them would be better served by a watcher.
- The macOS app (phase 15) needs the same panel, cards and check.
