# A hand-over starts the next pickup at once, and a finished pickup's Workspace is archived

Applies to Ensemblr. Amends [ADR 0275](0275-an-automation-can-pick-up-ready-issues-and-start-a-session-for-each.md) and [ADR 0281](0281-a-pickup-can-hand-all-its-ready-issues-to-one-session.md).

Amended by [ADR 0331](0331-a-steer-lets-a-finished-pickups-workspace-go-and-the-log-names-what-keeps-one.md): a Steer that was answered doesn't keep the Workspace, and the daemon log names the guard that does.

A pickup that triages or explores an issue writes no code. Its Workspace stayed on the Board until the user archived it, and the block that takes the issue next waited out its interval. An automation should leave as few Workspaces behind as it can.

## Decision

**When a pickup's Session stops working, the Project's other pickups run at the engine's next tick.** "Other" means a block with another ready marker, as in [ADR 0280](0280-a-pickups-repository-is-approved-and-a-missing-name-is-said.md). The early run passes the same checks as an interval run, and the block's next regular run is a full `every` later. The block that started the Session keeps its own interval. A Session that failed brings nothing forward, or two failing blocks would use up each other's lists at the engine's pace; the interval still hands its issue on. A block whose interval is due goes first. The Project's tick waits while an early run goes, so no block that falls due meanwhile is skipped. Only the running daemon knows when a turn ended, so after a restart the interval decides.

**A pickup's Workspace, for one issue or a batch, is archived once none of its issues carries the block's ready marker, and the block's own run says so.** Every run already asks the trackers for all marked issues and reports each one a Workspace holds as taken by it. So no tracker is asked again, nothing polls and nothing new is stored. An issue that was handed on, parked or closed no longer keeps the Workspace: what the Session said about it is on the issue and in History. A batch with one issue still marked stays whole.

The block's newest run says so only if all of this is true:

- It succeeded, and it began after every Session in the Workspace had last stopped working. After a restart the daemon takes its own start as that moment, since a Session at rest hasn't worked since.
- It looked for the marker the Workspace was picked by or the one the block has now.
- It left nothing out without naming it.
- It met no notice about a tracker it was meant to read: one unread, cut short, not connected, ambiguous, unreadable by its links, or without any status or label of the marker. A renamed status still holds its issues. A missing scope counts only for a tracker one of the Workspace's issues is on, since a repository that doesn't use a tracker can be told so at every run.
- It names no Workspace that holds one of these issues, whether that one has been archived since or not. A named Workspace that has been deleted since can't be asked, so it counts as holding one.

What can't be told keeps the Workspace. So it goes at the block's next run, which is at most one `every` after it ended.

**A Workspace stays when another pickup block made an earlier one for any of its issues.** A build block's Workspace that took over from triage is therefore never archived this way, and two blocks that send an issue back and forth end with one live Workspace each, which block both. An issue the user puts back to the marker, with no other block in between, is triaged again, and that Workspace goes too.

All of this must also hold at the moment of the archive:

- The pickup's own Session got as far as an answer: the last thing in its own thread, notices aside, is text. One whose turn failed, was stopped or was cut off in a tool call keeps the Workspace, since its issue may be left half done.
- Nothing in it works or waits: no turn, sub-agent, job, script, terminal program or line just typed, queued message, open plan, armed continuation, background work or unfinished goal.
- The user hasn't taken it over. It isn't pinned or open in an app, was never archived before and holds no chat outside the pickup's own.
- No Session in it, sub-agents included, was sent a second message. A record doesn't say who sent one, so a follow-up from an agent keeps the Workspace too.
- Nothing would be lost. It is on its own branch, `git status` is clean with untracked files counted, the branch has no commit the Base branch lacks, no pull or merge request was ever recorded, and it has no live Child worktree.
- This Machine may run automations, and the block that made it is on and approved.

The daemon holds the Workspace as a Move does while it checks and archives it. It takes a last look under the Workspace's lock, just before marking it Archiving, so a pin, an opened window or a new chat that arrives during the slower checks keeps it. A daemon that has just started waits one tick before it archives any of them, since no app has connected yet to say which Workspace is open.

## Considered options

- Archive once another block has started its own Workspace for the issue: a parked or closed issue kept its Workspace for good, and a batch would need all its issues taken over.
- Ask the tracker about each finished Workspace: more requests for what the next run reads anyway.
- Add a setting for the archive: what holds work or what the user touched keeps its Workspace anyway.
- Archive as soon as the Session ends: a question the Session asked would leave the Board while the issue still waits for it.

## Limits

- While the archive runs, a message to that Workspace is refused as one is during a Move, and with the Move's wording.
- A run that fails for any reason archives nothing, even when what failed was another issue's start. A notice that stays, such as a missing `gh` sign-in, keeps every Workspace of that block.
- An issue the block no longer reads isn't marked for it. Once the Issue links or the repository changed and the pickup was turned on again, a Workspace whose issue is outside them goes, unless a notice says its tracker wasn't read.
- The earlier Workspace of a renamed block counts as another block's, so it keeps the later ones.
- An archive that fails once it has begun isn't tried again until the daemon restarts, so the archive script doesn't run at every tick. The user can still archive by hand.
- Files that git ignores go with the Workspace, as in a manual archive; only `.context/` and the files to copy are kept.
- Nothing records that a turn ended well. One that a restart, or closing its chat, cut off right after a text counts as finished, and one that ends without a last text keeps the Workspace.
- A window that opens in the instant between the last look and the mark isn't seen.
- A goal or background work the daemon heard of before it restarted is no longer known afterwards.
- A deleted Workspace no longer counts as earlier, and a Workspace that moved to another Machine and back isn't known to have been archived.
