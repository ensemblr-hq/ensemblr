# Storage lists a deleted Task only while it has something on disk

Storage listed every deleted Task (ADR 0051). On the machine where THE-296 was found, none of the 41 deleted Tasks had a Scratch or a Claude Code session file left, so the list held 41 rows of "0 bytes" with nothing to clean up, and the Tasks that did take space sat below them.

## Decision

**A deleted Task leaves the Storage list once none of its items is there.** The daemon leaves it out of the report's `tasks` when it has no Scratch, no work folder, no Claude Code file and no Output still on disk. Whether an item exists decides, not its size, so a deleted Task with an empty file left still shows. The report's new `hidden_deleted_tasks` counts the Tasks left out.

**The daemon decides it when it answers.** `Request::Storage` and the report in `TrashOutcome` both leave them out, so a deleted Task leaves the list in the answer to the move that took its last file. The scan behind both answers still holds every Task, so a refusal can say why one of their paths stays. `Request::TaskStorage` still answers for any Task, live or deleted.

**The history keeps the record.** Nothing is removed from `deleted_tasks`, so Run history (ADR 0047) still shows Runs whose Task was deleted.

**One quiet line under the list says how many are hidden**, as in "41 deleted Tasks with nothing left on disk are hidden." `StorageReport::hidden_line` in the protocol writes it for both UIs. Settings shows it while the list can show deleted Tasks from every Project, so not under Live or a Project filter. `concierge storage` prints it under its Tasks.

## Considered options

- **Leaving out deleted Tasks at 0 bytes.** An empty file or folder that is still there would hide its Task, and that file still needs cleaning up.
- **Filtering in each UI.** The report would still carry every row, and the app and the CLI would each carry the same rule, against ADR 0003.
- **Removing a deleted Task's record once its files are gone.** Run history needs it.
- **A count per Project**, so the line could show under a Project filter too. The report would grow a list for a line that matters most with no filter on.

## Consequences

- A Task deleted with nothing outside its Scratch leaves the list as soon as its deletion moves the Scratch and the session to the trash.
- A file restored from the trash brings its Task back on the next measurement: the daemon works out what to hide each time and remembers nothing.
- The daemon and its clients move to protocol version 29.
