# Removing a repository removes every clone the app is connected to

Applies to Ensemblr. Amends ADR 0189.

The app shows every clone with one `origin` as one row, but removing it reached one clone. The same row stayed, now standing for another Machine, and it took one removal per clone.

## Decision

**One confirmation removes every clone behind the row on the Machines connected at that moment.** The app sends each clone's Environment its own `RemoveProject`, for the clones the dialog counted and no others: a Machine that connects while the dialog is open keeps its clone. They are Fleet members, Environments reached over SSH, and two clones on one Machine alike. The daemons and the protocol don't change.

- The dialog counts Workspaces over all those clones, and refuses as a whole while any of them has live or locked ones, naming the Machines.
- A Machine that refuses or fails after that doesn't hold up the others. Each failure is said as it lands, naming the Machine and why. It doesn't claim the Machine kept its clone: with a lost connection the removal may have happened.
- A Machine that can't be reached, this one's own daemon included, keeps the repository, and the row shows it again once that Machine is back. The dialog says so, and the user accepted it.

`ensemblr project remove` still removes the one Project it names, on its own Machine.

## Considered options

- **A removal recorded in the Fleet's list**, which every Machine applies when it hears of it. Rejected: it needs a store table, a worker and a protocol version, and it deletes archived Workspaces on a Machine long after the click.
