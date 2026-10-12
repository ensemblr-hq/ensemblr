# A Run outlives its Task, and the UI says when a Task is gone

Deleting a Task that an Automation started left its Run in Run history as "Completed · Untitled". Clicking the Run opened an empty New Task screen with a spinner that never stopped and the error "There's no Task". The Run still held the Task's id, but the `tasks` row was gone. One such orphan already exists on disk.

A Run records what the Automation did, so it stays when its Task goes. This ADR makes four changes:

- **The store works out whether the Task is gone each time it reads Runs.** `run_history` and `run_summary_of_task` select `NOT EXISTS (SELECT 1 FROM tasks WHERE tasks.id = runs.task)` as `RunSummary::task_deleted`. Nothing is stored: no new column, no new event, no `FOLD_VERSION` bump. Deleting a Task still only drops its `tasks` row, so a Run whose Task was deleted is found the same way as one orphaned before this change.
- **The Run says so on the wire.** `RunInfo` gets `task_deleted` (`#[serde(default)]`) and no title. `RunState::resolve` takes it: a Run with no outcome whose Task is gone is `Interrupted`, because nothing can still be running it. A Run that already ended keeps its outcome. `Request::RunOfTask { task }`, answered with `Response::RunOfTask { run }`, tells a client whether a Task is a Run, deleted or not.
- **Deleting a Task that is a Run ends the Run.** If the Task's first turn hasn't ended, its actor records `RunEnded` as interrupted before it records the deletion, so the Run closes now and not at the next daemon start. The Automation engine follows a Run's work through the Task's status, so nothing else needs releasing.
- **The Linux UI and the CLI say it.** The Run history row reads "Task deleted" with its tag, trigger and time, and opens nothing. Before the delete confirmation, the Linux UI asks `RunOfTask` and adds "This Task is a Run of <Automation>. Run history keeps the Run, without its conversation." The sentence is left out when the lookup fails or takes longer than half a second, the Task isn't a Run, or the Automation isn't listed, so the lookup never holds the question back for long. When `attach` fails with `UnknownTask`, whether from a Run, a search result or `concierge attach`, the Task view shows "This Task was deleted" with a Back button, never the New Task screen. The CLI prints "There's no Task <id>; it was deleted or never existed." and exits non-zero, and its Run table shows `(task deleted)`.

## Considered options

- **A `task_deleted` column on `runs`, set when the Task is deleted.** It needs a fold-version bump and a rebuild, depends on the order of the Run's and the Task's events, and leaves Runs that are already orphaned to a separate pass.
- **A `RunTaskDeleted` event.** It has the same ordering and migration problems, and records something the `tasks` table already says.
- **Dropping the Run when its Task is deleted.** The Automation's history would lose what it did, and its last Run would move backwards.
- **Relying on the Task list's `Deleted` event alone.** A Task deleted while the UI was closed never produces one, so `attach` has to handle `UnknownTask` anyway.

## Consequences

- `PROTOCOL_VERSION` stays at 15. `RunInfo.task_deleted` defaults when absent, and `RunOfTask` ships in the same release as ADR 0046.
- `Reader` gains `run_summary_of_task`, and `RunSummary` gains `task_deleted`.
- The Mac app has no Run history or Task view yet and takes this up in phase 15.

Update (ADR 0063): The macOS app is the GPUI app, so it has the Run history and the Task view that Linux has.
