# Storage's Tasks can be picked and deleted together

Settings' Storage section (ADR 0051) listed every Task with its files, but deleting a live Task still meant finding it in the sidebar and answering its question, one Task at a time. Clearing out a Project's old Tasks meant doing that for each of them. The section is now where Tasks are managed as well: each Task in its list has a checkbox, and the picked Tasks go together.

## Decision

**The section is called "Tasks and storage".** It keeps everything ADR 0051 put in it. The list of Tasks moves up, right under the totals, above "Clean up deleted Tasks".

**Every live Task can be picked, and a deleted Task while its Scratch or session files are still there.** A deleted Task with only Outputs left in Folders or the home directory can't be picked, since deleting it again would take nothing; its checkbox says to remove those files one by one. "Select all" picks every Task the list shows. Changing what the list shows (Live, Deleted, a Project) unpicks the Tasks it hides, and so does a new report that no longer lists them, so what goes is what the user sees checked.

**A picked live Task is deleted as the sidebar deletes it, with no Outputs picked.** Its conversation goes, and the daemon moves its Scratch and session files to the trash. The files it made outside its Scratch stay, as they do with "Clean up deleted Tasks": the question has no room for a checkbox per file of every Task, and those files are the user's.

**A picked deleted Task gives up what "Clean up deleted Tasks" would take from it**, the items the daemon marks `cleanup`: its Scratch and its session files. Nothing else.

**One question lists every Task with the space it frees, and the total.** It says how many of them were deleted already. Saying yes deletes the Tasks the question listed, worked out when it opened, not whatever is checked by then.

**The app sends the requests the daemon already answers.** It sends `Request::DeleteTask` for each live Task, one after another, then one `Request::TrashFiles` with the deleted Tasks' files, then shows the report the trash answered with, or measures again when nothing went to the trash. A Task the daemon refuses doesn't stop the others: the pane says how many it refused and why it refused the first. The run takes the pane's one-at-a-time slot, as moving files to the trash does, so the pane's buttons are disabled until it ends.

## Considered options

- **A `Request::DeleteTasks` that names several Tasks.** The daemon would loop over `Registry::delete_task`, which is what the app's loop does now. It would cost a protocol version and an entry in the Computer use guard, and it would decide nothing the daemon doesn't already decide for each Task: what a deletion takes stays the daemon's call (ADR 0003). The CLI can't delete Tasks at all, so no second client needs it yet.
- **A Tasks section of its own beside Storage.** The list, its filters and each Task's files would be split across two panes, or built twice.
- **Offering each picked Task's Outputs outside its Scratch in the question.** With ten Tasks that is a long list of checkboxes, and ADR 0051 already keeps those files out of every bulk action.
- **Keeping Tasks picked while a filter hides them.** A Task picked under one Project would then go with a deletion asked for under another, where the user can't see it.

## Consequences

- Deleting fifty Tasks takes as long as deleting each from the sidebar, since each deletion waits for its files to reach the trash. The pane's buttons stay disabled meanwhile.
- If the daemon goes away halfway, the Tasks deleted so far stay deleted, and the rest are reported as refused.
- While Computer use runs, the daemon refuses the trash (ADR 0051), so a picked deleted Task's files stay and the pane says why. Live Tasks are still deleted, as the sidebar deletes them then.
- The code and the section's element id keep the name Storage.
