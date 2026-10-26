# Assumptions

Decisions the work made without asking the user, recorded here for them to review. Add one entry each time the plan, the ADRs or the docs don't settle something and you choose for yourself. Write the choice down, then keep going instead of waiting.

A choice that is bigger than one phase gets an ADR, numbered from 0117, before any code depends on it. In this file, link that ADR rather than repeating it. That covers anything that changes a contract, a crate boundary, a performance budget or what the user sees across several views.

## How to write an entry

Each entry gets these fields:

- **Date:** the date and time.
- **Phase:** the phase number and its TSC id.
- **Decision:** what was chosen, in one or two sentences.
- **Why:** what was unclear, and why this option won over the others.
- **How to undo:** the files, crates or commits to change, and how much work that is.
- **ADR:** the number, if one was written.

## Entries

Newest first.

### 2026-10-26 06:00 · Phase 9 (TSC-321)
- **Decision:** When the daemon starts, a Session's unread count is 1 if anything after its read marker isn't the user's own prompt, else 0. Entries that arrive after the start add to it as before. Where each timeline ends is read from its last row, one row per Session.
- **Why:** the start counted every unread entry of every Session and grouped the whole `timeline` table. On the soak's 236 MB store that took 65 ms with the store in the page cache and 2 s without, and it grew with the store, against the 200 ms `daemon_ready` budget. The app only shows whether a Session has something unread.
- **How to undo:** `ensemblr-daemon`'s `sessions::unread` back to a `COUNT(*)`, a few lines. An exact count that doesn't grow with the store needs the count kept in the store.
- **ADR:** none.

### 2026-10-25 HH:MM · Phase 8 (TSC-320)
- **Decision:** The landing card is gone. While the app connects, the centre shows the chat tabs' frame (a strip with two flat tab bars, the composer's box with bars) instead of the card's; with Projects but no Workspace selected it still says "Choose a workspace in the sidebar." Phase 7's `landing` scene is dropped (`timeline-kinds` is the same crowded window) and `landing-sidebar-hidden` became `workspace-sidebar-hidden`, showing the Workspace's chat.
- **Why:** a Workspace always has a chat tab, so the card was never on screen; a card-shaped skeleton would have jumped into the chat tabs when the daemon answered.
- **How to undo:** `ui/main_window/centre.rs` (`skeleton`), `ui/snapshots/shell.rs`; the card's code is in git before this commit (`ui/landing.rs`, its strings in `strings/shell.rs`).
- **ADR:** none.

### 2026-10-25 HH:MM · Phase 8 (TSC-320)
- **Decision:** Concierge's Question prompt model and Ensemblr's question card now share one state machine, `ensemblr_ui::question::Form<Q>` (steps, focus, picks, the free text, notes, the review); each app keeps its own Question type, its labels and its reply. Concierge's `model::transcript::verbatim` moved to `ensemblr_ui::markdown::verbatim`, which both apps' prompts use. The daemon's two copies of "the live, ready Workspace's worktree" are one `workspaces::live_worktree`, and the sidebar's and the chat tabs' wrapping step are one `model::step` (with no open tab, going back now lands on the last tab, not the first).
- **Why:** part B ported Concierge's question model and verbatim fence nearly verbatim, and rust-doctor's gate blocks duplicate function bodies in production code; shared code goes in `crates/` (ADR 0102), as phases 6–7 did with `ensemblr-runtime`.
- **How to undo:** move `crates/ensemblr-ui/src/question.rs` back into `concierge-app/src/model/question.rs` and `ensemblr-app/src/ui/chat/attention/question/form.rs`, and `markdown/verbatim.rs` back into `concierge-app/src/model/transcript.rs`; rust-doctor then fails again.
- **ADR:** none.

### 2026-10-25 HH:MM · Phase 8 (TSC-320)
- **Decision:** The crate-level `#![expect(dead_code)]` in `ensemblr-app` is gone. Phase 15's step 0 seams that nothing reaches yet carry their own expectations (`ui/{settings,projects,setup,shortcuts}.rs`, `state/prefs.rs`, `ThemeChoice`, `Command::is_binding`, `AppState::back`, `SendKey::ModEnter`, the last three only outside tests), and phase 10's seam (`ChatTabsView::follow_review`, `ComposerState::attach_review`) carries one until the Main window makes its `ReviewState`. The landing card's strings, the unused accessors and two unused test helpers were deleted.
- **Why:** the expectation was shared with phase 15, which hasn't merged; keeping it whole would have hidden phase 8's own dead code.
- **How to undo:** phase 15's and phase 10's integrations delete their expectations when they wire the seams.
- **ADR:** none.

### 2026-10-25 HH:MM · Phase 8 (TSC-320)
- **Decision:** The approval and question card sits in the composer's column (720 wide at most, 24 each side, 12 above, 16 below), and a draft tab's empty state in the timeline's column. An answer whose parse runs in the background shows three flat bars until it lands (`SessionTimeline::is_parsing`). The `@`/`/` popup rows and the timeline log have accessible names.
- **Why:** the parts drew these in their own scene harnesses; in the real chat tabs the card ran edge to edge and the empty state sat against the panel's edge.
- **How to undo:** `ui/chat/view.rs` (`render`, `timeline_area`), `ui/chat/timeline/row/text.rs` (`parsing`).
- **ADR:** none.

### 2026-10-25 HH:MM · Phase 8 (TSC-320)
- **Decision:** Phase 9's "Attach Selection to Chat" and phase 10's "Add to chat" are left for those phases' integrations: this tree has no terminal selection source and no `ReviewState` instance to wire them to. The store and `ComposerState::attach_text`/`attach_review` are ready for them.
- **Why:** wiring either needs code those phases own, not a few lines here.
- **How to undo:** nothing to undo.
- **ADR:** none.

### 2026-10-25 HH:MM · Phase 8 (TSC-320)
- **Decision:** While the Board, History or Settings covers the centre, the shown Workspace's chat tabs suspend as a hidden Workspace's do: the open timeline unsubscribes and drops its rows, and its unread isn't cleared. Coming back reads the window again.
- **Why:** the bench's Board phase cost twice phase 7's CPU: the hidden tab kept parsing what streamed in and marked its Session read behind the Board ("cleared when a tab is seen").
- **How to undo:** `ChatTabsView::follow_selection` in `ui/chat/view.rs`.
- **ADR:** none.

### 2026-10-25 HH:MM · Phase 8 (TSC-320)
- **Decision:** The composer's token renderer holds the composer and its field weakly. gpui-component keeps a field's renderer in the field's state, so the strong handles made a cycle and every chat tab left behind kept its composer and its timeline alive, subscribed and parsing.
- **Why:** found by the bench (RSS and Board CPU) and pinned by `a_tab_left_lets_its_timeline_go`; noted in `docs/gpui.md`.
- **How to undo:** not to be undone.
- **ADR:** none.

### 2026-10-24 HH:MM · Wave 3 merge (TSC-312)
- **Decision:** Each phase keeps its commands in a table of its own, one line in `command::TABLES`, and everything reads them through `command::all()`. Phase 7's table is `command::COMMANDS` again; phase 9's compile-time join is gone.
- **Why:** phases 9 and 10 joined tables in a const array and phases 8 and 15 chained them through `all()`. One way had to win, and `all()` was already what every reader called after phase 15.
- **How to undo:** `apps/ensemblr/crates/ensemblr-app/src/command.rs` (`TABLES`, `all`); the readers don't change.
- **ADR:** none.

### 2026-10-24 HH:MM · Wave 3 merge (TSC-312)
- **Decision:** The four phases' local migrations run in the order the step 0s merged: phase 9's `terminals` (`LOCAL_V4`), phase 10's review tables (`LOCAL_V5`), phase 15's `local_settings` (`LOCAL_V6`), phase 8's `queued_messages.message` (`LOCAL_V7`).
- **Why:** each phase added a fifth migration. Nothing has shipped, so the order is free; the tables don't touch each other.
- **How to undo:** reorder `MIGRATIONS` in `ensemblr-daemon/src/store.rs` before anything ships.
- **ADR:** none.

### 2026-10-24 HH:MM · Wave 3 merge (TSC-312)
- **Decision:** The code grammars phases 8 and 10 need are a feature of `ensemblr-ui`, `code-grammars`, which only Ensemblr's app turns on. A build of Concierge alone highlights Markdown and JSON as before. A build of both apps together, as `just ui-snapshots` and `just check` do, unifies Cargo features, so Concierge gets the grammars there too. Its 288 snapshots, rendered twice that way, match two renders of `433d4247` apart from render noise.
- **Why:** Concierge must not change. Cargo can't keep a feature from one app in a build that holds both, and Concierge's snapshot fixtures have no code blocks in the new languages.
- **How to undo:** move the list back to `ensemblr-app`'s `gpui-component` line, in `crates/ensemblr-ui/Cargo.toml` and the app's manifest.
- **ADR:** none.

### 2026-10-24 HH:MM · Wave 3 merge (TSC-312)
- **Decision:** `ensemblr-terminal` and the daemon don't list `alacritty_terminal`, `portable-pty`, `rustix`, `tracing`, `ensemblr-terminal` or `nix` yet. The workspace declares them, and phase 9's Builder A adds each line with the code that uses it.
- **Why:** rust-doctor fails a dependency no code uses, and step 0 has no such code.
- **How to undo:** nothing to undo; part A adds the lines.
- **ADR:** none.

### 2026-10-24 HH:MM · Wave 3 merge (TSC-312)
- **Decision:** The View menu's groups run phase 7's (0 to 2), the dock's (3, 4), review's tabs and diff (5, 6), the palette (7), the Settings panes (8), the themes (9), then the chat tabs' items (10). In File, Close Tab (⌘W) and Close Window (⌘⇧W) are the last two groups.
- **Why:** phases 8, 9, 10 and 15 each took View group 3 and File group 2 or 3 for themselves, which would have mixed unrelated items with no separator.
- **How to undo:** the group numbers in `command/{chat,settings,review,terminals}.rs`.
- **ADR:** none.

### 2026-10-24 HH:MM · Wave 3 merge (TSC-312)
- **Decision:** The daemon routes the terminal, review and settings requests in `ops::answer`, phase 15's front door, which the connection and the in-process test client both call. `PROTOCOL_VERSION` is 4.
- **Why:** phase 9 routed its requests in the connection, so the in-process client would have missed them, and `ops::handle` is at rust-doctor's complexity limit. The wire changed in all four phases, so the version moves once.
- **How to undo:** `ensemblr-daemon/src/{ops,connection}.rs`; `ensemblr-protocol/src/handshake.rs`.
- **ADR:** none.

## Phase 9 (TSC-321)

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** `[environment_variables]` in `.ensemblr/settings.toml` stays inert. The rule that a `PATH` key turns the login `PATH` off applies to `config.json`'s `environment` and the repository's personal variables, and to phase 14's layers when they come.
- **Why:** 0.2 accepts the table and reads nothing from it (guide 12), and ADR 0107 keeps 0.2's meanings.
- **How to undo:** add the table as the lowest layer in the daemon's terminal environment builder.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** Scripts run under the first of `/bin/zsh`, `/bin/bash` and `/bin/sh` that exists. On NixOS that is `/bin/sh`.
- **Why:** guide 07 lists those shells in that order, and committed scripts use `VAR=value cmd`, which fish rejects.
- **How to undo:** pick the login shell when it is POSIX, in the daemon's terminal service.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** Every Workspace's dock has its Terminal tab, but the shell behind it starts the first time the tab is shown.
- **Why:** ten Workspaces would otherwise start ten shells nobody looks at.
- **How to undo:** start a Shell when a Workspace opens, in the app's dock state.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** The setup script's log file and `WorkspaceDetail.setup_log` are gone. Its output lives in the setup terminal, and like 0.2's it doesn't survive a daemon restart.
- **Why:** one terminal service starts every script (ADR 0114), and the pane is the record.
- **How to undo:** tee the setup terminal's output to `<data>/logs/setup/<id>.log` again.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** Programs can't write the clipboard through OSC 52.
- **Why:** a program in a terminal shouldn't be able to replace what the user copied without asking.
- **How to undo:** turn on `Osc52` in `ensemblr-terminal`'s grid config, behind a setting.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** The italic files of JetBrains Mono Nerd Font aren't bundled; italic cells draw upright.
- **Why:** they add about 4.8 MB to every build.
- **How to undo:** add the two files to `ensemblr-ui`'s fonts.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** On macOS, Option composes characters in a terminal, as in Terminal.app; it doesn't act as Meta.
- **Why:** it is the platform's default, and dead keys keep working.
- **How to undo:** a setting that maps Option to Alt in the app's key translation.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** `terminalScrollbackMb` counts megabytes of grid cells, turned into lines at the terminal's width (10 MB is about 3,500 lines at 120 columns), not 0.2's raw output bytes.
- **Why:** the grid keeps cells, not bytes, and this keeps the setting's memory meaning honest.
- **How to undo:** change the conversion in `ensemblr-terminal`.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** On Linux a finished selection is also copied to the primary selection, and middle-click pastes from it.
- **Why:** every Linux terminal does this.
- **How to undo:** drop the `write_to_primary` call in the terminal view.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** Attach selection to chat is in the menus but disabled until phase 8's attachment store works; it calls that store (`attachments::store`, as a terminal selection) and needs no request of its own.
- **Why:** phase 8's step 0 is merged, but its store is a skeleton until phase 8's part C fills it.
- **How to undo:** nothing to undo; enable it once the store works.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** A script waiting at a password prompt makes its Workspace Needs you through its Activity (`NeedsYou::Password`), rather than a new `waiting_for_input` field on the summary.
- **Why:** the sidebar, the Board, the tray and notifications already show Activity, so they all show it with nothing new to read.
- **How to undo:** add the summary field and drop the variant.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** Stop and Restart send SIGTERM to the terminal's process group, then SIGKILL after 3 s. Closing a Shell and the daemon stopping send SIGHUP first.
- **Why:** SIGTERM is what a dev server expects from Stop; SIGHUP is what a shell expects when its terminal goes.
- **How to undo:** change `StopHow` in `ensemblr-terminal`.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** The password prompt is detected from the cursor line's text alone, without checking that the terminal turned echo off.
- **Why:** 0.2 does the same, and `read -p` prompts echo.
- **How to undo:** also require ECHO off from the PTY's termios.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** A terminal whose process ended keeps its tab, showing its exit code, with Restart and Close.
- **Why:** one rule for every kind, and the output stays readable after a crash.
- **How to undo:** close Shell tabs on exit 0, in the app's dock.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** Terminal agents come back after a daemon restart like Shells, resuming the worktree's latest conversation (`claude --continue`, `codex resume --last`, `vibe --continue`). They run in dock tabs, as the glossary says.
- **Why:** exact session ids need the control layer, which is phase 12.
- **How to undo:** stop restoring `agent:*` rows in the daemon's terminal service.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** A paste or typed text over 4 MiB is refused whole with `paste_too_large`.
- **Why:** 0.2 cut everything past 64 KiB without a word, after the whole paste had crossed to the main process.
- **How to undo:** change `MAX_PASTE` in core.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** Run or Stop Default Script is Ctrl+Shift+R on Linux and ⌘R on macOS.
- **Why:** plain Ctrl+R stays a shell's reverse search.
- **How to undo:** change the chord in the app's terminal commands.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** The dock's open or closed state stays one setting for the window; only its selected tab is kept per Workspace.
- **Why:** guide 07 remembers the open tab per Workspace, and phase 7 already keeps the dock's state with the other regions.
- **How to undo:** move `open.dock` into the per-Workspace dock state.
- **ADR:** none.

### 2026-10-24 · Phase 9 (TSC-321)
- **Decision:** A terminal grid has at most 1000 columns and 500 rows, and a frame carries at most 2 MiB of rows; the rest follow in the next frames.
- **Why:** a full screen of truecolor cells at the plan's 1000×1000 can't fit in one 16 MiB frame of JSON.
- **How to undo:** raise `GridSize::MAX_ROWS` or `FRAME_BUDGET`.
- **ADR:** none.

## Phase 10 (TSC-322)

**ASSUMPTIONS.md**, phase 10 (the plan's §8 defaults, as decided):

- The code surface draws GPUI list rows and highlights them with gpui-component's tree-sitter
  highlighter. It isn't built on gpui-component's editor, which has one buffer and one gutter, so it
  can't show old and new line numbers, a separate parse per side, aligned split columns or threads
  between lines. The phase file says so.
- The diff runs on gitoxide's `gix-imara-diff` 0.3.2 (Apache-2.0), through `gix::diff::blob`, and
  counts as the "imara-diff" ADR 0103 names. Upstream `imara-diff` isn't added: that would be a
  second copy of the same algorithm.
- Display and highlighting stop at 1 MiB or 20,000 lines per side. A bigger file opens cut to its
  first 20,000 lines, with a notice. Diffs and line counts go up to 8 MiB, as phase 4 set. A binary
  file shows its sizes and nothing else.
- The PR state is refreshed on a timer only while GitHub's side can change unseen. That reads ADR
  0108's "nothing polls" as being about local state: every local signal is an event (the watcher, a
  push seen as the remote-tracking ref moving, a pull request command in a tool call or a terminal
  line, the Checks tab opening, the window regaining focus). GitHub has no push channel `gh` can
  reach without a stored token, and Ensemblr 0.2 ADR 0013 forbids storing one. So the daemon keeps
  one coalesced timer, ADR 0108's other rule: one deadline queue, deadlines rounded to 5 s, at most
  2 `gh` at once, 30 s while checks run or within 3 minutes of a push, 120 s for an open or draft
  pull request or a pushed branch without one, and no timer for a branch with no upstream, a merged
  or closed pull request, an archived Workspace, or a repository off GitHub.
- Review and Fix errors ship in phase 10, on the same prompt path as the pull request actions.
  With no chat open, the daemon opens a new Session instead of refusing. Phase 12's
  `ensemblr_start_review` sends the same brief.
- Ready to merge opens the summary. A draft offers Mark ready first, and merging one is refused.
- The warned override is `gh pr merge --admin`. GitHub's policy still decides, and its refusal is a
  code.
- Ensemblr's own comments are threads with replies. There is no edit: delete and write again.
  GitHub's threads are read-only.
- The PR and Changes actions live under File ▸ Pull Request and File ▸ Changes. The toggles are in
  View, and the row and thread actions in the panels' own menus.
- The grammars are bash, CSS, Go, HTML, JavaScript, JSON, Markdown with inline, Python, Rust, TOML,
  TSX, TypeScript and YAML. SQL is out: its grammar crate pins an older `cc` than the workspace
  locks. They sit behind `ensemblr-ui`'s `code-grammars` feature, which only the app turns on.
- ⌘P searches through phase 8's file index, which the composer's `@` needs too. Phase 8 ranks
  with Concierge's scorer; `nucleo-matcher` arrives with phase 15's palette.
- The title and description editor is seeded from the open pull request, or starts empty so the
  agent writes them. `[prompts].create_pr` steers the agent and shows as a hint under the editor. It
  isn't a template. **Ask the user.**
- Split view is off by default. It is one app-wide toggle, offered at 900 px of surface width or
  more.
- Discarding while an agent runs is allowed. The dialog says how many Sessions are running.
- Comments can sit on removed lines (the old side) in the app. The Control layer's `lineNumber`
  stays on the new side, as in 0.2.
- Images render only inside the Markdown preview. Any other binary file shows its sizes.
- The close-out runs when a pull request the log recorded as open is seen merged, even after
  downtime. The first sight of one that was merged before Ensemblr knew it closes nothing out.
- An `UNKNOWN` mergeability carries the last verdict for the same head commit for at most 10
  minutes.
- A personal `[prompts]` override waits for phase 15's settings. Phase 10 reads the committed
  text.

## Phase 15 (TSC-327)

Each entry under `### 2026-10-24 HH:MM · Phase 15 (TSC-327)`, in the file's fields.

1. **Decision:** The pane the spec calls Providers is labelled Harnesses; the key stays
   `app.providers`. **Why:** the glossary avoids "provider" for a Harness, and renaming the key
   would break Ensemblr 0.2's file. **How to undo:** one string in `strings/settings.rs`.
   **ADR:** none.
2. **Decision:** Repository → Misc is left out. **Why:** 0.2's docs don't say what it holds.
   **How to undo:** add a `SettingsPane` variant and a pane module. **ADR:** none.
3. **Decision:** Settings fills the window under the title band, and its nav takes the sidebar's
   252 px instead of a second list inside the panel, as Concierge has it. **Why:** at the 960 px
   minimum a second list would leave about 450 px for the rows. **How to undo:** `ui/settings/view.rs`
   and the Main window's overlay. **ADR:** none (a departure ADR 0116 allows, recorded in the
   phase file).
4. **Decision:** The chords are guide 13's, with Ctrl and Alt on Linux, except: ⌘J stays Jump to
   Needs You and Queue is ⌥↵; ⌘O opens the primary Open in target and Open Project… has no chord;
   ⌘W closes a tab and Close Window is ⌘⇧W; Toggle Dock is ⌘⌥J; the tool-call toggle is ⌃O on macOS
   and Alt+O on Linux, where Ctrl+O is ⌘O's. Shortcuts can't be changed in v1. **Why:** phase 7
   already gave ⌘J to Jump to Needs You, and a chord can mean one thing per platform only.
   **How to undo:** the `keys` of each entry in `command.rs` and `command/settings.rs`.
   **ADR:** none.
5. **Decision:** Your own `[prompts]` text for a project beats the committed text, for you only;
   clearing yours falls back to it, then to `config.json`'s rules and defaults. **Why:** guide 12,
   the `[prompts]` reference ADR 0107 points at, says so; guide 11 says "layered under". **How to
   undo:** `ensemblr_core::layers::prompts::effective`. **ADR:** none.
6. **Decision:** `config.json` gains `app.appearance.reduceMotion` and `increaseContrast`
   (`system`, `on`, `off`; `system` by default), and `codex` joins `roleAssignments[].runtime`.
   **Why:** the design language asks for both settings and ADR 0107 allows new keys; 0.2 reports
   them as unknown keys, field by field, until cutover. **How to undo:** the schema copy and
   `config/spec.rs`. **ADR:** none.
7. **Decision:** A rewrite of `config.json` keeps unknown keys and the file's indent, but not
   always its key order: builds that include the app keep it, a daemon built alone sorts. **Why:**
   GPUI turns serde_json's `preserve_order` on for the whole build; byte-level preservation would
   need another JSON library. **How to undo:** a `jsonc-parser` based writer in `user_config`.
   **ADR:** none.
8. **Decision:** The root directory is kept per Machine in the daemon's `local_settings` table,
   never in `config.json`. `ENSEMBLR_NEXT_ROOT` and `ENSEMBLR_NEXT_DIRS` win and lock the row, and
   `~/Ensemblr` is refused until cutover. Changing the root moves and deletes nothing. **Why:**
   ADR 0106; `config.json` has no root key. **How to undo:** `ensemblr-daemon/src/root.rs` and
   `store.rs`. **ADR:** none.
9. **Decision:** App settings have no personal layer; the root, open at login and the primary
   Open in target are the only per-Machine values outside the file. **Why:** 0.2's personal layer
   lived in SQLite rows the new app doesn't have. **How to undo:** a layer in
   `config::resolve`. **ADR:** none.
10. **Decision:** Settings that nothing reads yet are shown off, with "No effect in this version",
    and a test keeps the list honest; Ensemblr 0.2's built-in Concierge settings and the
    one-value dictation language are kept but not shown. **Why:** the spec asks every setting to
    be reachable and honest. **How to undo:** `INERT` and `HIDDEN` in `config/spec.rs`.
    **ADR:** none.
11. **Decision:** The language picker offers System and English. A stored `ru` or `el` stays
    selected and is sent to agents; the interface stays English. **Why:** ADR 0115 ships English
    first. **How to undo:** `strings` and the General pane. **ADR:** none.
12. **Decision:** The diagnostics bundle lists which settings are set and where from, never their
    values, and counts projects and workspaces without names. It is saved under the data
    directory and copied. **Why:** it goes into bug reports. **How to undo:**
    `ensemblr-daemon/src/diagnostics.rs`. **ADR:** none.
13. **Decision:** Environment files and required environment variables (0.2's Environment pane
    and setup check 7) aren't in v1. **Why:** the schema has no key for either. **How to undo:**
    a schema key and a setup check. **ADR:** none.
14. **Decision:** One density only; `markdownStyle` is the only density-like setting. **Why:**
    design language §6 Q6. **How to undo:** a new key and theme sizes. **ADR:** none.
15. **Decision:** In the palette, digits type into the query; bare digits pick only in pickers
    without an input (the model picker, Open in's menu). Groups are ordered by their best match,
    with ties broken Commands, Workspaces, Projects, Chats, Files; five rows a group, eight files;
    an empty query shows Recent. Commands are matched in the app, everything else by the daemon.
    **Why:** a query can hold digits; the app already has every command's label. **How to undo:**
    `model/palette.rs` and `ensemblr-daemon/src/palette.rs`. **ADR:** none.
16. **Decision:** The sidebar footer leaves a slot for sync status, which phase 16 fills. About
    opens Settings → General → Version. **Why:** sync arrives later; 0.2 kept the version in
    General. **How to undo:** `ui/sidebar/footer.rs` and the About handler. **ADR:** none.
17. **Decision:** Increase contrast means borders at 3:1, secondary text at 7:1 and opaque chrome
    without blur. On Linux the app reads the desktop portal's contrast and animation settings as
    they change; on macOS it reads them at start and on activation until phase 18. **Why:**
    opaque chrome is the simplest guarantee and matches macOS's own behaviour. **How to undo:**
    `ensemblr-ui`'s theme and `ensemblr-desktop`'s `a11y`. **ADR:** none.
18. **Decision:** The Repository panes show `config.json`'s `repositoryDefaults` and
    `repositoryRules` read-only, with Open config.json; there is no rules editor in v1. **Why:**
    the rules are a list keyed by path matches that a form would mangle. **How to undo:** a rules
    editor in `ui/settings/repo`. **ADR:** none.
19. **Decision:** The daemon launches Open in targets, with the display variables and activation
    token the app passes; the executable override in Harnesses writes
    `repositoryDefaults.<harness>ExecutablePath`. **Why:** the daemon owns behaviour (ADR 0105), and
    the override is where phase 6 already reads it. **How to undo:** `ensemblr-daemon/src/open_in.rs`.
    **ADR:** none.
20. **Decision:** The six code theme ids are four families, each in a dark and a light cut,
    shipped as gpui-component highlight themes made from the public MIT palettes; One Light is
    one-dark-pro's light cut. **Why:** the schema says the light ids equal their dark siblings.
    **How to undo:** `ensemblr-ui/assets/themes/code/`. **ADR:** none.
21. **Decision:** The wizard's Welcome step asks how to start and Ready does it, after the Harness
    and GitHub checks; Decide later and Skip setup stay available, and re-running the wizard undoes
    nothing. The wizard doesn't ask for the root or the language. **Why:** a clone or a new
    repository needs `gh` first. **How to undo:** `ui/onboarding`. **ADR:** none.

## Phase 8 (TSC-320)

- Paging: a window of 600 top-level rows per open tab, older pages prepended and the far side
  evicted, `ReadTimeline { after }` coming back down; no `around` and no per-Subagent pages (a
  page holds every entry; a card's steps are what the window holds). (Q1, Q2.)
- No Concierge-style turn fold: one collapsed row per tool call, plus ⌃O. (Q3.)
- Queue is ⌥↵ in the composer; ⌘J stays Jump to Needs you. (Q4.)
- ⌘W closes a chat tab; Close Window moves to ⌘⇧W. (Q5.)
- ⌘1–⌘8 open a chat tab and ⌘9 the last one. They are bindings of the Main window's key context,
  listed in the shortcut reference and in no menu, as phase 15's table asks of a command with no
  menu place.
- Stop is ⌘. (Ctrl+. on Linux); Escape never stops. (Q6.)
- Tab order is the daemon's `rank` (`MoveSession`, `SessionMoved`). (Q7.)
- A new tab is an app-side draft tab until its first message; closing the last leaves one. (Q8.)
- Approval and question cards replace the composer; the draft is kept; a waiting approval comes
  before Questions. (Q9.)
- Pi's extension tool presentation (`tool-presentation.v1`) is deferred to phase 12 with a generic
  presenter now. (Q10.)
- `#` opens one "No issue tracker connected" row until phase 14. (Q11.)
- Branch from here on a prompt row when the Harness can branch. (Q12.)
- Thinking collapses to one line with its duration, from the entries' `at`; no `took_ms` on the
  wire. (Q13.)
- No partial tool output is shown for any Harness: the harness event model has none; a running
  tool shows a working mark until its result.
- A failure row has no Details disclosure: the provider's text stays in the daemon's log.
- The app doesn't read config.json yet: Ensemblr 0.2's defaults until phase 15's config
  subscription feeds the preferences.
- `@` ranks with Concierge's subsequence scorer, not `nucleo-matcher`.
- SQL code isn't highlighted: tree-sitter-sequel pins `cc` 1.2 against the tree's 1.6.
- Unclosed fences stay plain while streaming (Q15); no context gauge refresh (Q16); unread clears
  when the tab is open in a focused window (Q17); drafts don't survive a restart (Q18); no
  spellcheck (Q19); attachments at `.context/attachments/<sha256>/<name>` (Q20); the Harness shows
  only in the tab's tooltip and the picker (Q21).
- Highlighting fallback if the cache spike fails: synchronous under 2 KiB, plain above. (Q14.)

### 2026-10-24 19:20 · Phase 7 (TSC-319)
- **Decision:** The look follows ADR 0119: Concierge's frame, translucent blurred chrome, radii and type, with Ensemblr's own dense two-line rows, the Board and status by shape; blue only means "needs you". The minimum window is 960×600; below 1101 px wide the sidebar and the right panel take turns. The JetBrains Mono Nerd Font sits behind an `ensemblr-ui` feature only Ensemblr turns on, so Concierge's binary doesn't grow.
- **Why:** the user asked mid-run for Concierge's design cues and its blur; the design language records the rest.
- **How to undo:** `crates/ensemblr-ui` theme and chrome, `docs/plan/ensemblr/design-language.md`, ADR 0119.
- **ADR:** 0119.

### 2026-10-24 19:20 · Phase 7 (TSC-319)
- **Decision:** History rows get Restore and Delete… in their own menu (Delete asks first, and its button in the row is neutral; only the dialog is red), and File gets Retry Connecting, which works only while disconnected. The tray, the quit flow and open at login live in the shared `crates/ensemblr-desktop`, with Concierge's tray, socket and autostart as thin adapters over it. ⌘Q is a standard quit and the daemon keeps the agents running. The app's frame check counts 4 frames a second while streaming, because the app draws only when something changes.
- **Why:** the contract had no commands for them, and a disabled button with no way to act is a dead end.
- **How to undo:** `ensemblr-app`'s command table and handlers.
- **ADR:** none.

### 2026-10-24 19:20 · Phase 7 (TSC-319)
- **Decision:** The Mac check of the real menu bar and traffic lights is not done: over SSH the Mac refuses to start or capture GUI apps (`launchctl asuser`: "Could not switch to audit session"; `screencapture` can't read the display). `just mac-check` passes, and the macOS-chrome snapshots render on Linux with placeholders where the lights sit (they show "Ctrl+J" where the Mac build shows ⌘J). Someone at the Mac needs to launch `just app` and compare once; phase 18 owns it.
- **Why:** the Mac's session doesn't allow it, and faking it is ruled out.
- **How to undo:** n/a.
- **ADR:** none.

### 2026-10-24 17:10 · Phase 6 (TSC-318)
- **Decision:** The permission mode belongs to the Workspace, not to each chat tab, and Pi runs all three modes (the shared Pi extension already holds every tool call until the daemon answers), so the phase file's `mode-unsupported` for Pi is dropped. Codex's Read only is enforced by the daemon declining writes.
- **Why:** ADR 0109 and the glossary make the mode a Workspace's; the Pi driver already supports it.
- **How to undo:** `ensemblr-core`'s permission decision table and `ensemblr-daemon`'s sessions actor.
- **ADR:** none.

### 2026-10-24 17:10 · Phase 6 (TSC-318)
- **Decision:** ADR 0110's Codex questions, answered: the playbook names tools as `mcp__ensemblr__ensemblr_<op>`, Codex's own convention; Codex has native sub-agents on by default (switched off with `features.multi_agent=false` in phase 12); skills use `SKILL.md` as Claude's do; a Codex chat has no redaction in phase 6, as ADR 0110 allows.
- **Why:** read from the Codex 0.163 app-server schema and `concierge-codex`.
- **How to undo:** phase 12 revisits the first two.
- **ADR:** none (ADR 0110 asked for these as Consequences lines; they go there when phase 12 settles the delegation switch).

### 2026-10-24 17:10 · Phase 6 (TSC-318)
- **Decision:** `Config.harnesses` (and `ENSEMBLR_NEXT_HARNESSES=0` for tests that start the binary) is off in every test, so no test daemon ever starts the user's real `claude`, `codex` or `pi`; a test checks it. A start, resume or branch waits up to 20 s for the first Harness probe instead of failing `harness_unavailable` at startup.
- **Why:** Claude's catalogue probe runs the user's `SessionStart` hooks and MCP servers.
- **How to undo:** `ensemblr-daemon`'s `config.rs` and `harnesses.rs`.
- **ADR:** none.

### 2026-10-24 17:10 · Phase 6 (TSC-318)
- **Decision:** Smaller calls: unread doesn't count the user's own prompts; summary changes that are only text, context, cost or plan go out at most every 250 ms, state changes the next frame; timeline pages hold at most 500 entries and a read flushes the writer first; a new Harness process's first cost report counts as the Session's whole total when it isn't below what the Session already cost; the latest branch point lives under seq 0 of `branch_points`, so Claude can branch at the first prompt after a restart; cost is stored in micro-dollars.
- **Why:** each is the plan's default or a bug the live tests found.
- **How to undo:** `ensemblr-daemon`'s `sessions/` and `hub/`.
- **ADR:** none.

### 2026-10-24 17:10 · Phase 6 (TSC-318)
- **Decision:** Pi's live smoke test is logged as a blocker, not faked: the Pi on this machine is set up with an OpenAI provider through a ChatGPT account, which refuses every model (`model_not_found … not supported when using Codex with a ChatGPT account`). Pi's fixture tests pass; its live Approval and Read-only behaviour is unverified until a working provider is set in `ENSEMBLR_LIVE_PI_MODEL`.
- **Why:** an account limit nobody here can change.
- **How to undo:** set a provider Pi can use and run its live recipe.
- **ADR:** none.

### 2026-10-24 13:00 · Phase 5 (TSC-317)
- **Decision:** The daemon allocates with jemalloc in one arena (`narenas:1`). glibc grew 9.4–9.7% over the soak against the 5% budget, mimalloc 6.3% at twice the memory, jemalloc with its default arenas 0.3% but about 5 MB more; one arena gives 0.1% at about 1 MB over glibc, with CPU and latency unchanged. A `[profile.dev.package.tikv-jemalloc-sys] opt-level = 3` override lets its `configure` pass in the Nix shell. heaptrack no longer sees the daemon's allocations.
- **Why:** the live heap was flat; the growth was the allocator keeping freed memory. Budgets can't be loosened (ADR 0108).
- **How to undo:** drop the `#[global_allocator]` in `ensemblr-daemon/src/main.rs`; see ADR 0118.
- **ADR:** 0118.

### 2026-10-24 13:00 · Phase 5 (TSC-317)
- **Decision:** A stopping daemon gives its store 5 s to write the timeline entries still waiting, then logs a warning and exits without them, as a crash would; the runtime shuts down with a 1 s timeout.
- **Why:** during the first soak a slow disk held a commit and shutdown waited forever.
- **How to undo:** `ensemblr-daemon`'s `daemon.rs`, `main.rs`, `sessions/writer.rs`.
- **ADR:** none.

### 2026-10-24 13:00 · Phases 4–5 (TSC-331, TSC-332)
- **Decision:** Three Concierge daemon bugs that only showed as flaky tests were fixed on this branch, each with a unit test, in commits of their own: an unlocked Account kept showing "needs Recovery key" until the next full pull (a0308395); an engine that started while the daemon stopped never heard the stop, so shutdown hung (a9e8b605); a lease granted after its turn ended was released before the transcript reached the server, against ADR 0077 (13962f47). One test was also made to wait for an invitation it raced (804b2819).
- **Why:** they kept `just check` red under load on master too, and they are real bugs a user can hit. This changes Concierge's behaviour only where it was wrong.
- **How to undo:** revert the four commits; each is self-contained.
- **ADR:** none.

### 2026-10-24 07:30 · Phase 5 (TSC-317)
- **Decision:** A Session's record is an event (`SessionOpened` on its Workspace's subject); its timeline is a local `timeline` table written in batches, never one event per delta. There is no `ensemblr/session` subject. Ensemblr has its own `SessionId`, separate from the Harness's. `unread` is a count and stays 0 until phase 6. The protocol is at version 2.
- **Why:** the phase 5 plan proposed timeline events, the phase 6 plan a local table; following phase 6 now saves redoing it, and ADR 0113 only needs what another Machine needs to carry on.
- **How to undo:** `ensemblr-daemon`'s `sessions/` and `store` modules.
- **ADR:** none.

### 2026-10-24 07:30 · Phase 5 (TSC-317)
- **Decision:** The hub sends at most one update per subscriber every 8 ms (`hub::FRAME`, down from phase 4's 16 ms), and the first change after a quiet spell goes out at once. A subscriber past 256 KiB or 512 pending changes gets one resync instead of a growing queue, and a client that stays behind is retried less often, up to 256 ms apart.
- **Why:** at 16 ms the p99 would sit near the 20 ms budget; resync keeps a slow client from costing the daemon memory.
- **How to undo:** `ensemblr-daemon/src/hub/`.
- **ADR:** none.

### 2026-10-24 07:30 · Phase 5 (TSC-317)
- **Decision:** The fake Harness runs inside the daemon and is chosen by a `fake/<script>` model id only when `ENSEMBLR_NEXT_FAKE_HARNESS=1`. One token per text delta (about 3,000 deltas a second at full load). Latency stamps (`[[t:N]]`) ride on every fourth text or thinking delta, never on tool input. The bench reports words per second as tokens per second. Its own timers and text count as the daemon's CPU; no Harness output is parsed, so the real drivers' JSON parsing isn't in these numbers.
- **Why:** reproducible runs without spending tokens; the stamps measure the daemon's own path.
- **How to undo:** `crates/ensemblr-fake-harness`, `apps/ensemblr/crates/ensemblr-bench`.
- **ADR:** none.

### 2026-10-24 07:30 · Phase 5 (TSC-317)
- **Decision:** The bench runs in a temp root under `/var/tmp`, because the forbidden-place guard refuses anything under `~/Ensemblr`, which includes this worktree's `target/`. A miss keeps the root for inspection; the slow-mode gate test (a process-wide lock that makes events back up) sets its own temp root so `just check` leaves nothing behind. Soak growth is the median RSS of the last minute against minutes 5–6. `cargo-flamegraph` and `perf` are in the dev shell for `just bench-profile`.
- **Why:** the plan's open questions.
- **How to undo:** `ensemblr-bench` and the `bench*` recipes.
- **ADR:** none.

### 2026-10-24 05:20 · Phase 4 (TSC-316)
- **Decision:** Phase 4 was built by four builders in plain copies of the tree against a frozen contract commit (2fe207a0), then merged in the order core, watcher and hub, lifecycle, socket and CLI, with one integration commit (d501b4e0).
- **Why:** four builders in one checkout break each other's builds; a frozen contract let them work at once.
- **How to undo:** not needed.
- **ADR:** none.

### 2026-10-24 05:20 · Phase 4 (TSC-316)
- **Decision:** The client starts the daemon itself when it finds no socket, and the daemon detaches (`setsid`). A lock file beside the socket keeps a second daemon out. `--socket` only connects and never starts one. Concierge's client never auto-starts; the Ensemblr app can switch to systemd or launchd later.
- **Why:** the plan asks for "starts when the CLI or the app finds no socket"; the CLI is the only client until phase 7.
- **How to undo:** `ensemblr-client`'s `connect_or_start`; an hour.
- **ADR:** none.

### 2026-10-24 05:20 · Phase 4 (TSC-316)
- **Decision:** `config.json` and `settings.toml` are validated by hand, field by field, with a test that every key of the two copied schemas loads; there is no `jsonschema` crate. Phase 4 never writes `config.json`. An unknown `run_mode` falls back and also gets a warning. Problems with `[infisical]`'s required keys are errors, because the whole block is then ignored. A blank setup or archive command at any layer means "no command", so a repository can switch off a user default.
- **Why:** 0.2 kept its schemas honest the same way, and the per-field fallback rule doesn't fit a whole-document validator.
- **How to undo:** `ensemblr-core`'s `config` and `settings` modules.
- **ADR:** none.

### 2026-10-24 05:20 · Phase 4 (TSC-316)
- **Decision:** Workspace defaults: a new Workspace starts In progress; an issue Workspace cuts a branch named from the issue title; pull requests from forks are refused until phase 10; removing a Project is refused while it has live Workspaces; the per-workspace port (41000–41999) is allocated now because the setup script needs `ENSEMBLR_PORT`. The setup script runs on create, on restore, and when a Workspace gets its first detail subscriber; its fingerprint is stored only after exit 0. The archive script runs best effort.
- **Why:** the plan's open questions; each is the reading closest to guide 05.
- **How to undo:** `ensemblr-daemon`'s `workspaces` module.
- **ADR:** none.

### 2026-10-24 05:20 · Phase 4 (TSC-316)
- **Decision:** Archive commits the snapshot through a temporary index (copied from the worktree's, so `git add` stays fast), with `--no-gpg-sign` and the author `Ensemblr <ensemblr@localhost>` unless `Config.git_env` names someone; `.context/` is taken out of that index because git refuses an exclude pathspec that names an ignored path. The base branch moves only with `update-ref` and its old value, never while a worktree has it checked out. A fetch that takes over 10 s counts as offline.
- **Why:** a signing prompt would block archiving, tests have no identity, and the user's index must never change.
- **How to undo:** `ensemblr-daemon/src/git/cli.rs`.
- **ADR:** none.

### 2026-10-24 05:20 · Phase 4 (TSC-316)
- **Decision:** One `notify` watcher serves the whole daemon. On Linux every directory git doesn't ignore gets its own inotify watch; on macOS the worktree root gets one recursive FSEvents watch. Ignore rules come from gix, not the `ignore` crate, so the watcher and the change stats agree. Each Workspace is debounced (100 ms quiet, at most 1 s), and an overflowing queue makes that Workspace rescan. The hub flushes at most every 16 ms per subscriber and keeps only the latest state for a client that is behind.
- **Why:** one watcher per workspace would hit Linux's limit of 128 inotify instances; inotify can't watch recursively.
- **How to undo:** `ensemblr-daemon/src/watch/`.
- **ADR:** none.

### 2026-10-24 05:20 · Phase 4 (TSC-316)
- **Decision:** `concierge-cli`'s account test (TSC-331) fails both tries in some full runs, on the phase 4 base too, so `just check` for phase 4 is green except that one pre-existing Concierge test. Its cause was found (it reads a stale "needs Recovery key" problem left by the last sync round right after `unlock`, and loses only when the machine is idle) and is fixed separately.
- **Why:** it is Concierge's test, not phase 4's code.
- **How to undo:** not needed.
- **ADR:** none.

### 2026-10-24 02:20 · Phase 3 (TSC-315)
- **Decision:** Concierge's `task` subject stays where it is today (the `events.task` column, `Replicated.task`, `WireEvent.task`). `ensemblr-log` takes a small table layout from each app: Concierge keeps its one `task` column, mapped to the kind `concierge/task`; Ensemblr gets `subject_kind` and `subject` columns from `LOG_V1`. Each app lists the log's migrations in its own `user_version` sequence, with no bookkeeping table, so Concierge's database stays at `user_version` 19 with every table unchanged.
- **Why:** the subject was never in the envelope JSON, so adding it there would have changed bytes on disk and on the wire. A bookkeeping table would make master refuse the file.
- **How to undo:** a new ADR and a migration; see ADR 0117.
- **ADR:** 0117.

### 2026-10-24 02:20 · Phase 3 (TSC-315)
- **Decision:** Concierge keeps its own `Recorded` and `Replicated` structs, converted to and from `ensemblr_event::Recorded<P>` with `From`/`TryFrom`. Only the subject kind `concierge/task` exists so far; an unknown kind read from an Ensemblr log is an error until phase 16. The plan's `Sequences` type was left out: `Log` numbers one stream under its own Machine id, and Concierge keeps its `Streams`. `ensemblr-log` gained what phase 4 needs: `Table::kind_events`, a stored `machine_id`, and app migrations in the same file.
- **Why:** type aliases would have meant about 80 call-site edits for no change in behaviour.
- **How to undo:** an afternoon in `concierge-event` and `concierge-store`.
- **ADR:** none.

### 2026-10-24 02:20 · Phase 3 (TSC-315)
- **Decision:** The NixOS VM test now expects the Sync server's 200 with `account_deleted` when one Machine signs the other out, not 204. Master fails `just server-test` the same way since #90.
- **Why:** the server's answer changed in #90 and the test wasn't updated; the phase's Done list needs `just server-test` green.
- **How to undo:** revert d7fed3f2.
- **ADR:** none.

### 2026-10-24 02:20 · Phase 3 (TSC-315)
- **Decision:** Criterion 0.8.2 (Apache-2.0 OR MIT) was added with only `cargo_bench_support`. The commits before fcbb44fa fail `just doctor`; fcbb44fa clears them, so a bisect across phase 3 can see red there.
- **Why:** rust-doctor findings surfaced only once the whole phase was assembled.
- **How to undo:** not needed.
- **ADR:** none.

### 2026-10-24 00:25 · Phase 2 (TSC-314)
- **Decision:** `access.rs` and `host.rs` moved whole into `ensemblr-base`, so `Access`, `GrantNeedsHigherAccess`, `HostAdvice` and `SHARED_SERVICES` live there too and `concierge-core` re-exports them. Core's own ids reuse ensemblr-base's hidden `id!` macro, so there is one `ParseIdError`. `Instructions::FILE_NAME` now takes its value from `ensemblr_base::INSTRUCTIONS_FILE_NAME`. A compile test (`concierge-core/tests/public_names.rs`) imports all 107 former public names through `concierge_core`.
- **Why:** splitting those files would leave half of one concept in each crate; one error type keeps `concierge-store`'s matches working.
- **How to undo:** move the extra items back into `concierge-core`; an hour.
- **ADR:** none.

### 2026-10-24 00:25 · Phase 2 (TSC-314)
- **Decision:** Log targets that come from module paths follow the crate rename (`concierge_claude::…` is now `ensemblr_claude::…`, and the same for the other five). Every other runtime string stayed: binary names such as `concierge-sandbox-init`, the PipeWire node name `concierge-dictation`, `CONCIERGE_*` variables, `concierge::latency`, socket and on-disk paths, `sandbox.json` keys.
- **Why:** the spec keeps runtime names; module-path targets can't keep the old name without renaming modules back. The default filter is plain INFO and only `concierge_daemon` is named in the docs, so nothing a user set breaks.
- **How to undo:** set explicit `target:` strings in the six crates' tracing calls; an hour.
- **ADR:** none.

### 2026-10-24 00:25 · Phase 2 (TSC-314)
- **Decision:** `pi.svg` moved into `ensemblr-ui` with the other 32 icons, but nothing states its licence (its comment says "from pi.dev"). It has to be confirmed or replaced before the shared crates go public (ADR 0103).
- **Why:** removing it would change Concierge's pixels in this phase, which the phase forbids.
- **How to undo:** replace the icon in `crates/ensemblr-ui/assets/`.
- **ADR:** none.

### 2026-10-24 00:25 · Phase 2 (TSC-314)
- **Decision:** `ensemblr-ui` was built in a plain copy of the tree and applied as patches, because two builders in one checkout break each other's builds. Its snapshot check rendered the old code three times and the new code twice: 58 files identical, 227 differing only where old renders also differ among themselves, 3 differing only in a dialog's slide-in position; no unexplained difference. The optional `snapshots::directory()` was left out, because two apps writing one directory would overwrite each other. `concierge-app` dropped `wayland-backend`, which only the blur used, and `NSAccessibility` was added to the objc2 features for the reduce-transparency check.
- **Why:** the renderer isn't deterministic (see phase 1).
- **How to undo:** not needed.
- **ADR:** none.

### 2026-10-24 00:25 · Phase 2 (TSC-314)
- **Decision:** `just check` runs with `NEXTEST_RETRIES=1` when this branch is verified, and the report names every test that needed its retry.
- **Why:** besides the account flake, full-suite runs under load hit one-off timeouts (`memory_skill` daemon shutdown, `daemon::encryption`, on the Mac `daemon::diagnostics without_a_claude…`) that all pass alone. A plain run is red most of the time, on master too.
- **How to undo:** drop the variable once the flakes are fixed.
- **ADR:** none.

### 2026-10-23 23:10 · Phase 1 (TSC-313)
- **Decision:** The snapshot gate compares the same file set and the same dimensions, and treats a pixel difference as noise when two renders of the same commit also differ there. "Pixel for pixel" as written can't pass.
- **Why:** two `just ui-snapshots` runs of one unchanged commit differ in 230 of 288 files: spinner frames, scrollbar fades, a modal's slide-in position, random `/tmp/nix-shell.XXXX` paths and elapsed times. Every difference against the baseline that was inspected is one of those. The comparison scripts are `/tmp/tsc313-tools/compare-snapshots.sh` and `unexplained-diffs.sh` (host ImageMagick, decoded RGBA). The lasting fix is deterministic snapshots (a frozen clock, no animation, fixed paths), which `ensemblr-ui`'s snapshot helper should provide for both apps.
- **How to undo:** nothing to undo; making snapshots deterministic turns the gate back into a strict one.
- **ADR:** none.

### 2026-10-23 23:10 · Phase 1 (TSC-313)
- **Decision:** All 19 Concierge crates moved, not the 17 the phase file counts. `members` lists only `apps/concierge/crates/*` until `crates/` and `apps/ensemblr/crates/` have a crate, and the Nix filesets leave those directories out for the same reason. `AGENTS.md` tells the first new crate to add its directory to both.
- **Why:** Cargo refuses a member glob that matches nothing, and `lib.fileset` fails on a missing path.
- **How to undo:** nothing to undo; phase 2 adds both.
- **ADR:** none.

### 2026-10-23 23:10 · Phase 1 (TSC-313)
- **Decision:** Each crate sets `license` itself rather than inheriting it from the workspace. The boundary check also fails a crate outside `crates/`, `apps/ensemblr/` and `apps/concierge/`, because its side can't be known. `just boundaries` runs in `just ci` as well as `just check`, since it compiles nothing.
- **Why:** the two sides need different values; a crate in an unknown place would escape the license rule.
- **How to undo:** `scripts/check-crate-boundaries.sh` and the `justfile`, a few minutes.
- **ADR:** none.

### 2026-10-23 23:10 · Phase 1 (TSC-313)
- **Decision:** tokio's lock entry was bumped by hand from 1.53.2 to 1.53.3 (version and checksum), because `cargo update -p tokio --precise` also re-pointed windows-sys in 12 other packages.
- **Why:** master fails `cargo deny` on RUSTSEC-2026-0386 today, so `just check` was red before any move. A one-crate bump keeps the change reviewable.
- **How to undo:** revert commit 41539df8.
- **ADR:** none.

### 2026-10-23 23:10 · Phase 1 (TSC-313)
- **Decision:** The test `concierge-cli::account a_new_account_shows_its_recovery_key_once_and_another_machine_needs_it` is treated as a known flake. It failed on master's baseline before any move and passes alone 10 times out of 10. A `just check` run that fails only on it is rerun once.
- **Why:** it is load sensitive and pre-existing; fixing it is Concierge work outside this phase.
- **How to undo:** nothing to undo; the flake needs its own fix.
- **ADR:** none.

### 2026-10-23 21:45 · Plan (TSC-312)
- **Decision:** The plan's ADRs are renumbered from 0097–0111 to 0102–0116 (old number plus 5), and new ADRs start at 0117 instead of 0112. Every reference in the plan, the ADRs and `apps/ensemblr/GLOSSARY.md` moved with them.
- **Why:** master already had ADRs 0097–0101 (Accounts, encryption, Aliases, Storage) when the plan was committed. Two ADRs per number would make citations such as `concierge-crypto (ADR 0098)` in `AGENTS.md` ambiguous. Mapping: 0097→0102 sibling apps, 0098→0103 clean room, 0099→0104 mechanisms and policy, 0100→0105 thin client, 0101→0106 isolation, 0102→0107 0.2's files keep working, 0103→0108 performance, 0104→0109 no sandbox, 0105→0110 equal Harnesses, 0106→0111 control layer, 0107→0112 Concierge Bridge, 0108→0113 Workspace sync, 0109→0114 terminals, 0110→0115 English first, 0111→0116 UI.
- **How to undo:** rename the 15 files back and subtract 5 in the plan files. Ten minutes, but master's 0097–0101 would collide again.
- **ADR:** none.

### 2026-10-23 21:45 · Plan (TSC-312)
- **Decision:** The work runs on the branch `psoldunov/the-new-ensemblr`, not `psoldunov/tsc-312-build-the-new-ensemblr-in-rust-and-gpui` as ADR 0102 first said. ADR 0102 now names the branch the workspace is on.
- **Why:** Ensemblr names a workspace's branch once, from the work's title, and renaming it behind the app leaves the workspace pointing at a branch that no longer exists.
- **How to undo:** nothing depends on the name. Rename the branch from Ensemblr if wanted.
- **ADR:** none.

<!-- Example:
### 2026-10-24 02:40 · Phase 4 (TSC-316)
- **Decision:** Projects registered with "Open project" stay where they are and are not cloned into `~/Ensemblr-next/repos/`.
- **Why:** guide 03 describes it that way for 0.2; cloning would duplicate large repos.
- **How to undo:** `ensemblr-daemon` project registration, about an hour.
- **ADR:** none.
-->
