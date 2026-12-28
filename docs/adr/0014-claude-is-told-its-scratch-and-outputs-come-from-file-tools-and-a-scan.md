# Claude is told where its Scratch is, and Outputs come from file tools and a scan of the Scratch

Every Task has a Scratch at `$XDG_DATA_HOME/concierge/scratch/<task-id>/`, but only a Chat at Sandboxed or Folder access runs in it. A Task at Home or Full access runs in the home directory, and a Task in a Project runs in the Project's directory (ADR 0004, ADR 0006). Left alone, Claude in those Tasks saves files wherever it happens to be: in the user's home, or in a directory that every Task of the Project shares. So the daemon passes the Scratch with `--add-dir` whenever it isn't the working directory, and appends one sentence to the system prompt that names the Scratch and asks Claude to save new files there unless the user wants them somewhere else. That sentence is the extra system prompt ADR 0001 allows. It says nothing about Instructions or Memory.

A Task's Outputs come from two places. Shell commands write files and no event says which, so the daemon lists the Scratch when a turn starts and again when it ends. Any file in it that appeared or changed in between is an Output, whatever wrote it. A file that came and went within the turn isn't one. Outside the Scratch, the daemon only sees Claude Code's file tools. When Claude calls Write, Edit, `MultiEdit` or `NotebookEdit` on a file outside the Scratch, the daemon notes the file and whether it exists yet, and if the call succeeds the file is an Output, created or changed. File tool calls made by a subagent count as well, though its messages still stay out of the Task's history.

## Considered options

- **Reading Claude Code's `tool_use_result` field**, which says whether a Write created or updated its file. The field is undocumented and sits outside the stream-json shapes `concierge-claude` parses, so it could change in any CLI release without notice. Checking whether the file exists when the daemon reads the call gives the same answer in nearly every case, from something we control, and the Scratch, where most files land, doesn't depend on it at all.
- **Scanning the Project directory and the Folders as well.** Every Task in a Project shares its directory, so a scan there can't tell which Task wrote a file when two run at once. Folders can hold far more files than it is reasonable to list on every turn. A Scratch belongs to one Task and is usually small.
- **Watching the files with inotify** instead of listing them. It sees each write as it happens, but it needs one watch per directory, it drops events when its queue overflows, and phase 13 would need a second implementation for macOS.

## Consequences

- A file a shell command writes outside the Scratch is not an Output. Claude is asked to keep its files in the Scratch, so this mostly affects files the user asked for somewhere else.
- Outside the Scratch, created or changed is a best guess. The daemon reads the call before Claude Code runs it whenever Claude Code asks permission first, which it does for every write the user's own rules don't already allow. A write those rules let through at once can run before the daemon reads the call, and then a new file counts as changed. A file a file tool wrote and something later deleted stays in the list.

  Update (ADR 0299): Claude Code now waits for the daemon at its `PreToolUse` hook before every write, rules of the user's own included, so those rules no longer let a write run ahead of the daemon. Created or changed stays a best guess.

  Update (ADR 0057): the Outputs list now leaves out a file that is gone, wherever it was, and a file in a hidden folder is a Work file, kept apart from the Outputs.
- Inside the Scratch, Outputs reach clients when the turn ends rather than as each file is written.
- The Scratch path is part of every `claude`'s arguments and system prompt, so a warm spare (`WarmSpare`) only fits the Task whose Scratch it was started with. The daemon doesn't use spares yet; whoever adds them has to start one for a known Task.

  Update (ADR 0023): the daemon now keeps a warm spare. It starts it for a Task id and Scratch it reserves ahead of time, so the spare fits the Task that takes it.

  Update (ADR 0036): the Scratch sentence is now one part of a longer appended prompt that also tells Claude it runs in Concierge, what the Task is and may do, and, at Full access, how to drive Concierge with its terminal client.
- A scan stops at 10,000 files. A Scratch larger than that is left to the file tools, because a partial listing can't tell a new file from one the previous listing never reached.

  Update (ADR 0057): Work files count apart, up to 1,000. Past that the scan reports none of them, but it still reports the other files.
- The last listing lives in the daemon's memory. After a restart, the first turn starts a new baseline, and files written while the daemon was down aren't reported.
