# Master issues

A **master issue** holds the `ready` issues of a batch, its **sub-issues**, so that one `implement` run builds them in one pull request. Its **index** says what gets built; the parent link is for people. The calls are in [trackers](trackers.md#masters-and-parents), and so is **park**, a [move](trackers.md#moves).

## Which issues go under one

Two or more `ready` issues of one place share a master. A place is one organization on Linear and Kaneo, one repository on GitHub and GitLab. One `ready` issue alone takes the `implement` marker itself, unless a master not yet ready lists it.

An issue whose author can't write to the repository goes under no master: you write the master, so its marker would approve an outsider's request. It keeps the path of [who decides](trackers.md#who-decides).

## What it looks like

- **Title**: `Triage batch: ` and what the batch is, in your words. Kaneo's search reads titles alone, so the prefix is how a later run finds it.
- **Place**: the repository, or the team, priority and, on Linear, project of its highest-priority sub-issue, so that pickup's scope covers it. Its sub-issues may be in several projects.
- **State**: parked, without a marker.
- **Body**, under 8,000 characters, where `get_issue` cuts:

  ```markdown
  ## Triage batch

  Only the issues listed here are built. To take one out, close it, or delete its line and detach it.

  - <sub-issue's URL>: <what changes>. Needs <the other sub-issue's URL>.
  ```

  One line per sub-issue, in build order; "Needs" only where it does. Criteria and assumptions stay in the sub-issue's triage comment.

**It is a master** when it is open and has both the title prefix and the body heading, and on GitHub and GitLab your own account wrote it. Linear's and Kaneo's tools name no author, so there an issue with [outside intake](trackers.md#who-decides) is no master.

**It is marked ready** once, on Linear and Kaneo, its state is neither parked nor the triage marker, or, on GitHub and GitLab, its label events show that the `implement` label was set.

**Parents.** Attach a sub-issue only when it has no parent. One with a parent of its own keeps it and is only listed. On GitLab an issue can't hold issues: list each sub-issue and link it with `relates_to`. **Detach** removes this master's own parent relation or link, never another.

**Dependents.** A sub-issue struck or left out, for any reason, takes along every sub-issue that needs it, unless its own change is in the base already.

## `explore`: masters first

Before you judge, find the masters of each place in the batch and read their indexes.

- **A master marked ready** is never extended, rewritten or marked again. The batch's issues it lists are not judged and get no comment: park those that still carry the triage marker.
- **A master not yet ready** that lists an issue of the batch is this run's to finish: judge those of its issues that are in the batch. Its index becomes this run's `ready` issues of that place, even when that is one; the others are detached, and the report lists those without a marker. Two of them in one place: finish the newer and empty the other.
- **A master that is itself in the batch** is no issue to judge: park it. Unless this run finishes it, the report says to set the `implement` marker on it if it should be built.

## `explore`: the writes

In this order, each skipped when it is already done. `explore` step 6 guards the batch's issues. A master has its own check before each write to it: open, and not marked ready. When that fails, leave it and its sub-issues as they are and report it.

1. Comment on and move every issue that goes under no master.
2. Rewrite the not-yet-ready master's index and detach what it no longer lists, or else create the master.
3. Attach the sub-issues.
4. Post each sub-issue's `## Triage: ready` comment, naming the master's URL.
5. Read the master and its sub-issues once more. Strike from the index and detach a sub-issue that is closed, has lost the triage marker it had, or carries the `implement` marker. Judge again, once, a sub-issue whose text someone who decides has changed: still `ready`, it gets a new `## Triage: ready` comment and index line; otherwise strike and detach it, then give it its new verdict's comment and move. A dependent struck with another gets the `needs a person` verdict, naming what it waits for, and is parked: a kept marker would hold this Workspace for good.
6. **Mark ready**: give the master the `implement` marker. An index that ended up empty stays unmarked: the report says to close that master.
7. Read each listed sub-issue again, past the cache, right before its park, and park only one that still carries the triage marker: an `implement` run may have started on the master already.

A run that dies before step 7 leaves the marker on the sub-issues. Archiving its Workspace brings them back, and the next run finishes from the masters it finds.

## `implement`: build a master

- **Take.** Read every sub-issue in the index first. Leave out, below, a closed one and one that another open pull request links, before anything moves; when that leaves none, take the master first, so that its marker is gone. Then move every other listed one with the master, whatever marker it has; they follow it to In Review at delivery.
- **Checklist.** Group it by sub-issue, each one's lines from its latest `## Triage: ready` comment.
- **Build** in the index's order, in this one Workspace. Note each sub-issue's commits in `$RUN/log.md`.
- **Before delivery** read every listed sub-issue again, past the cache. A closed one is left out and the rest goes on. A changed one counts as a change of the request.
- **A person closed the master**, seen at delivery or on the blocked path: the run stops as for any closed issue. Park its open sub-issues that are still where your take left them, and name them in the report.
- **Closing lines**: one for the master and one for each sub-issue that is listed and built, each on a line of its own. A merge closes at most 25 issues besides the Workspace's own.
- **The delivery comment** goes on the master alone.

### Leaving a sub-issue out

The rest goes on. A checklist line that fails without being blocked leaves the pull request a draft instead.

Steps 1 to 3 are for the sub-issue and its dependents together, 4 to 6 for one at a time, dependents first:

1. Write `leaving out <key>: <reason>` to `$RUN/log.md` for each. A later message in this Workspace finishes those still in the index before it takes or builds anything.
2. The delivered diff holds none of their changes. Use `git revert`: pushed commits are never rewritten.
3. Gates, verify and review hold for the head that is left: run again what the revert touched.
4. Unless it is closed, post its own `## Blocked` comment, then park it.
5. Detach it.
6. Strike it from the index.

No sub-issue left: take the [blocked](../SKILL.md#blocked) path without giving the master its marker back. The comment, the report and the notification say to close it, the notification in place of its retry line.
