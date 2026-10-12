# The user deletes Tasks and Projects and orders the sidebar by dragging

The sidebar's menu could rename, pin and move a Task, but nothing deleted one, and a Project could only be made. Dragging ordered the pinned Tasks and nothing else: unpinned Tasks followed their last activity and Projects their names, so dropping a Task on its neighbour, or a Project anywhere, changed nothing. The user asked to delete Tasks, to rename and delete Projects, to drag Tasks and Projects into the order they want, and to fold a Project's Tasks away.

## Decision

**Deleting a Task forgets it everywhere but the log.** `DeleteTask` stops the Task's `claude`, winding down a turn in progress, and then records `TaskEvent::Deleted`, so nothing Claude says lands after it. The projections drop the Task's row, its Outputs and its search entries, and the daemon removes its Scratch with the files Claude made there. Files it changed in the user's Folders stay. The Task list's subscribers and the Task's own get `Update::TaskDeleted`, and from then on every request about the Task fails as it would for a Task the daemon never knew. The Task's events stay in the log, which ADR 0011 keeps append-only for sync. The same words also stay in Claude Code's transcript under `~/.claude/projects`, which Concierge doesn't own. Erasing both is a separate decision.

Update (ADR 0051): a deleted Task now moves to a projection of its own with its Outputs, so Storage still lists the files it left. Its Scratch and its Claude Code session go to the trash rather than being removed, along with the Outputs the user picks in the confirmation.

**Deleting a Project lets its Tasks go.** `DeleteProject` moves every Task in the Project out of it, archived ones too, the way `MoveTask` to no Project does. The Tasks stay, outside any Project, and resume their sessions there. Then it records `ProjectEvent::Deleted` and removes the Project's directory, and the Instructions in it. Claude Code's Memory for that directory stays where Claude Code keeps it. The daemon refuses to delete a Project an Automation runs in, because the Automation's Runs would have nowhere to go; the user changes or deletes the Automation first. Nothing is recorded in a Project once its deletion is: a Task's start, a move and an Automation's save check the Project again under a lock that the deletion holds while it records. The store keeps a deleted Project, marked deleted and left out of every list and lookup. A Task that left it may have its transcript in the directory's entry under `~/.claude/projects`, and below Full access the sandbox shows a Task its transcript only in the entries of Projects the store knows (ADR 0028).

**An unpinned Task has a place.** The sidebar lists the unpinned Tasks of a Project, and those in none, by place, the highest first. A Task's place is when it started or when the user last wrote in it, as a hybrid logical clock reading, or where the user dragged it, whichever came last. `PlaceTask { task, next_to, below }` puts a Task just above or below `next_to`, in `next_to`'s list, with a place between its new neighbours', and `TaskEvent::Placed` records it. On the way the Task is unpinned, and moves into `next_to`'s Project or out of its own as `MoveTask` would, so one drag is one request. The daemon gives places the way it ranks pinned Tasks, halfway between the neighbours, and gives the whole list new places only when the neighbours have no room between them. Claude's own work doesn't move a Task, so a Task the user just dragged stays there while Claude finishes its turn, and goes back to the top when the user next writes in it. Last activity is unchanged: it still orders `ListTasks`, and placing a Task isn't activity.

**A Project the user placed has a rank.** `PlaceProject { project, before }` ranks Projects as pinned Tasks are ranked, and `ProjectEvent::Placed` records it. Projects come in rank order, and the ones never placed follow them by name. Until the first drag the list looks as it always did, and that first drag ranks every Project in the order shown. A new Project goes below the placed ones.

**The Linux sidebar.** A Task's right-click menu gets Delete. A Project's right-click menu, and the menu behind its ⋯ button, have Rename, Instructions, Attach Folder and Delete. Both Deletes first ask in a dialog that says what goes and what stays. Rename edits the Project's name in place, as it does a Task's title. A Task dropped on an unpinned Task takes its place in that Task's list, leaving the pinned Tasks or its Project on the way; dragged down its own list it lands below the Task it's dropped on, otherwise above, as among the pinned Tasks. A Project dropped on another Project takes its place the same way. Clicking a Project's row folds its Tasks away or brings them back, and a folded Project still shows the open Task. Which Projects are folded is kept with the rest of the Main window's layout in `main-window.json`: it's the UI's own state, and changes nothing a Task does.

## Considered options

- **Erasing a deleted Task's events.** The log would have to allow rewriting, which ADR 0011 rules out for the sake of sync, and Claude Code's transcript would keep the words anyway.
- **Delete as a second name for Archive.** The archive keeps everything and has no view in the Linux UI yet. The user asked for a way to delete.
- **Deleting a Project's Tasks with it.** That throws away work without a look at each Task. Deleting them one at a time still works.
- **Placing unpinned Tasks by every activity.** A Task Claude was working in would jump back to the top straight after the user dragged it down.
- **A list the user orders by hand alone.** The Task the user just wrote in would no longer come to the top.
- **Folding Projects in the daemon.** Folding changes nothing a Task does, so it belongs with the window's layout, as the sidebar and the Outputs panels do.

## Consequences

- `PROTOCOL_VERSION` is 8: `TaskInfo` has `place`, `Update` has `TaskDeleted`, and there are `DeleteTask`, `PlaceTask`, `PlaceProject` and `DeleteProject`.
- Migration 5 adds `tasks.place`, `projects.rank` and `projects.deleted`. Fold version 6 rebuilds the projections, which places every Task by when it started or the user last wrote in it.
- Phase 18 has to keep a deleted Task or Project deleted: an event about one that another Machine wrote, or sends, after the deletion would otherwise bring part of it back.
- A Run whose Task was deleted stays in its Automation's history.
- The CLI has `concierge delete` and `concierge project delete`.
- The Mac app (phase 15) can show the same sidebar through the same requests.

Update (ADR 0063): The Mac app is this same GPUI app, so what this ADR left for the Mac app needs no work of its own.
