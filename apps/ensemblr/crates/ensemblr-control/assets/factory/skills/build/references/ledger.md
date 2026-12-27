# The ledger

`$RUN` is `.context/factory/run/`, never committed.

| Path | Holds | Writer |
| --- | --- | --- |
| `plan.md` | the plan and every current state | the planner, then only the orchestrator |
| `progress.md` | one line per event, append only | orchestrator |
| `groups/<group>/` | notes | that item group's agents |
| `evidence/<itemId or app, e2e, audit>/r<n>/` | screenshots, verdicts | verifiers, auditors |

## `plan.md`

One record per line, so one edit changes one thing:

```markdown
# Plan: Counter
## Run
- source: spec | ref: docs/counter.md | url: - | repo: -
- pack: next-app
- base: main
- scenario: fast
- app: counter | name: Counter | description: A page that counts clicks.
- ports: 10
- merge grant: no
## Models
- planner: <model id> medium
- builder: <model id> medium
## Groups
- count | Count logic | worktree: - | port: -
- page | Home page | worktree: <worktreeId> live | port: +1
## Items
- count.add | status: passed | kind: lib | ui: no | blockedBy: - | round: 1 | commit: 1a2b3c4 | blocker: -
- page.home | status: todo | kind: route | ui: yes | blockedBy: count.add | round: 0 | commit: - | blocker: -
## Item page.home
- title: Home page with the counter
- verify: browser | states: default, hover, focus
- e2e: Press "Add one" twice; the count reads 2.
- source: nodes: Counter | urls: - | notes: -
- notes: -
- acceptance:
  - `/` shows the count, 0 on first load.
  - A button labelled "Add one" adds one to it.
## Questions
- blocking: no | item: page.home | Which button label? | recommended: "Add one"
## Assumptions
- Mid widths are 768 and 1024.
## Sessions
- <agentSessionId> | tab <chatTabId> | foundation | run | open
```

- The planner writes every section but `## Models` and `## Sessions`, and leaves `ports` and `merge grant` to you. Every `## Items` line has an `## Item <id>` section.
- `worktree` is `-`, or the id with `live`, `merged` or `discarded`. `port` is `-` or `+1` to `+9`. `## Models` has one line per job of [models](../../../references/models.md).
- A `## Sessions` line: ids, job, then item, item group or `run`, then `open` or `closed`.

Read it in parts. All status lines: `grep -E '^- [a-z0-9-]+\.[a-z0-9-]+ \|' "$RUN/plan.md"`. One item: `sed -n '/^## Item page\.home$/,/^## /p' "$RUN/plan.md"`. Change a state by editing the start of its line (`- page.home | status: todo`), never by rewriting the file.

## Statuses

`todo` → `building` (its item group started) → `verifying` (a verifier is on it; a manager tracks this itself) → `verified` (its item group reported it done or leftover) → `passed` (child worktree merged, root gates green).

Or `leftover` (merged with its rounds spent; a `leftover` line in `progress.md` holds the finding verbatim) or `blocked` (terminal; `blocker` holds the cause).

## Frontier

- An item is on the **frontier** when it is `todo` and every item in its `blockedBy` is `passed` or `leftover`.
- An item group is **ready** when it has a `todo` item, no `live` worktree, and every `blockedBy` item outside the item group is `passed` or `leftover`. Inside an item group its manager orders the items.
- Setting an item `blocked` also blocks every `todo` item whose `blockedBy` names it (`blocker: blocked-by:<id>`), repeated until nothing changes.

## Plan checks

The planner meets all of these and the plan review confirms them:

1. Each id is `<group>.<item>` in lowercase letters, digits and hyphens, used once, with one `## Items` line and one `## Item` section.
2. Item group ids are unique, every id's item group has a `## Groups` line, and every item group has an item.
3. Every `blockedBy` id names an item.
4. No loop among items, and none among item groups (A depends on B when an item of A names an item of B): striking out whatever depends on nothing still listed, again and again, empties the list.
5. `kind` is one of the pack's `item_kinds`, or `contract`, the one kind that may change `AGENTS.md` or `CLAUDE.md`. `ui` is `yes` exactly when `kind` is in the pack's `ui_kinds`.
6. Every item has a title of at most 120 characters, at least one acceptance line, and `verify` of `browser`, `desktop-app` or `tests`.
7. `source` is `spec`, `issue`, `figma`, `site` or `app`; the app slug is lowercase letters, digits and hyphens; `pack` is the run's pack.

## `progress.md`

`- <ISO time> <kind> <itemId|run>: <text>`, the kind one of `decision`, `assumption`, `leftover`, `blocker`, `milestone`, `resumed`, `degraded`, `handoff`.

## Resume

1. Read the last 30 lines of `progress.md`, then `## Run`, `## Groups`, `## Items` and `## Sessions`. No `plan.md`: start at step 2.
2. Wait until `ensemblr_list_tabs` shows no earlier sub-agent running; another orchestrator's cannot be steered.
3. Items in `building` or `verifying` go back to `todo`. `verified` items in a live child worktree stay.
4. For each live child worktree (`ensemblr_list_worktrees`), seat its item group again with `worktree: <worktreeId>`.
5. Log `resumed run: from step <n>`, the step after the last `milestone` line.

## Handoff

At 70% of your context: start nothing new, record the reports still due, log `handoff run: step <n>, <what is left>`, and ask for a new chat of this Workspace running `/factory:build` on the same source: the user in a live run, `ensemblr_message_concierge` under AFK.
