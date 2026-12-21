# Phase 10: Review, diff and pull requests

- Linear: [TSC-322](https://linear.app/theswisscheese/issue/TSC-322)
- Milestone: M3 App
- Depends on: [phase 4](phase-04-daemon-workspaces.md), [phase 6](phase-06-agent-sessions.md), [phase 7](phase-07-app-shell-and-board.md), [phase 8](phase-08-timeline-and-composer.md) (agent actions need Sessions; Add to chat needs the composer's Attachments)
- ADRs: 0103, 0105, 0107, 0108, 0115, 0116
- Ensemblr 0.2 ADRs, read for behaviour only: 0013, 0023, 0027, 0035, 0043, 0082 (merge close-out), 0086
- Crates: `ensemblr-core`, `ensemblr-daemon`, `ensemblr-protocol`, `ensemblr-client`, `ensemblr-app`, `ensemblr-ui`

Behaviour comes from `apps/desktop/docs/guide/08-reviewing-changes.md` in `~/Ensemblr/repos/ensemblr`, read as a description of what users need. Don't open that repo's `src/` (ADR 0103).

## Goal

From inside the app, the user sees what a workspace changed, leaves comments, and takes the work to a merged pull request. The diff stays fast on a 10,000-line change while 50 agents stream elsewhere.

## Work

- **File index and watcher (daemon).** Watch directories only. Never descend into `.git`, `node_modules` or gitignored directories, and coalesce bursts of events. All files lists the workspace's files, ignored ones dimmed, served in pages, with **Attach to chat** on any file. ⌘P fuzzy-searches them through the file index phase 8 builds for the composer's `@`.
- **Changes.**
  - Compute status with `gix`, covering the six statuses guide 08 lists.
  - The source menu picks **All changes** (against the merge base with the base branch, or where the branch forked once its base has merged it), **Uncommitted changes**, or a single commit.
  - **Viewed** marks are keyed by path and content hash, so a file that changes again loses its mark. They're stored as events (ADR 0113's rule: another Machine needs them to continue the review).
  - **Discard changes** and **Discard all uncommitted changes** confirm with counts.
- **Diffs (daemon).** The daemon computes diffs with `imara-diff` (histogram), caches them by blob pair, and sends hunks in pages. Word-level highlights are computed only for hunks on screen.
- **One code surface (app).** A single component shows a file or a diff: split or unified, wrap, hidden characters, and **File** mode.
  - It's read-only. Its rows are GPUI list rows highlighted by `gpui-component`'s tree-sitter highlighter, not `gpui-component`'s editor: the editor holds one buffer with one gutter, so it can't show old and new line numbers, a separate parse per side, aligned split columns or threads between lines.
  - Rows are virtualized, and highlighting runs off the UI thread with its results cached by content hash.
  - A file over the size limit opens truncated, with a notice. Record the limit you choose in ASSUMPTIONS.md.
- **Markdown preview.** It shows a frontmatter band, resolves relative links, and badges any file outside the workspace as **Outside workspace**.
- **Review comments.**
  - Comments are anchored to file, line and content hash, and labelled by origin (you, an agent, GitHub).
  - GitHub threads are pulled in with `gh api`.
  - **Add comment to chat** sends one; **Add all to chat** sends at most 10, unresolved only.
  - Comments are events.
- **Look of the Changes and Checks tabs.** Both follow Ensemblr 0.2's layout, at the owner's request (ADR 0150, amending ADR 0103 for these two tabs): the Changes tab's controls on the tab strip, mono paths and square status marks; the Checks tab's status band, then the pull request, Git status, Conflicts, Checks, Comments and Your todos.
- **Checks tab.**
  - Contents: checks, comments, **Your todos**, git status (ahead and behind), conflicts, and a deployment preview link when one exists. All of it comes from `gh pr view --json` and `gh pr checks`.
  - A branch nothing protects has no required checks: `gh pr checks --required` exits 1 saying "no required checks reported", which reads as an empty list, never as a failure that blocks the merge.
  - Refresh fast while checks are pending and slowly otherwise.
  - The PR state refreshes every 120 seconds, and at once when the daemon sees `gh pr create` in an agent's tool call or a terminal command line (Ensemblr 0.2 ADR 0035).
- **PR actions through `gh`, with no GitHub token stored** (Ensemblr 0.2 ADR 0013).
  - The Workspace's configured remote selects the repository for pull request lookup and prompts. If the remote has no github.com URL, use the GitHub CLI's checkout default.
  - The title and description editor is pre-filled from `[prompts]` when the repo sets them.
  - Actions: **Push branch**, **Commit and push**, **Create PR**, **Create draft PR**, **Create PR manually** (opens the browser) and **Update PR**.
  - An agent action goes to the chat tab in front, else to the Workspace's last visited chat while it is open. With neither, a new Session opens in the draft tab in front, and that tab becomes the Session's, as a first message would make it.
  - Honour the "credit Ensemblr as a commit co-author" setting.
- **Merge** (Ensemblr 0.2 ADR 0023).
  - It takes two steps: **Ready**, then a summary of checks and conflicts, then `gh pr merge`.
  - Failing required checks block the merge unless the user takes the warned override.
- **After a merge.**
  - Move the local base forward only by fast-forward (Ensemblr 0.2 ADR 0086).
  - **Archive on merge** follows its setting. Delete the branch on archive only if the workspace cut it (Ensemblr 0.2 ADR 0043).
  - **Close-out** (Ensemblr 0.2 ADR 0082, merge close-out): the board card moves to Done, the GitHub issue is closed, and the linked Linear issue moves to its completed state. The app does this, never an agent.
  - Linear arrives in phase 14, so put that step behind a port with a test double for now.
- **Resolve conflicts.** List the conflicted files, open each in the code surface with ours and theirs, and offer **Ask the agent to resolve**, which sends a prompt to the workspace's chat.
- **Commands.** Every new action goes into the command table from phase 7, so the macOS menu bar, the command palette and the shortcuts stay complete. That covers ⌘P, ⌥⌘U, discard, every push and PR action, merge, and toggling split, wrap and hidden characters. Give each one a menu item that's wired up and a shortcut where guide 13 has one.
- **Benchmark.** Add a scenario to `just bench`: a 10,000-line diff open and scrolling while 50 fake agents stream. Budgets: opening the diff takes under 150 ms at p99, and scrolling stays within ADR 0108's frame budget.

## Done when

- A workspace with commits, uncommitted edits and a conflict shows all three correctly in Changes. It pushes, opens a PR, shows its checks, and merges in two steps, through a fake `gh` on `PATH` in tests and the real `gh` in a live test against a scratch repo.
- After a merge, the base fast-forwards, the card is Done, the close-out port is called once, and a branch the workspace didn't cut survives archive.
- Comments and Viewed marks survive a daemon restart.
- `nix develop -c just check` is green for both apps, and `just mac-check` passes on the Mac.
- Every new action is in the command table and reachable from the menu bar and the palette.
- `just bench` is within every ADR 0108 budget, with the summary in `docs/plan/ensemblr/bench/phase-10.md`.
- Every new view went through the `design-taste-frontend` skill (app screens), and its findings are fixed. The views are: the right panel's three tabs, diff split and unified, File mode, markdown preview, the merge dialog, the conflict view and the empty states.
- `just ui-snapshots` covers each of those views at the minimum size, 1280x800, 1440x900, 1920x1080 and 2560x1440, in light and dark, with both Linux and macOS window chrome.
- Tests run in temp dirs. Nothing touches `~/Ensemblr`, `~/.config/ensemblr` or Concierge's state.
- TSC-322 is In Review, never Done, with a comment listing what's done, the bench numbers, the snapshot paths and the assumptions made.
