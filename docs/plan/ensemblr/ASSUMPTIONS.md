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
