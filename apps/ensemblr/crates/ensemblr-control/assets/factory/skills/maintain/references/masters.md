# Master issues

A **master issue** holds the `ready` issues of a batch, its **children**, so that one `implement` run builds them in one change request. Its **index** says what gets built; the parent link is for people. The calls are in [trackers](trackers.md#masters-and-parents), and so is **park**, a [move](trackers.md#moves).

## Which issues go under one

Two or more `ready` issues of one place share a master. A place is one organization on Linear and Kaneo, one repository on GitHub and GitLab. One `ready` issue alone takes the `implement` marker itself, unless an unreleased master lists it.

An issue whose author can't write to the repository goes under no master: you write the master, so its marker would approve an outsider's request. It keeps the path of [who decides](trackers.md#who-decides).

## What it looks like

- **Title**: `Triage batch: ` and what the batch is, in your words. Kaneo's search reads titles alone, so the prefix is how a later run finds it.
- **Place**: the repository, or the team, priority and, on Linear, project of its highest-priority child, so that pickup's scope covers it. Its children may be in several projects.
- **State**: parked, without a marker.
- **Body**, under 8,000 characters, where `get_issue` cuts:

  ```markdown
  ## Triage batch

  Only the issues listed here are built. To take one out, close it, or delete its line and detach it.

  - <child's URL>: <what changes>. Needs <the other child's URL>.
  ```

  One line per child, in build order; "Needs" only where it does. Criteria and assumptions stay in the child's triage comment.

**It is a master** when it is open and has both the title prefix and the body heading, and on GitHub and GitLab your own account wrote it. Linear's and Kaneo's tools name no author; every member decides there.

**It is released** once, on Linear and Kaneo, its state is neither parked nor the triage marker, or, on GitHub and GitLab, its label events show that the `implement` label was set.

**Parents.** Attach a child only when it has no parent. One with a parent of its own keeps it and is only listed. On GitLab an issue can't hold issues: list each child and link it with `relates_to`. **Detach** removes this master's own parent relation or link, never another.

**Dependents.** A child struck or left out, for any reason, takes along every child that needs it, unless its own change is in the base already.

## `explore`: masters first

Before you judge, find the masters of each place in the batch and read their indexes.

- **A released master** is never extended, rewritten or marked again. The batch's issues it lists are not judged and get no comment: park those that still carry the triage marker.
- **An unreleased master** that lists an issue of the batch is this run's to finish: judge those of its issues that are in the batch. Its index becomes this run's `ready` issues of that place, even when that is one; the others are detached, and the report lists those without a marker. Two of them in one place: finish the newer and empty the other.
- **A master that is itself in the batch** is no issue to judge: park it. Unless this run finishes it, the report says to set the `implement` marker on it if it should be built.

## `explore`: the writes

In this order, each skipped when it is already done. `explore` step 6 guards the batch's issues. A master has its own check before each write to it: open, and not released. When that fails, leave it and its children as they are and report it.

1. Comment on and move every issue that goes under no master.
2. Rewrite the unreleased master's index and detach what it no longer lists, or else create the master.
3. Attach the children.
4. Post each child's `## Triage: ready` comment, naming the master's URL.
5. Read the master and its children once more. Strike from the index and detach a child that is closed, has lost the triage marker it had, or carries the `implement` marker. Judge again, once, a child whose text someone who decides has changed: still `ready`, it gets a new `## Triage: ready` comment and index line; otherwise strike and detach it, then give it its new verdict's comment and move. A dependent struck with another keeps its triage marker for the next batch, and the report names it.
6. **Release**: give the master the `implement` marker. An index that ended up empty is not released: the report says to close that master.
7. Park each listed child that still carries the triage marker.

A run that dies before step 7 leaves the marker on the children. Archiving its Workspace brings them back, and the next run finishes from the masters it finds.

## `implement`: build a master

- **Take.** Read every child in the index first. Leave out, below, a closed one and one that another open change request links, before anything moves; when that leaves none, take the master first, so that its marker is gone. Then move the rest with the master; they follow it to In Review at delivery.
- **Checklist.** Group it by child, each child's lines from its latest `## Triage: ready` comment.
- **Build** in the index's order, in this one Workspace. Note each child's commits in `$RUN/log.md`.
- **Before delivery** read every listed child again, past the cache. A closed one is left out and the rest goes on. A changed one counts as a change of the request.
- **A person closed the master**, seen at delivery or on the blocked path: the run stops as for any closed issue. Park its open children that are still where your take left them, and name them in the report.
- **Closing lines**: one for the master and one for each child that is listed and built.
- **The delivery comment** goes on the master alone.

### Leaving a child out

The rest goes on. A checklist line that fails without being blocked leaves the change request a draft instead.

Steps 1 to 3 are for the child and its dependents together, 4 to 6 for one at a time, dependents first:

1. Write `leaving out <key>: <reason>` to `$RUN/log.md` for each. A later message in this Workspace finishes those still in the index before it takes or builds anything.
2. The delivered diff holds none of their changes. Use `git revert`: pushed commits are never rewritten.
3. Gates, verify and review hold for the head that is left: run again what the revert touched.
4. Unless it is closed, post its own `## Blocked` comment, then park it.
5. Detach it.
6. Strike it from the index.

No child left: take the [blocked](../SKILL.md#blocked) path without giving the master its marker back. The comment, the report and the notification say to close it, the notification in place of its retry line.
