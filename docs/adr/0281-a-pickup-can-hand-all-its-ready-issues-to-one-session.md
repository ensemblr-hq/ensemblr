# A pickup can hand all its ready issues to one Session

Amends [ADR 0275](0275-an-automation-can-pick-up-ready-issues-and-start-a-session-for-each.md). Amended by [ADR 0290](0290-a-pickups-workspace-gets-a-name-of-its-own.md): a batch's Workspace adds its folder's name. Amended by [ADR 0300](0300-a-merge-closes-the-issues-its-closing-lines-name.md): a merge completes the issues the request's closing lines name, so the close-out completing none of a batch's issues, below, holds only without such lines.

A pickup opens a Workspace and a Session for each ready issue. That suits building, where every issue ends in a change of its own. Triage changes no code, and it reads the issues against each other: which ones repeat, which belong together. Ten issues in triage opened ten Workspaces, and none of their Sessions saw the other nine.

## Decision

**A pickup block can say `batch = true`.** One run then opens one Workspace and one Session for the free ready issues, in the order they would have started in, at most 20 of them. Without the key, or with `false`, a pickup works as before.

```toml
[automations.explore]
every = "15m"
issues = "Triage"
prompt = "/ensemblr-factory:maintain explore"
batch = true
```

- A value that is no boolean drops the block with a diagnostic, as a `max_active` out of range does. In a command block the key makes a mixed block.
- The first message is the prompt and each issue's link, separated by single spaces, with every issue attached.
- A batch takes one place of the Project's limit.
- The issues past the twentieth are left out as over the limit, and a later run takes them.

**A batch block starts nothing while a Session it started is at work.** Its own Sessions are told by the ready marker as well as the name, as ADR 0280 has it, so renaming the block opens no second batch. Issues that become ready meanwhile are left out as over the limit and are taken together once that Session is idle. Otherwise every interval would open a batch of one. This is checked under the Project's gate before the creation and again right before the Workspace is recorded.

**The Workspace is made from the default branch and lists its issues.** Its source is `DefaultBranch`, since no single issue is what it came from. It is first named after the automation. The issues, each its link and its tracker's identity, are in a new field, `issues`, of the `Created` event and of the Workspace.

- Only pickup reads the list. The Workspace holds each of its issues for its own block until it is archived, and hands them on to a block with another ready marker once its Session is idle, as ADR 0275 and [ADR 0280](0280-a-pickups-repository-is-approved-and-a-missing-name-is-said.md) have it for one issue. A move of the automations Machine waits until all of them have left their marker ([ADR 0276](0276-a-fleet-runs-its-automations-on-the-one-machine-the-user-selects.md)).
- The Backlog goes on showing the issues. A triage Workspace stays while one of them is marked ([ADR 0283](0283-a-hand-over-starts-the-next-pickup-at-once-and-a-finished-pickups-workspace-is-archived.md) archives it after that), and up to 20 issues would be missing from the list until then.
- The close-out completes none of them, no Session is told about them on every turn, and `getLinkedIssue` answers that the Workspace has no issue.

**A member that another Workspace takes stops the whole creation.** Whether the issues are free is asked for all of them where the Workspace is recorded. If one is held by then, nothing is made. That one is reported as taken and the others as over the limit, and the next run starts them. The Session's message is fixed before git runs, so a start without the lost issue would be a new one.

**Every issue of a batch has its own entry in the report**, and the entries share their Workspace and Session. Each step that records, takes back or settles a start does it for all of them, also after a stop in the middle.

**The approval doesn't cover `batch`.** It changes neither the marker, the prompt nor the scope, and it lowers the number of Sessions, so it is like `every` and `max_active`: the merge reviewed it. Every approval given before stays valid. The user still sees it where they approve.

`PROTOCOL_VERSION` goes to 94. `EVENT_FORMAT` and `user_version` stay: the list is left out of an event when it is empty, so every other `Created` event keeps its bytes, and the previous release ignores the field.

## Limits

- After a rollback the previous release ignores `batch` and the list. It starts a Session for each issue that is still marked ready, also for those a batch's Workspace holds.
- Over the limit now has two meanings in a report: no place was free, or a batch block lets the issue wait. A reason of its own would have cost the previous release the whole report, since it can't read a list with an unknown word.
- When a merge ends the work of a batch, only an issue the Workspace itself was made from is completed, and a batch has none. The Session moves the issues with its own tools.
- A batch's Session that fails holds up to 20 issues until its Workspace is archived.

## Considered options

- **One Workspace with a Session for each issue.** Rejected: the Sessions would share a worktree and still not see each other's issues.
- **A new source for a batch.** Rejected: the previous release can't read an event with an unknown source, which would cost the rollback.
- **Leave the taken issue out and start the rest in the same run.** Rejected: it needs a second creation inside the run for a case the next run covers.
- **Hide a batch's issues from the Backlog.** Rejected for the reason above.
- **A number instead of a switch.** Rejected: whoever batches wants all the issues at once, and 20 is only a bound on the message.
- **Put `batch` in the approval.** Rejected: it would turn off every pickup that adds the key, to approve fewer Sessions.
