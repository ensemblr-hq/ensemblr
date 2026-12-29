# A repository can have an Automations Machine of its own

Applies to Ensemblr. Amends ADR 0275, 0276 and 0279.

ADR 0276 runs every repository's automations on one Machine. The user now wants one project's pickups on one computer and another's on a second.

## Decision

### A default, and a choice for a repository

The Fleet's one selection becomes the default. The user can choose another Machine for a repository, named by its normalised `origin`, and its pickups and commands go there together. A repository without a remote always uses the default.

The first choice gives a repository a row of ADR 0276's two numbers, and the row stays. Revisions count over the default and all rows. A repository without a row goes by the default's numbers as before.

A repository follows the default while its newest pick is the default's newest pick. "Use the default" picks the default's Machine once more, for the default, for every follower and for this repository. Moving the default picks the new Machine for the default and every follower at once, and leaves the exceptions.

A choice carries which Machines the user was shown: the default, and the Machine of each repository it is about that has one of its own. The daemon hears the Fleet first and then compares them under the change lock. It refuses with `SelectionChanged` when they differ, so nobody moves a repository to a default they didn't see. Switches the dialog turned before that stay, and it names them.

### What a Machine owes a repository

Two rules are added to ADR 0276's:

1. **A Machine that owes a stop under the default owes it to every repository with a row, until it has an entry there.** The selected default Machine counts too. A Machine writes its entry once it knows of the row and has no work of that repository left.
2. **A confirmation for the default carries the rest.** In the same list the Machine writes, for each row it has no entry in, that it still owes that repository.

So a move waits only for work of the repository that moves. A run stays charged to the repository it started under, also when `origin` changes meanwhile.

### Repositories that can take the same issue

A reading of the trackers is discarded when the picked Issue links or the connected tracker accounts change while it is made. A resolution and a pickup's run compare both before they publish, the run compares them again as it records each Session, and the Project is then resolved once more.

Two repositories on two Machines could each start an agent on one issue. Each Machine publishes in the Fleet's list which Linear teams and projects, Kaneo projects and forge repository its pickups take issues from, by the trackers' ids. Each Project keeps its last resolved domains in local storage, scoped to its Machine key. A restart reads those domains before publishing. Only valid approvals, an explicit enable candidate and outstanding work contribute; invalidated approvals count as off. A successful resolution can withdraw domains only after their approved pickup and outstanding work no longer need them. A turn-on that is refused, for whatever reason, takes its candidate's domains back.

A choice, or turning a pickup on, is refused when it would put two repositories that meet on two Machines. Every start checks again. It holds while another Machine runs, or is still stopping for, a repository that meets this one. A Machine whose sources grow publishes them and asks the Fleet again before it starts anything. Taking over a repository counts as growth when pickups are on there or this Machine has published sources, whether the choice arrived locally or by merge. It clears the previous ask and raises admissions under the change lock, so a round already under way cannot count. With a completed exchange of whole lists between two contenders, at least one sees the other and holds. Reachability alone is insufficient.

Before confirming any stop or writing any repository entry, a Machine publishes the sources of pickup work it already has, including work from disabled pickups and pruned reports. Work without attributable sources or a repository publishes the reserved empty forge domain under its Workspace's name, which the other Machines show. It holds every scope on them, even commands without pickups, while its Machine runs or still stops for anything. Restore the clone or tracker so the work can be identified, or archive its Workspace once it is finished. If that Machine won't come back, move its repositories away and give it up. Saved Session sources and charges are read even when the clone is unavailable, and work without a charge then goes by the repository saved with its Project's domains. An unknown source prevents neither merging another Machine's list nor a choice; it prevents this Machine from confirming its own stop. Domain resolution runs on enable and disable, successful refresh, link and account changes, pickup searches and startup, including while starts are held. These events are coalesced; idle engine ticks do not search trackers. Resolution reads domain metadata, not ready issues, and holds neither a Project's gate nor the change lock while it waits. A failed read, in a pickup's own run too, keeps the last Project entry beside what could be read and retries after a growing pause, capped at five minutes, which the next event ends. Old issue markers are polled only inside a Fleet: for Projects charged to a repository this Machine owes a stop for, and for Sessions waiting on a source withdrawal. A Session without a snapshot waits for no withdrawal while its own pickup is on. Saved domains and snapshots change only under the change lock. The next settlement round after a Workspace is archived or deleted, or a Project removed, drops theirs, and drops the charges of idle Projects without asking a tracker.

Two projects of one Linear organization don't meet. A team and a project do, unless the link narrows the project to other teams.

### Why two never run at once

ADR 0276's assumptions hold here, and the selection received in common is one of the default. Its two facts, that lists travel whole and that a stop is final, are joined by two more:

- **Rows don't go.** A Machine that knows a repository's row starts nothing there under the default any more.
- **A Machine's word for a repository** is its paid entry in the row, or a stop for the default whose list has no debt for that row. In the second case it didn't know of the row, so it had ended all its work.

Say E has a run of a repository that it started under choice *p*, and F may start one under *q*. Each is a choice of the default or of the row.

1. **F knows *p*.** If both are choices of the row, F has E's stop for *p*. If *p* is of the default and F goes by the row, F needs E's word. If F goes by the default, it has E's stop for *p*, and no row came with it, so E knew of none. Each time E's run is over. If *p* is of the row, F knows the row and goes by it.
2. **E knew *q* when it started.** The same with the roles changed: E had F's stop or F's word. So F can't start under *q*.
3. **Neither knew the other's.** Take the newest choice *m* of the default that both have received. It names G. E and F each have G's word for *m*, or are G.
   - **G is a third Machine.** It gave one of the two words first, and the other includes what G knew then: the reason for the first. If the reason is a newer choice of the default, *m* isn't the newest in common. If it is the row, both E and F know the row, so *p* and *q* are choices of the row and have one in common. ADR 0276's argument then holds for the row's numbers alone.
   - **G is E.** If E gave its word before it started the run, both know the reason, and the same follows. If later, E knew *p* by then, so F knows *p*.
   - **G is F.** The same, the other way round.

A model with three Machines and two repositories tried every order for two choices made apart (1,703,538 states), and for four choices not made apart on one repository (10,847,094). No state had two Machines running. For three choices made apart it saw 20 million states, not all. Without either added rule it finds two Machines running.

A give-up confirmation carries the exact displayed set of repository scopes, stopping picks and newest scope picks. A changed set is refused. One transaction pays each actual debt, including synthetic zeros, without paying a still-selected scope or a newer pick.

An unreadable clone retains its last readable key and otherwise holds; it never falls through to the default. Keys with queries or fragments are refused. Checks inside a transaction use the key captured before it. Rows and publications carry the local Fleet key and are dropped when it differs; outstanding charges remain.

## Limits

ADR 0276's and 0279's limits hold for each repository. New ones:

- **A new default can hold an exception up.** If it slept since that repository got its row, the repository waits until it wakes and writes its entry.
- **Choices made apart can leave a follower on the old default.** It shows as an exception, and nothing moves it.
- **Repositories without a row move together.** A default move waits for the work of all of them.
- **Sources that grow without a completed whole-list exchange between contenders** can both start until their lists meet. A handshake or a reply whose merge failed is insufficient.
- **A message can wake a Session as its repository stops.** A Machine looks at its Sessions once more as it installs a stop. Sending takes the Session's own lock, not the Fleet's, so a message sent after that look wakes the Session, and it works on beside the new Machine's.
- **An issue moved to another repository's project** while an agent works on it can be started again there.
- **Legacy Linear work without a saved source snapshot** holds its known team until its Workspace is archived, or until it drains once the pickup is off or a stop is owed, even if its pickup originally narrowed a project. New Sessions keep the precise domains they started with.
- **An unnarrowed project and a team of its organization are refused** even when they share no issue.
- **One forge repository under an old and a new name** counts as two until a pickup finds an issue there. Its commands can run under both.
- **A member on the release before** refuses the connection. While it owes a stop, it holds the repositories that moved away from it.
- **Project-wide charges can hold an old repository after its own work ends** if work under a new origin keeps that Project busy. Only jobs whose own permission now fails are cancelled.
- **Rolling back** hides the choices on that Machine. A default Machine that is rolled back runs every repository again, beside the ones chosen for some. The choices stay in the store with the stops they hold, and come back with the next update while the Machine has the same Fleet key. That is harmless, because they merge with the Fleet's as the higher of each.

## Considered options

- **One Machine that orders all choices.** It closes the gaps for choices made apart. Every choice would wait for that Machine, which may be asleep.
- **Enter every row before confirming the default.** A default move would wait for the agents of a repository that had already moved away.
- **A stored mark for "follows".** Two lists could merge into a mark that points at another Machine than the default's.
- **The default Machine hands out each issue.** The user turned it down: no pickup starts while that Machine is off.
- **One Machine for a whole Linear organization.** It would also cover an issue that moves between projects, and refuse two projects on two Machines, which is what was asked for.

## Consequences

- Three small tables are made when the store opens: for the rows, for what each Project's work is charged to, and for the Workspaces whose start was interrupted. Such a Workspace doesn't hold its issue while it has no Session at all, also after the run's report was pruned. What Machines take, the durable Project domain map and Session domain snapshots are values in `local_settings`. Each new pickup Session saves its resolved source domains there in the same transaction as the Session and charge; old work without that snapshot is discovered conservatively. `user_version` stays (ADR 0275).
- `PROTOCOL_VERSION` 104 covers this. The names of linked teams and projects, and of a Workspace whose work can't be attributed, now travel between the Machines of a Fleet.
