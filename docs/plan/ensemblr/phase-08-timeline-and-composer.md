# Phase 8: Timeline and composer

- Linear: [TSC-320](https://linear.app/theswisscheese/issue/TSC-320)
- Milestone: M3 App
- Depends on: [phase 6](phase-06-agent-sessions.md), [phase 7](phase-07-app-shell-and-board.md)
- ADRs: 0105, 0108, 0115, 0116; Concierge 0042, 0043; Ensemblr 0.2 ADRs 0036, 0047, 0067, 0079 (behaviour only)
- Crates: `ensemblr-app`, `ensemblr-ui`, `ensemblr-daemon`, `ensemblr-protocol`, `ensemblr-bench`

## Goal

The conversation view. The timeline stays smooth while agents stream, and a 10,000-entry transcript opens and scrolls within ADR 0108's budgets. The composer handles attachments, autocomplete and the follow-up queue. This is where the old app hurt most, so it's built for speed first.

## Work

1. **Design first.** Read `guide/06-agents.md` in `/home/psoldunov/Ensemblr/repos/ensemblr/apps/desktop/docs/` for what the view must offer (ADR 0103). Run the `design-taste-frontend` skill (app-screens) for the timeline, the tab strip and the composer. Commit the direction as `docs/plan/ensemblr/design/timeline.md`, covering:
   - the entry types and how each looks collapsed and expanded;
   - streaming and failure states;
   - an empty session;
   - a 10,000-entry history;
   - the narrowest window.
2. **A virtualized timeline** in `ensemblr-app`:
   - Variable-height rows, measured when they first come into view and cached.
   - Scroll anchoring that stays put while rows above change.
   - Pinned to the bottom while streaming until the user scrolls up, then a "jump to latest" control.
   - Entries: the user prompt (clamped, with Show more), assistant text, thinking, tool calls (collapsed by default, set in `config.json`), sub-agents, task lists, approvals (Allow / Allow for this session / Deny from phase 6) and failure rows (with a reset countdown and Continue for `rate-limit`).
   - Collapse-all as a command.
3. **Incremental rendering:**
   - A text delta re-parses only the open markdown block at the tail.
   - Finished blocks are parsed once, on GPUI's background executor, and cached by content hash. Code is highlighted with `gpui-component`'s tree-sitter highlighter on the background executor, cached the same way.
   - The UI thread only lays out what's visible.
   - Deltas arrive coalesced from the daemon (phase 5). The app doesn't re-coalesce them, and draws at most once per frame.
4. **Paged transcripts.** The app asks the daemon for windows of entries around the viewport and keeps a bounded cache per open tab, evicting the rest. A hidden tab holds no rendered rows. Add the protocol request to `ensemblr-protocol` with a test.
5. **The chat tab strip:**
   - unlimited tabs, an overflow menu, unread and running marks, reorder by drag (ADR 0209);
     a root moves with its group. A Manager or Leaf moves among its displayed siblings with
     its subtree, from either its icon or its expanded tab. Drafts stay after Sessions in
     opening order, and previews move among previews.
   - The pointer picks the nearest gap at a sibling block's outer edge. Past the last visible
     sibling it picks the end, including tabs in "N more". A single 2 px line marks a move on
     the tab edge. Dropping in either gap beside the dragged block leaves it in place.
   - A new Session opens last among its siblings once any open Session in the Workspace has a
     rank. Before the first reorder, new Sessions keep the empty rank.
   - new, close, next, previous and go-to-N as commands;
   - a session's Harness, model and thinking level picked when its tab opens.
6. **The composer:**
   - A multiline editor from `gpui-component`. Send with ↵ or ⌘↵, as `config.json` sets it.
   - **Attachments** in one ordered list: files, folders, images, issues, review threads, terminal selections, and pasted text over 5,000 characters, which is turned into an attachment automatically. Stored text sits in a tray above the draft. The daemon stores each attachment by content hash in the worktree's `.context/attachments/`.
   - **Autocomplete:** `@` for files (from a daemon file index that's bounded and kept up to date by phase 4's watcher), `/` for slash commands (phase 6's discovery), `#` for issues (filled by phase 14).
   - **Follow-up queue:** Steer / Queue / Block, with queue-now and send-now commands.
   - A markdown preview toggle (removed later by ADR 0141).
   - Drafts kept in the app process per tab, as Concierge ADR 0043 does.
7. **Context gauge** from phase 6's summaries; desktop notifications per chat with a setting; unread marks as daemon state, cleared when a tab is seen.
8. **Command table:** add every command this phase creates (send, send now, queue follow-up, new chat tab, close tab, next and previous tab, collapse all, attach file, toggle markdown preview, focus composer) to phase 7's table. The macOS menu stays complete, and the accelerator test still finds no chord with two meanings.
9. **Bench:**
   - The scenario's visible workspace streams in an open tab, and the app records frame times and input latency while typing in the composer.
   - Add the 10,000-entry transcript case: the time to first paint after opening, and frame times while flinging through it.
   - Fix the timeline until every ADR 0108 budget holds.
10. **Snapshots and taste:**
    - `just ui-snapshots` adds the timeline with every entry type, a streaming tail, a failure row, the composer with attachments and its tray, autocomplete open, and the tab strip in overflow;
    - each at the five sizes, light and dark, in both chromes;
    - run the taste skill on them and fix what it flags.
11. **Mac:** run `nix develop -c just mac-check`, and `just mac-ui-capture` for the conversation view where the Mac allows.

## Done when

- `nix develop -c just check` is green for both apps.
- `nix develop -c just bench` is within every ADR 0108 budget, the 10,000-entry transcript and input latency under full load included. The summary is committed as `docs/plan/ensemblr/bench/phase-08.md`, with the comparison against phase 7.
- `just ui-snapshots` covers each state above at every size, light and dark, in both chromes, and the taste skill's findings are fixed.
- A real session on each Harness (phase 6's live recipes) shows correctly in the timeline from start to finish, a resume and an approval included.
- `nix develop -c just mac-check` is green, and the Mac captures are committed or their absence logged.
- Tests used temp dirs only (ADR 0106).
- TSC-320 is In Review, with a comment giving the bench numbers, the snapshot paths and any assumption logged in `docs/plan/ensemblr/ASSUMPTIONS.md`.

## UI QA follow-up (2026-11-12)

The timeline viewport stays above the composer with the shared 4 px gap,
matching Concierge. A resize regression checks the rendered bounds. Heavy
compilation/tests and snapshots are deferred at the user’s request; Linear is
disconnected in this Workspace.

The final message also keeps Concierge’s 12 px trailing padding, replacing
Ensemblr’s former 24 px. Together with the 4 px viewport clearance this matches
the reference both while scrolling and at the end of the conversation.
