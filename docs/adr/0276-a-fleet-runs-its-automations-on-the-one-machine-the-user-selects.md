# A Fleet runs its automations on the one Machine the user selects

Amended by [ADR 0316](0316-a-repository-can-have-an-automations-machine-of-its-own.md): a default Automations Machine with repository choices and shared-issue checks. [ADR 0317](0317-the-app-says-when-an-automation-needs-the-user.md) replaces the notice after the upgrade.

Applies to Ensemblr. Amends ADR 0189, 0195, 0250 and 0259. ADR 0275 covers issue pickup.

ADR 0250 keeps an automation's switch on one Environment. A user who turns the same automation on at a desktop and at a server gets every run twice. With a pickup, two agents then work on one issue. The user wants to choose one Machine, change that choice from any Machine, and be sure that no other one starts anything.

## Decision

### One selection for the Fleet

**The user selects one Machine of the Fleet, and only that Machine's daemon starts automations.** The selection covers every repository and both actions. Settings and the CLI set it from any member.

- With no selection, nothing runs in a Fleet. That is so before the first selection and after the selected Machine was removed.
- A Machine outside a Fleet runs what is turned on there.
- Nothing moves by itself. When the selected Machine is off or lacks a repository, nothing runs there, and Settings on every Machine says why.
- What a pickup starts stays on the Machine that started it.
- Turning an automation on works on a Machine that isn't selected. Settings turns on what the user confirmed at the new Machine first and selects it last.

### The selection is in the Fleet's list

**The Fleet's list (ADR 0195) carries it, and ADR 0259's item exchange doesn't.** The exchange settles two versions of an item by keeping the one with the higher stamp and dropping the other. The dropped version may name a Machine that is still running, and nobody would wait for it any more. The exchange is also refused while a keyring is locked, and a selection holds no secret. The list is merged field by field, stored in one transaction and always sent whole. The app passes it on too, between two Machines that can't dial each other.

**For each Machine the list holds two numbers:**

- `picked`: the last selection that named it.
- `stopped`: the last of its selections it has stopped for.

A selection's number is one higher than the highest the selecting Machine has seen, with that Machine's key to break a tie. No clock takes part. **A merge takes the higher number of each.** The order and the number of merges don't matter, so a lost, late or repeated message does no harm.

**The rest is worked out from these numbers:**

- The selected Machine is the one with the highest `picked`.
- The stopping list is every other member whose `picked` is higher than its `stopped`.

A move therefore puts the old Machine on the stopping list without another write. After A → B → C, C waits for A and for B. When two selections conflict, the losing one is on the list.

Machines are named by their Fleet key. A Machine that leaves and joins again has a new key and inherits nothing. A removed Machine's numbers count for nothing on the stopping list. If it was selected, nobody is selected, since going back to an earlier selection could revive a Machine that others already count out.

### The rule for firing

A daemon in a Fleet starts a run only when all of these hold:

1. The newest selection names it, and it is a member.
2. It has not already stopped for that selection.
3. The stopping list is empty.
4. It has tried to reach the Fleet since it started or last woke.

**One function decides every start,** together with the approval check of ADR 0250: an interval, a catch-up, a wake, Run now, a queued command right before its process, and each issue of a pickup. A refusal names the reason and the Machine. A tick that is refused uses nothing up, so an overdue automation fires once when its Machine may run again.

### The confirmation

**A Machine that was selected and no longer is owes a stop.** It cancels its runs that have no process yet. It confirms once all of these hold:

- it starts nothing more;
- none of its runs is queued or running, and no process of an earlier daemon is left that it couldn't account for;
- none of its pickups' Sessions is at work, and no issue such a Session was started for still carries the ready marker of its block.

A running command ends by itself, and so does a pickup's Session. A pickup run under way creates no further Workspace. A Session waiting for a usage limit to reset with Continue at reset armed is still at work.

**A confirmation is bound to the exact selection it stops for.** The Machine writes that selection's number as its `stopped`. If it is selected again meanwhile, the new number is higher and the old confirmation doesn't cover it.

**The tracker is asked for that one issue, by its own identity,** and no board is read for it. The answer doesn't depend on the repository's Issue links or its present remote. An issue Linear or Kaneo no longer has, or one that is closed, is let go. Another block's marker doesn't count: the issue has been handed on.

**What can't be told counts as still at work:** a tracker that can't be read or doesn't find the issue on GitHub or GitLab, an account that is gone. When the marker is no longer known, because the block is gone and its report pruned, the tracker is asked all the same: a closed issue is let go, and an open one holds the Machine back while its status, or a label it has, could be the marker.

**The start of a run and a confirmation take the same lock,** the one every change to the list takes. A run is recorded only while the rule holds, and a stop is confirmed only while no run is open. The order is the Project's gate, then this lock, then the Project's lock, then the store. Nothing that holds this lock waits for a gate.

### From the last check to the process

**The queue gets both guards.** ADR 0268 has an automation hand its Project's gate to the Compute queue, which keeps it until the process has its watcher. The Fleet's lock now goes with it. A move or a leave lands before the last check, and nothing starts, or after the process is watched. A pickup holds the lock only while its run is recorded. It asks again right before the Workspace is recorded and right before the Session is opened, without the lock, so git at work on a Workspace holds back no request of the Fleet. Its run stays open until the Session has its first message, so the Machine confirms no stop before then.

**An automation's process waits on a pipe before it runs its command.** A daemon could be killed after it started a process and before it wrote down the process group. The next daemon would find no trace of the command and confirm a stop while it still ran. The process therefore waits until its group is recorded for that run. If the pipe closes first, the process ends. If the group can't be recorded, nothing runs. A recorded group that the sweep at start can't settle counts as an open run, for starting and for confirming, until a later sweep settles it. The release before recorded no run for a group, so one it left that the sweep can't settle counts as an open run of every Project.

### Start and wake

**A selected Machine asks the Fleet before it fires, after each start and each wake.** Each try dials every member at once and gives them five seconds in total. A selection it missed is installed before the try counts as over. One member's answer ends the asking, and so does a refusal: a member that turns this Machine away at the handshake has answered, with nothing, while a refused TCP connection is no answer. A connection that ends during the handshake counts as a refusal too, though something in between, such as a proxy, may have ended it before the member proved who it is. Other I/O errors don't. While no member answers, as on a laptop whose network isn't up yet, the Machine tries again until 30 seconds after the start or the moment it noticed the wake. Then it counts as having asked and fires, because a Fleet whose other Machines are asleep has to work. What comes back after the Machine changed Fleets is dropped. A Machine whose Fleet key can't be read hasn't asked, and waits. Amended by [ADR 0279](0279-a-machine-a-fleet-member-turns-away-starts-no-automation.md): a member that doesn't admit this Machine holds it, so it starts nothing.

**The daemon notices a wake from two clocks,** one that counts sleep and one that doesn't. They are compared at the last check too, so a Machine that slept between the question and the start asks again. A sleep under five seconds is ignored. On macOS the two clocks also drift apart by seconds over days, which costs one more ask and can hide a sleep of a few seconds more than five. No clock can be read in the same instant a process starts, so a Machine that falls asleep between the two starts that run when it wakes.

### "It won't come back"

**When a stopping Machine is gone for good, the user can take it off the list.** Any member then writes its `stopped` for the selection the user saw, and refuses if it has changed. The dialog says that the Machine can run until it reaches the Fleet again. Removing it from the Fleet does the same, with one question.

### Joining, leaving and the upgrade

**A Machine that joins owes a stop for what it ran by itself.** It gets a number below every selection, so it selects nobody. The selected Machine starts nothing new until the joiner's work has ended.

**A Machine that leaves, or learns that it was removed, turns its automations off.** The approvals go in the first transaction of ADR 0259's leave, with a mark that it is leaving. A daemon that is killed in between finishes from that mark. An `enable` that was waiting for a fetch checks before it writes that the Machine is in the same Fleet as when the user asked. A join that overtook it refuses it because the selection changed; only a leave says that the Machine is leaving. The user turns automations on again there. From that point it starts nothing, but a command already running and a pickup's Session at work run on to their end.

**After the upgrade nobody is selected.** A Fleet's automations stop, with their approvals kept, until the user selects a Machine. Every member shows a notice. Outside a Fleet nothing changes. A member on an older Ensemblr refuses the connection, never hears of the selection and still runs what is on there. Settings names it, and the guarantee starts once it is updated.

**Only the user selects.** The requests ride the daemon's socket and the Fleet's connection, which are closed to agents (ADR 0237), and the Control layer has no op for them.

### Why two never run at once

This holds under five assumptions. The limits below say what happens without them.

- The two Machines have received at least one selection in common.
- Neither ran automations by itself when it joined.
- No Machine was removed or given up.
- No store lost something it had written.
- Every member runs this version and follows the rule.

Two facts carry the argument:

- **Lists travel whole.** Whoever has a Machine's stop also has everything that Machine knew when it wrote it, including the later selection that made it stop.
- **A stop is final.** When a Machine writes it, its runs under that selection are over, and it starts no more under it.

Say E has a run it started under selection *p*, and F may start one under selection *q*.

1. **F knows *p*.** Then F has E's stop for *p*, so E's run is over.
2. **E knew *q* when it started.** Then *p* is the newer one, and E had F's stop for *q*. F can't start under *q*.
3. **Neither knew the other's.** Take the newest selection *m* that both have received. It names some Machine G, and *p* and *q* are both newer.
   - **G is a third Machine.** E and F each have a stop of G's that covers *m*. G wrote one of the two first, and the other includes everything G knew at that point. So both have the selection that made G stop the first time, and it is newer than *m*.
   - **G is E.** F has E's stop for *m*. If E wrote it before it started the run, both have the selection that caused it, which is newer than *m*. If E wrote it later, E knew *p* by then, and so F knows *p*.
   - **G is F.** The same, the other way round: E had F's stop for *m* when it started, and both have the selection that caused it.

   Each contradicts that *m* is the newest in common, or that F doesn't know *p*.

A separate model of the rule agrees. It tried every order of steps up to a depth of seven with a fixed set of Machines, 391,375 states, and every order for at most two moves, 7,765 states. No state had two Machines running.

## Limits

Settings and the `ensemblr` skill's reference state these:

- **A Machine that was removed or given up on runs until it hears of it.** Hearing of it stops new starts. What is running by then finishes. Amended by [ADR 0279](0279-a-machine-a-fleet-member-turns-away-starts-no-automation.md): a removed Machine also stops once a member turns it away, and members go on telling it after a restart.
- **Machines that haven't met run by themselves, and finish what was running when they meet.** This covers a Machine that joins with work under way, and two Fleets that merge. Nothing new starts anywhere until that work has ended. In the same way, two selections made on Machines that can't reach each other can both run until they meet. This takes two first selections, or a Machine that was given up on or removed: no running Machine is then left to hold the second selection back. Both dialogs name the members that can't be reached.
- **After a move an issue can be started a second time.** The new Machine doesn't know the old one's Workspaces. An issue that is ready again, or a Session the user resumes on the old Machine while its issue is still ready, can lead to it.
- **A Machine restored from an old backup can believe that it is still selected** until it reaches the Fleet. A power cut that loses the last write does the same.

Three more belong here only:

- A cloned disk gives two Machines one key (ADR 0192). Both are then the selected Machine.
- Sessions that a command automation started through the Control layer don't hold a move back once the command has ended.
- An Environment reached only over SSH isn't in the Fleet, so the selection doesn't cover it. Settings says so before anything is turned on there.

## Considered options

- **An item in ADR 0259's exchange.** One mechanism fewer to learn. It would need its own comparison, its own merge and a way past a locked keyring, all to avoid losing the version that lost.
- **A quorum or a lease.** Either would also cover a Fleet that is split after a Machine was given up. A Fleet of two has no majority, and a lease stops all automations whenever the Machine that renews it can't be reached. ADR 0259 rejected both for the same reasons.
- **Refuse to let a busy Machine join.** No overlap at all could then happen on joining. The user would have to wait for an agent to finish before pairing two computers. One overlap of runs that both began before the Machines knew each other costs less.
- **A selection for each repository.** The user asked for one, and it is one question in place of twenty.
- **Move to another Machine when the selected one is off.** Off and unreachable look the same from outside, so this would run twice whenever a network fails.
- **Check only in the app.** Automations run with no app open.

## Consequences

- ADR 0189's line that daemons exchange nothing about each other's work gains an exception: the list says which Machine runs automations and which ones are still stopping.
- A move takes as long as the old Machine's work. A long agent run holds it back until the issue leaves the ready marker or the Session is idle.
- A → B → A waits for B, although B may never have run. If B is off, the user has to say that it won't come back.
- A Fleet with one member needs a selection too.
- The numbers live in a table that is made when the store opens. It is no migration, for the reasons in ADR 0275.
- `PROTOCOL_VERSION` goes from 90 to 91, one raise together with ADR 0275. This ADR adds:
  - `FleetList.automations`, the two numbers for each Machine.
  - `AutomationRequest::Host`, `SelectMachine`, `GiveUpMachine` and `SetLimit`. Each answers `AutomationHost`: the selected Machine, the ones still stopping, why this Environment starts nothing now, its limit, and whether it needs a selection.
  - `AutomationUpdate::Host`, pushed to summaries subscriptions.
  - `AutomationFailure::Held`, `SelectionChanged` and `NotAMember`.
