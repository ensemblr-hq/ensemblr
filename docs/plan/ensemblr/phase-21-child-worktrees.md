# Phase 21: Child worktrees inside a Workspace

- Linear: [TSC-411](https://linear.app/theswisscheese/issue/TSC-411)
- Milestone: M4 Agents and control
- Depends on: [phase 10](phase-10-review-and-prs.md), [phase 11](phase-11-agent-modes.md), [phase 12](phase-12-control-layer.md) and [phase 19](phase-19-environments-and-the-fleet.md)
- ADRs: 0205 and 0206, with 0105, 0111, 0121, 0156, 0160, 0177, 0194
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-control`, `ensemblr-policy`, `ensemblr-daemon`, `ensemblr-app`, `ensemblr-cli`, `ensemblr-bench`

## Goal

An Orchestrator splits its work across sub-agents that each write in a checkout of their own, then brings their work back into its Workspace's branch one child at a time and ships the whole as one pull request. A Workspace becomes a root worktree plus child worktrees cut from it. Each child merges back into the root's branch, never into the Base branch. The Sidebar and the Board keep one entry per Workspace, and the user can see at a glance which agent works in which worktree.

## Decisions

The user's, on 2026-11-23:

1. Merging back makes a merge commit, so the child's own commits stay in the root's history.
2. After it merges, a child is removed: its folder and branch go, and its Sessions close but stay readable in the Agents panel.
3. Only root Sessions (depth 0) and the user cut and merge children. They nest one level.
4. The Agents panel groups Sessions by worktree, and small marks elsewhere point to it.

The rest are in ADR 0205 and 0206, and logged in `ASSUMPTIONS.md`.

The user's, on 2026-12-20, after using it:

5. All files and Changes share one worktree picker. It shows on both tabs while the Workspace has a live child and is labelled Root or the child's name. All files lists and opens the picked worktree's files, read-only for a child (ADR 0248).
6. A child's `.context` is a link to the root's `.context/`, made at the cut. Every agent of the Workspace writes one folder, and nothing moves when the child ends (ADR 0249, which amends 0207).

## Work

The parts run in this order. Each ends with `just check` green for both apps.

- **0. Contracts** (one commit, before the parts below).
  - `ensemblr-core`: a new `worktree.rs` with `WorktreeId`, `ChildWorktree`, `WorktreeEvent` and its fold, the pure `merge_plan` with its refusals, and the branch and folder names. `Workspace.children`, `SessionRecord.worktree`, `SessionOpened`'s `worktree`, `WorkspaceEvent::Worktree`, and `Places::worktrees()`.
  - `ensemblr-protocol`: the `CutWorktree`, `MergeWorktree` and `DiscardWorktree` requests, `WorktreeSummary`, `WorkspaceSummary.children`, `SessionSummary.worktree`, and an optional worktree on the Changes source. The protocol version and its fingerprint move.
  - `ensemblr-control`: `start_conversation`'s `worktree` and `worktreeName`, the `list_worktrees`, `merge_worktree` and `discard_worktree` rows, and `get_workspace_diff`'s `worktreeId`.
  - The daemon answers the new requests and ops with a `not-built` failure until part A or B replaces it.
- **A. The daemon's worktrees** (`ensemblr-daemon`'s `workspaces/children/`).
  - Cut: `git worktree add -b`, the copied files and the Setup script, then `WorktreeCut`.
  - Merge back: the five steps of ADR 0205, its refusals, and the recovery at start.
  - Discard with its snapshot ref; archive discards children first; a Move is refused while children live; the merge preview warns; the git Setup check warns below 2.38; the Root folder check counts the root's `worktrees/` as one of Ensemblr's folders (`ManagedDir::Worktrees`) and judges the root in use, the one the user chose if they did, again each time it changes.
  - Watching each child: ahead and behind the root, and its uncommitted files.
- **B. Sessions, control and the gate.**
  - A Session's Harness, its gate `Moment`, its terminals and its compute-queue jobs run in its worktree. In a child, `terminals/env.rs` sets the path variables to the child and adds `ENSEMBLR_ROOT_WORKTREE`.
  - `control/ops/`: `start_conversation` with `worktree`, the three new tools, `get_workspace_diff` with `worktreeId`, and the scope rules of ADR 0206.
  - `ensemblr-policy`: the worktree block in the brief, the root's line and its merge note, and the `EnterWorktree` refusal's new text.
  - Playbooks: `orchestrator.md` on when to cut a child, `manager.md`, `leaf.md` and `sub_agent.md` on working in one, and `tools.md`.
- **C. The app.**
  - The Agents panel grouped by worktree, each child's header with its marks and its Merge, Discard, Open terminal and Reveal actions.
  - The worktree glyph on chat tabs, the sub-agent header line, the title band's branch chip, the Sidebar row's and Board card's count, the timeline cards, the Changes worktree picker and the Dock terminal labels.
  - New Chat in Child Worktree…, Merge Worktree… and Discard Worktree… in a new command table.
  - The `design-taste-frontend` pass, and `just ui-snapshots` scenes `agents-worktrees`, `title-band-child`, `sidebar-worktrees`, `timeline-worktree-cards` and `changes-worktree-picker`.
- **D. Measure.** The bench's fake scenario gains two children in each Workspace with agents in them. `just bench` stays within every budget, written up in [`bench/phase-21.md`](bench/).

## Tests

- Core: the fold, every `merge_plan` refusal, the names, and old logs without the new fields.
- Daemon:
  - Cut, commit in the child, merge back: the root has the merge commit and the files, and the child and its branch are gone.
  - A conflict changes neither side.
  - The root-dirty, busy and child-dirty refusals.
  - Discard keeps its ref; archive with children; a Move refused; a restart between the fast-forward and the record.
- Control: the schemas; a sub-agent can't cut, merge or discard; AFK may; Plan Mode refuses; `start_conversation` with `worktree: "new"`.
- Gate: a Session in a child writing into the root counts as writing outside.
- App: view-model tests for the grouping and the counts, and the snapshot scenes.

## Out of scope

Squash merges, keeping a child after it merges, grandchildren, review comments and Viewed marks on a child's diff, a Run slot and a port range for each child, children on another Environment, and an "Update from root" button. A child's agent merges the root's branch into its own when its Orchestrator asks.

## Done when

- An Orchestrator can cut two children with `start_conversation`, wait for both, merge both back and open one pull request, with the user watching each agent's worktree in the Agents panel.
- `just check` passes for both apps, on Linux and macOS (`just signoff`, `just mac-signoff`), and `just bench` passes.
- For decisions 5 and 6: the `files-worktree-picker` scene renders, and a file a child's agent writes in `.context/` shows in the root's `.context/` while the child works.
- The sub-issue is In Review with what was done, the bench numbers, the snapshot paths and the assumptions made.
