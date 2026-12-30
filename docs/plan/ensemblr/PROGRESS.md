# Progress

**Resume here (2026-12-11):** Phases 27 (forge seam and pull request latency) and 28 (GitLab) are planned on branch `psoldunov/gitlab-support` (Workspace `assessing-gitlab-glab`), with ADRs 0239 to 0242 and the glossary's Forges section. The implementation briefs are in that Workspace's `.context/gitlab/work-packages.md`: package 1 (phase 27) goes first and alone, then packages 2 to 5 (phase 28) in parallel child worktrees. Next: create the two Linear sub-issues of TSC-312, then start package 1.

**Before that (2026-12-02 13:10):** Phase 26 (TSC-419), Linear's "Work on issue" opening Ensemblr, is built on branch `psoldunov/linear-work-on-issue-script` (Workspace `cherubini`): daemon, CLI, app, Settings row, guide. `just check` (macOS) and `just linux-check` pass on 7eacdf4d. Council: three rounds; Claude Opus 5.5 approved (6, 9, 9), GPT-6.2-Sol 6, 7, 8 with two declined nits left (X9 held update lost if a full app queue disconnects; X10 `--socket` to another daemon launches the default app). Left: the by-hand test in Linear on macOS and Linux, then a PR.

This file is the source of truth for where the work stands. Read it first after any interruption or context compaction. Update it after every step: rewrite the "Resume here" line, change the phase's status line, and add a log entry.

## How the orchestrator works

- Each phase: read its plan in `/tmp/tsc312/plans/phase-NN.md` (all 18 exist). A step-0 Coder lays down frozen contracts in the worktree and writes `/tmp/tsc312/plans/phase-NN-contracts.md`; then Builders work in plain copies (`git archive <commit> | tar -x -C /tmp/tsc312/pN-<part>`, no git: a hook forbids git writes outside the worktree) with a shared brief in `/tmp/tsc312/briefs/`, and deliver `diff -ruN -x target -x Cargo.lock` patches plus notes in `/tmp/tsc312/patches/pN/`. The orchestrator applies them in the contract's order (`patch -p1`), regenerates `Cargo.lock` (`cargo update -w`), commits each part with its own message plus the Ensemblr trailer, then runs the gates.
- Heavy commands only through `ensemblr_run_queued`; queue commands in a copy use `nix develop <worktree> -c bash -c 'cd /tmp/... && ...'`. Copies build only their own crates (disk). Verification: `nix develop -c env NEXTEST_RETRIES=1 just check`, `just mac-check`, from phase 5 on `just bench` (quiet machine) and `just bench-soak`.
- Known Concierge load flakes: TSC-331 (fixed, a0308395), TSC-332 (encryption test; a diagnostics test can hang: find it with `ps` and kill the stuck test process so the retry runs).
- A hook blocks recursive force deletes in the shell; delete scratch through the queue with `rm -r`.

## Current phase

Final integration and signoff for phase 18. Linux and Mac soak reruns are user-QA work in TSC-334 and TSC-335.

## Linear ids

Account `044c32db-d73c-417f-8778-e19ec9921199`. States: In Progress `ed1d6c53-5335-4b10-a0de-35d0a23e7959`, In Review `d29c30f6-4934-4213-8b44-2cb848788354`. Never Done.

| Issue | id |
| --- | --- |
| TSC-312 (parent) | `11a79471-54cc-4547-8634-e8d395c3a387` |
| TSC-313 | `fbf586c9-dc25-44b1-8ef2-b5c7b10a84d1` |
| TSC-314 | `0b5dc66e-3ec9-47e9-aaa1-ce856fd19f70` |
| TSC-315 | `64b60c11-289d-4747-aa35-f26616770dce` |
| TSC-316 | `f37c97d9-7c6d-4735-baa9-502bce88918f` |
| TSC-317 | `71f093be-334f-4439-8b93-d73e499264b1` |
| TSC-318 | `ac249477-551f-4079-aa88-8bfee4fbe088` |
| TSC-319 | `24ae18d6-9d45-4f04-83ae-01852b33465d` |
| TSC-320 | `c0dad44b-53ae-4e23-8ddd-747c2e0f1188` |
| TSC-321 | `4d5e4141-9522-4a91-8910-bea8206d8dfe` |
| TSC-322 | `ffeed963-70e1-4f8d-95b6-fefb141099a4` |
| TSC-323 | `b6e23751-e699-493f-b017-af9b93b1698c` |
| TSC-324 | `9347def3-3ab3-49da-ae21-043ffd3deb3f` |
| TSC-325 | `ee05df05-3b17-4d91-8f5c-0a09d97764a1` |
| TSC-326 | `1acf26d1-c39e-43a7-85ec-4d08b10df123` |
| TSC-327 | `9e477e7d-ace2-427c-992a-de69fb640b1f` |
| TSC-328 | `b2826c22-bfc0-453a-8c14-743eb7de9f98` |
| TSC-329 | `91c23559-5ee3-4ca0-a804-80cc3c914879` |
| TSC-330 | `3d48ad3a-5bb4-4590-80be-9811245cf96c` |
| TSC-408 | `621676c1-3392-44cd-8632-74ef5138ccf8` |

## Phases

Status is one of: Todo, In progress, Blocked, In Review. Done is the user's call alone.

| # | Phase | Linear | Status | Note |
| --- | --- | --- | --- | --- |
| 1 | Monorepo layout and the crate guardrail | TSC-313 | In Review | 19 crates moved; boundary check in `just check` and `just ci` |
| 2 | Shared crates: ensemblr-base and the renames | TSC-314 | In Review | `ensemblr-base`, `ensemblr-ui`, six crates renamed |
| 3 | A shared event log for both apps | TSC-315 | In Review | `ensemblr-event`, `ensemblr-log`; Concierge bytes unchanged; ADR 0117 |
| 4 | Ensemblr daemon: Projects, Workspaces and settings.toml | TSC-316 | In Review | daemon, protocol, client, CLI; CLI end to end on a temp clone |
| 5 | Fake harness and the 50-agent benchmark | TSC-317 | In Review | p99 2.1 ms, CPU 4.5%, RSS 33 MB, soak +0.1%; ADR 0118 |
| 6 | Agent sessions on Claude Code, Codex and Pi | TSC-318 | In Review | Claude Code and Codex live-tested; Pi blocked by its account |
| 7 | App shell, sidebar and board | TSC-319 | In Review | app budgets met (frame p99 3.8 ms); no Mac GUI capture |
| 8 | Timeline and composer | TSC-320 | In Review | 10k transcript first paint 25 ms; app RSS 323 MB of 400 |
| 9 | Terminals and run scripts | TSC-321 | In Review | terminals and run scripts in the dock; terminal p99 0.6 ms; soak green with 10, 11, 15 |
| 10 | Review, diff and pull requests | TSC-322 | In Review | review surface, diffs, PRs through `gh`; diff open 36 ms, scroll p99 5.5 ms; app jemalloc ADR 0120 |
| 11 | Plan Mode, AFK, checkpoints and attachments | TSC-323 | In Review | one gate in `ensemblr-policy` (ADR 0121), Plan Mode, AFK, checkpoints p99 20.1 ms, compute queue |
| 12 | Control layer | TSC-324 | In Review | `ensemblr-control`, 59 ops, ADR 0122; control p99 0.1 ms |
| 13 | Concierge Bridge | TSC-325 | In Review | 160-image set and final shared gates green; final Concierge delivery p99 27 ms, 50/50 delivered |
| 14 | Linear, GitHub issues and Infisical | TSC-326 | In Review | 240-image set, final shared gates and release-tree benchmark green |
| 15 | Settings, onboarding and the command palette | TSC-327 | In Review | config writer, Settings, setup wizard, palette (key p99 3.8 ms), Open in |
| 16 | Workspaces sync between Machines | TSC-328 | In Review | integration, two clean benches and 0.22 s loopback green; future Linux soak in TSC-334 |
| 17 | Linux packaging and cutover | TSC-329 | In Review | final-tree Nix package, Home Manager check, cutover tests and isolated package smoke green |
| 18 | macOS | TSC-330 | In progress | arm64/x64 packaging, normal bench and focused Mac snapshots green; final Mac gate running; future soaks and full visual QA in TSC-335 and TSC-336 |
| 19 | Environments and the Fleet | TSC-408 | In Review | PR #185; ADRs 0189 to 0195; macOS check green; Linux check and bench on the Mac mini open |
| 21 | Child worktrees inside a Workspace | TSC-411 | In Review | PR #212; ADR 0205, 0206; five council rounds; `just check` green on macOS (9310 tests); daemon bench budgets pass; app bench, `just signoff` result and Linux check open |
| 20 | Install and Sign-in from the Setup wizard | TSC-409 | In Review | PR #192, built 2026-11-17 with Concierge's phase 22 (TSC-410); macOS check green but for 3 daemon timing tests that fail under the suite's load and pass alone; Linux check, `just bench`, the live recipes and the pass on a fresh Mac account open |
| 22 | Harness activity, background work and the goal | TSC-412 | In review | ADR 0210; built, council loop at round 4, `just check`, `just bench` and the PR to follow |
| 23 | Harness errors, native screens with a way out | TSC-413 | In Review | ADR 0211; built (Codex non-UI, Claude UI); council code 5 rounds, design 4; macOS gates green; merged at the user's request once CI passes |
| 25 | The apps update themselves, and Ensemblr 0.2 updates into Ensemblr | TSC-407 | In Review | ADR 0218–0224. Built and reviewed. The Linux and macOS signoffs, the PR and the draft release are next. Folds in TSC-333. |
| 27 | The forge seam, and pull request status without the wait | to be created | Todo | ADR 0239–0241; work package 1, alone |
| 28 | GitLab, at parity with GitHub | to be created | Todo | ADR 0242; work packages 2–5 in parallel after 27 |
| 29 | The Tracker seam, and the Issues view | PS-422 | In Review | ADR 0253, 0255; built: Linear runs on `TrackerAccounts`, the Linear view is the Issues view with an account filter; protocol 79 |
| 30 | Kaneo, at parity with Linear | PS-423 | In Review | ADR 0253–0255; built: `ensemblr-kaneo`, the seam's Kaneo side, six agent tools, Setup, wizard, Issues, Board, composer; live check passed; code council two rounds; protocol 79, `EVENT_FORMAT` 4, migration 25; hands-on test and signoffs open |
| 31 | Project automations and the `automation` Origin | PS-424 | In Progress | ADR 0250, 0251 (and 0252 for part 3); W1 writes the docs, the declaration and the Origin, W2 part 3, W3 the engine and CLI |
| 32 | A Fleet shares its accounts and Secret rows | PS-427 | In progress | ADR 0259; all four parts and the review fixes are committed. Left: the Linear probe, which the user runs before the merge, and the check by hand with three Machines |
| 33 | Issue pickup and the automations Machine | PS-430 | In progress | ADR 0275, 0276; all parts and the fixes of review round 1 are merged on `psoldunov/issue-pickup`; `just doctor` and `just ci` pass. Left: `just check`, both signoffs, the gaps the phase file lists, the live run on a scratch repository and the run with two Machines |
| 34 | The built-in factory | PS-433 | In Review | ADR 0284, 0285; built and approved by the council at `465e115ea`; `just check` green on macOS and Linux; the signoffs and the manual test list are open |
| 35 | GitHub and GitLab issues in the Issues view | PS-514 | In Review | ADR 0314; contract, daemon, New Workspace, app, view, scenes, design pass and guide built; `just linux-check` passed; the live check, `just bench`, `just check` on macOS and the signoffs (in another Workspace, after the merge) are open |
| 36 | One memory for every Harness and Machine | PS-519 | In Review | ADR 0318; built and approved by the council; open: two real Machines, both real apps together, `just check` and the signoffs |

## Blockers

Anything that stopped a phase: what blocked it, what was tried, and which phase work moved on to instead.

- 2026-10-24 03:40 · The root disk filled (target/ at 441 GB plus scratch copies), failing every build. Freed with `cargo clean` and by deleting finished scratch copies; builders now build only their own crates in copies. Resolved.
- Resolved 2026-10-26 · Phase 14: Linear's OAuth needed a registered app. The user chose to reuse Ensemblr 0.2's: a public PKCE client with no secret (0.2's guide 10), client id `0206138b2824f086f7e5ec80288a7501`. The user added `http://127.0.0.1:41783/callback` through `:41787/callback` to its callback URLs, next to 0.2's own. The saved `/var/tmp/tsc312-state/patches/w6/s0-14.patch` now sets that id as `Endpoints::production().client_id`, and phase 14's contract says so at its top. The new app keeps its own five ports, so both apps can sign in while both are installed. Still to check at phase 14's live test: that signing in from the new app doesn't sign 0.2 out of the same organization.
- 2026-10-24 17:00 · Phase 6: Pi's live smoke test fails because this machine's Pi uses an OpenAI provider through a ChatGPT account, which refuses every model. Pi's fixture tests pass. Needs a working provider in `ENSEMBLR_LIVE_PI_MODEL` (the user's call). Open.
- 2026-10-27 · Phase 18: Developer ID signing works with the local certificate, but notarization cannot run because the Infisical session has expired and no `notarytool` keychain profile is available. Apple credentials are required. Open.
- 2026-10-27 · Phase 18: the available Mac is Apple silicon. The x64 package starts under Rosetta and passes its smoke, but Intel-native execution and performance need Intel hardware. Open for QA.
- Resolved 2026-10-24 12:40 (jemalloc in one arena, ADR 0118): phase 5's `just bench-soak` missed `soak_rss_growth`: 9.7% against ≤5% (RSS 36.7 → 39.8 MB over 30 minutes). heaptrack shows a flat live heap, so it is glibc's allocator keeping freed memory; `MALLOC_ARENA_MAX=2` halved it but it still rose. Being fixed with a modern allocator for the daemon (ADR 0118). Meanwhile phases 6 and 7's contracts are drafted in a plain copy, as the parts that don't need the fix.
- TSC-331: `concierge-cli`'s account test failed some full `just check` runs on master and here. It was a daemon bug (a stale "needs Recovery key" problem after unlock), fixed in a0308395. Resolved.

## Follow-ups

Found while planning or building, to fix in a later phase. Remove a line when its fix lands.

- `gate_p99` (0.0 ms) times only the gate function, not the daemon's dequeue-to-answer. Phase 12 should time a guarded call end to end through `/invoke`.
- A managed lock doesn't reach the gate's policy settings or the terminal settings yet; both read the raw config. Phase 12 or 17.
- The palette can't open a file by path yet; it shows All files. Phase 16 or later UI work.
- Headroom is thin: app RSS 366 MB of 400 with phase 15's 10,000-file fixture, and one run's worst frame was 16.6 ms of 16.7. Watch both in phases 12 and 16.
- Launch the packaged app on the Mac and record the manual menu, notification, traffic-light, full-screen and Stage Manager checks. Phase 18.
- Run the Linux benchmark soak during user QA. TSC-334.
- Run future macOS benchmark soaks during user QA, including Intel-native QA when hardware is available. TSC-335.
- Run the full Mac snapshot matrix and manual visual checks during user QA. TSC-336.
- Phase 21, deferred from its council review (`.context/p21/review/` in the phase's Workspace):
  - A cut that crashed halfway leaves its name taken (`DestinationExists`). It needs a pending-cut record.
  - Merge back, discard and archive hold their locks through the slow folder delete. Measure with the bench, then rename to a trash folder and delete outside the lock.
  - A writer admitted just before a child's teardown (a terminal start, a queued job) can still write after its last snapshot. It needs an "ending" child state checked where writers are admitted.
  - Merge back says the child is gone even when teardown kept its folder.
- Child worktrees, left on 2026-12-20 (ADR 0248): Go to File searches the root even while All files shows a child; it needs a file index per child. A child's pictures and mirrored Markdown images resolve against the root when the daemon is remote.
- Child worktrees, council round 3 (2026-12-20): the cut's `.context` copy filter compares case-sensitively, so on a case-insensitive APFS volume a copy pattern matching `.Context/` adds files to the root's `.context/` through the link. It never overwrites one.
- Phase 21, left by its Builders: a child's Changes and its All files refresh on turns and root ref moves, not on a hand edit in the child. The child header's five actions have no overflow menu at the narrowest Agents width. `getSessionBrief` has no worktree block. The `design-taste-frontend` pass was replaced by the GPUI Kit design guides, because the skill builds web pages.

## Log

Newest first. One entry per meaningful step: the date and time, the phase, what changed, the commit hash, and the result of `just check` and, from phase 5 on, `just bench`.

- 2026-12-30 · PS-522 · the benchmark of 0.3.6 on the M1 Pro: the long transcript opens, `daemon_cpu_load` went from 97 % to 21 and 27 %, and 24 of 28 budgets pass in two runs at `096b16d1` ([bench/ps-522.md](bench/ps-522.md)). MacFlurry is the reference machine (ADR 0322). The four misses left are frame times and single keys of the app. Three rounds of review by another model, with their fixes. Full checks: see the pull request.
- 2026-12-27 · Phase 33 (PS-430) · on `psoldunov/pickup-handover-and-archive`: a pickup's Session that stops working without failing brings the Project's other blocks forward, and a pickup's Workspace, for one issue or a batch, is archived once a run of its block finds none of its issues marked (ADR 0283). On macOS the daemon's affected modules (784 tests), core, protocol, control and CLI (1059), the app's pickup, automation and catalogue tests (130), Clippy for the five changed crates, `cargo fmt --check` and `just doctor` passed. `just ci` passes, with an exception in `deny.toml` for RUSTSEC-2026-0724 (`zbus` 5.19.0). `just check`, the signoffs, `just bench` and a live check are not run.
- 2026-12-27 · Phase 33 (PS-430) · on `psoldunov/batch-pickup`: a pickup block with `batch = true` hands all its ready issues to one Session (ADR 0281). The targeted tests of the crates it changes pass. `just check`, the signoffs, `just bench` and a live run are not recorded for this branch.

- 2026-12-27 · Phase 33 (PS-430) · on `psoldunov/ensemblr-removed-machine`: a pickup's repository is approved with it and a name that matches nothing is said (ADR 0280), and a Machine a Fleet member turns away starts no automation (ADR 0279). Four review rounds by two models; round 4 approved at 7d79e148b. The live checks with a scratch repository and with two Machines, a removed one included, passed at d8dd5cc30. They found that `automation machine show` didn't name who turned the Machine away, fixed in eb96b5085. The Settings walk with screenshots is open. `just check`, the signoffs and `just bench` are not recorded for this branch.

- 2026-12-26 · Phase 33 (PS-430) · issue pickup, the automations Machine, their panes and records are merged on `psoldunov/issue-pickup` (reviewed at 3e3f18cf1). Review round 1 by two models ruled 66 findings to fix, 9 of them blockers. Builders ran the tests of the crates they changed. `just check` has not passed: the Linux gate failed on eight blocking rust-doctor diagnostics. Neither signoff, `just bench` nor the live checks were run.

- 2026-12-21 · Phase 32 (PS-427) · wrote ADR 0259, `phase-32-fleet-accounts-and-secret-rows.md`, the glossary's Fleet, account and Secret row entries and eight assumptions. Nothing is built and no check was run.
- 2026-12-21 · Phases 29 and 30 · built on `psoldunov/kaneo-integration-plan`: the seam and the Issues view, then `ensemblr-oauth`, `ensemblr-kaneo`, the daemon's Kaneo side, agent tools and the app. The live check against `kaneo.almostalways.dev` passed (read-only). Gates were nextest per changed crate, clippy and fmt; the code council ran two rounds and its round 2 blockers were fixed without a third review. `just signoff`, `just linux-signoff` and the hands-on test are open.
- 2026-12-20 20:30 · Phase 21 (TSC-411), amended · council review of PR #264, three rounds, Claude `opus` and Codex `gpt-6.1-sol` (8 and 7, then 9 and 9, then 9 and 9 out of 10): a child's picture draws on a shared disk, a cut never copies into the root's `.context/`, `IgnoredPaths` keeps no worktree, body comments moved into doc comments (dfc06b54); the `.context` copy test now fails without its filter (9066f32a).
- 2026-12-20 17:45 · Phase 21 (TSC-411), amended · All files and Changes share one worktree picker, protocol 77 (aa5ddcf4, ADR 0248); a child's `.context` is a link to the root's (30633ea7, ADR 0249); review fixes (0329ffff, 4e36dcf0). `just linux-check` green on BigTasty (11145 tests). `just check` on BigMac: every gate green, 11015 of 11016 tests, the one failure `fleet::tests::silent_sockets_from_one_address_leave_the_handshake_slots_to_the_others` passes alone (a load flake, Fleet code untouched). Scenes `files-worktree-picker` and `changes-worktree-picker` rendered. `just bench` not run.

- 2026-12-20 · Phase 31 (PS-424) · W3: built the engine (interval-only, 30 s tick, catch-up, clock-back, one run per Project), the automation checkout, the store migration (schema 24), the compute queue's `JobOwner`, the run's environment, token and mark, the Project redactor, the `Request::Automation` family, `ensemblr automation …`, `ensemblr workspace create --linear`, the app's automations section and `SessionSummary.started_by_automation`. Security rules 1 to 6 and the end-to-end test named in the phase file have tests. `PROTOCOL_VERSION` stays 78. Not run: `just check`, `just signoff`.

- 2026-12-20 · Phase 31 (PS-424) · wrote ADR 0250 (Project automations) and ADR 0251 (the `automation` Origin), `phase-31-project-automations.md`, the glossary's Automation, Automation run and Automation checkout, and the `[automations.*]` section of the skill's `settings-toml.md`. ADR 0252 (`messageConcierge` without a Concierge) is another builder's. No code yet; not committed, no `just check` run. Protocol goes 76 to 77 with the Origin.
- 2026-12-20 · PS-425 · wrote ADR 0256: a Concierge Task's `send_follow_up` makes it the reply target of the target's Session tree, with a steering brief when the Task changes; tests in `bridge/started.rs` and `tests/concierge_bridge.rs`.

- 2026-12-11 · Phases 27 and 28 (plan) · mapped the GitHub integration file by file and `glab`'s equivalents; wrote phase 27 (forge seam, the login shell's forge variables, faster pull request status) and phase 28 (GitLab through `glab`), ADRs 0239 to 0242, the glossary's Forges section and the user's decisions in `ASSUMPTIONS.md`; docs only, no build run

- 2026-11-29 05:45 · Phase 24 (TSC-414) · second layout pass (a7a7cd24): seven layout fixes and eleven shortened strings, English renders byte-identical; council rounds 3 to 5 fixed (5fa47c45, 2fdbe089, 40302d2d, 6f2654e9). `just check` green on macOS at 40302d2d (9,694 tests). Not run: a Linux build, `just bench`, `just mac-signoff`.
- 2026-11-29 03:30 · Phase 24 (TSC-414) · built: `ensemblr-lang` (languages, Fluent catalogues, the catalogue test and checker), both apps' Language settings applied live, ~5,100 messages per language in eleven languages, translations by Claude Sonnet 5.5 and GPT-6.2-Sol each reviewed by the other provider (GPT-6.2-Astra, Claude Opus 5.5), Linux UI font from the desktop with Inter behind it, snapshot runs per language and a first layout pass, council rounds 1 and 2 (6/10 and 6/10, then 8/10 and 7/10) fixed.
- 2026-11-28 17:30 · Phase 23 (TSC-413) · built: P0 contract (e85bc409), drivers, daemon and fake Harness by GPT-6.2-Sol, app by Claude Sonnet 5.5; four fix stages after council rounds 1 to 4; Concierge keeps a Codex Task's settled failure on EOF. Gates green on macOS at 85cd05a6; full test run at the pull request. Follow-ups: Restart Agent on a Session with no running Harness, a start problem's prompt, the scheduled-send time during the reset margin, Codex Connector errors at the next Init.
- 2026-11-28 07:40 · Phase 23 (TSC-413) · four audits (Claude Code 63 states, Codex 98, Pi 44, Ensemblr's own surfaces), plan file `phase-23-harness-errors.md`, ADR 0211, README row, Linear sub-issue In Progress. The user chose: New Session starts with the failed prompt only, Not responding after 3 minutes, Continue at reset by AFK and by a row switch, one Harness warning notice per source and name per turn.
- 2026-11-27 23:10 · Phase 22 (TSC-412) · built (a0989cf0, d42a4c1b, c407987e, 4e3b1015, 4e41abdf) and reviewed by the council, four rounds (b205705c, 820c98da, 9417d276, aaf33b5d, d9c1de64, 8002a93f). Docs updated: Revision 1 (no Claude goal state), what review added, ADR 0210 addendum, assumptions. Two `master` failures fixed at the user's request: the bench fixture's `environments` and the vendored shader's `stage`. `just check` and `just bench` not yet run.
- 2026-11-27 18:50 · Phase 22 (TSC-412) · plan file `phase-22-harness-activity.md`, ADR 0210, README row, assumptions, Linear sub-issue In Progress. No code yet; not committed.
- 2026-11-24 07:00 · Phase 21 (TSC-411) · council review, five rounds, Claude `opus` and Codex `gpt-6.2-sol` (1258a390, a0ad2ea0, e66d6a1b, 7d0a5585); rust-doctor limits (4e777f03); `url` 2.5.9 for RUSTSEC-2026-0592 (7e70440b); `just check` green on BigMac, 9310 tests, 2 flaky on retry; daemon bench passes every budget, the app half didn't draw with the display off (`bench/phase-21.md`); PR #212 opened, `just ci (Linux)` passes.
- 2026-11-23 23:30 · Phase 21 (TSC-411) · docs and ADR 0205, 0206 (2f233720); contracts (951aa4f2); daemon worktrees (d3c5cd1f); sessions, control and gate (448ddf0d); app (a76856dc); gaps closed (c39dd6d3); bench children (6856d8b4); Dock labels (0c78dd75, fb81992d). Each part's crate tests and clippy green; full `just check` and `just bench` not yet run. Also the Keychain limit that made Linear tools time out (61406624). Council review loop running.

- 2026-11-15 19:20 · Phase 19 (TSC-408) · review: 8 HIGH and 3 MEDIUM findings fixed with tests (5a05ec28, protocol 31); `just check` green, 8388 tests, no flaky; `just signoff` posted `just check (macOS)`; bench: daemon budgets pass, six app budgets miss on this M1 Pro and on master here (ada273e2); PR #185 opened.
- 2026-11-15 15:40 · Phase 19 (TSC-408) · part C done (79deb1ca), part D done (883c081b, 2ee4d34a, b2552c28, b3ee804a, e0fd1ee8, 9d283142, afefee63), rust-doctor cleanup (ca83af4f), `just check` green: 8373 tests, no flaky. Design pass (00a8c10d). Bench: daemon budgets pass; 9 app budgets miss, under diagnosis.
- 2026-11-15 09:10 · Phase 19 (TSC-408) · part C built except C3 (a732b6b3, dbf14de3, 114eaf52); `ensemblr-fleet` (883c081b, 43 tests, deny passes, no new duplicates); bench gains a second Environment (d4ec023b). The stop test's budget was 10 s for a stop that waits out two 5 s busy timeouts by design (6833a791).
- 2026-11-15 06:30 · Phase 19 (TSC-408) · part B built and committed: daemon (44eb9e68), SSH route and headless (7419b193), across Environments (95c79990, 87470ebc), the app (9feaf100), rust-doctor fixes (cdcb1700). Full suite 8140/8141 (stop test under load). Disk ran out twice; pruned 57 GB of stale workspace build artifacts.
- 2026-11-14 20:50 · Phase 19 (TSC-408) · B0, the contract for several Environments (2b0ded9d): protocol 28, `EnvironmentId`, the `Dial` seam, ADR 0193; store tests moved out of store.rs for rust-doctor (5a7b1457). `just check` green on 2b0ded9d, 7998 tests, one flaky stop test passed on retry. Removed the detached check worktree (65 GB) for disk.
- 2026-11-14 21:00 · Phase 19 (TSC-408) · part A: Ensemblr left the Sync server; daemon and core (881ff9e4), app, CLI and bench (6838632a), protocol 27, client and docs (5053b2e0). No Ensemblr crate names ensemblr-sync, -server or -crypto. Two gate fixes: a fake key rust-doctor read as a credential (7bcf5f52) and the CLI end-to-end test on a detached checkout (22c9fbae). `just check` on ce5542de had stopped on that test; rerun on 22c9fbae pending.
- 2026-11-14 19:10 · Phase 19 (TSC-408) · design docs committed (8fe0ea60); review fixes for #183 and #184 committed apart from the phase (16cb3667, eb6bbe33, 68f9dfd2, dfb2d79e, 5569a4cf), each with a test seen red first; finding 8 documented in ADR 0188 rather than fixed (waiting for the shell needs a hook in ensemblr-terminal), finding 2 documented in ADR 0187 rather than keeping `.context/` out of reach; step 0 decided: ADR 0192 (Noise IK, `snow`, ports 7362/7363) and the system's ssh (00702a14). `just check` on the fixes running.
- 2026-11-14 17:54 · Phase 19 (TSC-408) · planned with the user: Ensemblr leaves the Sync server, a Workspace lives on one Environment, and an app reaches Environments over SSH or the Fleet's connection. ADRs 0189 to 0191, the glossary's Machine, Environment, Fleet and Move, the phase file and its issue are written. No code yet, and no commit; `just check` not run.

- 2026-10-27 12:35 · Final integration (TSC-312) · Linux `just check`, all-system flake evaluation, the Ensemblr Nix package, Home Manager check, redirected package smoke and `just server-test` pass on `37066f2`; the final benchmark passes all 28 budgets. Phase 13, 14, 16 and 17 moved to In Review. TSC-334 and TSC-335 own future Linux and macOS soaks during user QA. On the Mac, a new main-thread snapshot runner fixes AppKit startup from `just ui-snapshots`; its focused render passes twice. TSC-336 owns the full matrix and manual visual checks during user QA. Final Mac gates remain.
- 2026-10-27 08:40 · Final review (TSC-312) · fixed all five findings in build identity, Linear asset publication, Infisical request/write ordering and GitHub remote parsing. Focused regressions and daemon all-target Clippy pass; code and security re-reviews approve the result. Phase 18's Keychain, IOPM assertion, Open-in and native-menu tests also pass. Commits `08a0bca` and `ea2de7f`; final clean platform gates remain.
- 2026-10-27 08:20 · Phases 13 and 14 (TSC-325, TSC-326) · both phases are integrated. Two isolated Linux benchmarks passed all 28 shared budgets. Phase 14 rendered 240 deterministic images twice; Phase 13's corrected fixture rendered 160 twice in 565.43 seconds. Final `--concierge` and release-tree benchmark runs remain.
- 2026-10-27 06:30 · Phases 17 and 18 (TSC-329, TSC-330) · the staged baseline passed all-system flake evaluation, `nix build .#ensemblr`, the Home Manager check and a redirected-state package smoke. arm64 and x64 Mac artifacts passed bundle, signature, DMG, ZIP and isolated startup checks; x64 started under Rosetta in 9.332 seconds. Final-tree reruns, manual Mac QA and notarization remain. AppImage is deferred to TSC-333.
- 2026-10-27 05:30 · Phase 16 (TSC-328) · two clean benchmarks passed all 28 budgets and the 1,000-file loopback move took 0.22 seconds. The corrected 30-minute soak is still pending; the two earlier clean soaks missed RSS growth at 5.61% and 5.09% against 5%.
- 2026-10-26 19:00 · Pause (TSC-312) · the user asked to wrap up for weekly usage. Stopped the phase 16 integrator and the six wave-6 Builders; saved plans, briefs, patches and the Builders' partial diffs to `/var/tmp/tsc312-state/`. Phase 12 to In Review (check 9798b9d6 with 16 on top, mac-check e8a53123, bench e14344d8). Phase 16: Linux check and server-test green, Mac check fails 2 tests.
- 2026-10-26 18:20 · Phase 16 (TSC-328) · parts A, B, C (4409f7a5, 085c24ee, 60155598), integration d38e2f74 (imported Sessions continue their seq, Collaborator blobs survive a restart, lease on the real engine, `sync_e2e` on), bench fix b2900b6c; `just check` green (6475 tests), `just server-test` green.
- 2026-10-26 17:40 · Wave 6 (TSC-325, TSC-326) · step 0s for 13 and 14 pre-merged in a copy on e14344d8 while 16 integrates (ADRs 0124/0125, Ensemblr protocol 7, Concierge protocol 44, `LOCAL_V11`; gates 195fae31: rust-doctor 0, 5128 tests); six Builders started.
- 2026-10-26 16:50 · Phase 12 (TSC-324) · parts B, A, C (7c9c7891, 9423fea9, 8c116f3e), integration 396289b3, bench e14344d8: every budget, control p99 0.1 ms, daemon CPU 11.4%.
- 2026-10-26 14:20 · Wave 5 (TSC-324, TSC-328) · step 0s merged: 770fc9a5 (12: `ensemblr-control`, the 59-op table, lineage), 1a73cb4a (16: Sync server, client and crypto moved with `git mv` to `crates/ensemblr-{server,sync,crypto}`, Apache-2.0, binary still `concierge-server`), afa9fe3d (protocol 6, `LOCAL_V9`/`LOCAL_V10`, ADRs 0122/0123, rust-doctor fixes); `just check` (6223 tests), `just mac-check`, `just server-test` green. Six Builders started.
- 2026-10-26 10:40 · Phases 9, 10, 15, 11 · combined `just bench-soak` (job cea09cbf, table in 910de79a) passed every budget: daemon RSS +1.9%, app −11.3%, `daemon_ready_loaded` 18.9 ms, hidden-terminal CPU 0.0%, all 192 cold diff opens painted. All four to In Review.
- 2026-10-26 09:00 · Soak fix (TSC-321, TSC-322) · daemon start reads one row per Session instead of grouping the whole timeline (da8e0273): 2,055 ms → 40 ms cold on a 248 MB store; the bench's diff-open timeout says where the open stood (5c7973ad). The stall in the earlier soak was the machine under other jobs.
- 2026-10-26 09:00 · Phase 11 (TSC-323) · pre-merged copy applied on top of 15: step 0, A, C, B, fix (5fdb917d…318871a8), integration fd1130d9, taste 1d1237c3; ADR 0121, protocol 5, `LOCAL_V8`; `just check` green (c012f92b, one retry: `ensemblr-terminal` pty process group), `just mac-check` green, `just bench` twice green (07f6a4dc).
- 2026-10-26 07:30 · Phase 15 (TSC-327) · pre-merged copy applied: A, B, C, fix (12e56d9f…a817ae81), macOS and scene filter 15640a45, taste 1998d904, bench caret fix 92c9015c; `just check` green (7e167fed), `just mac-check` green after a clippy fix, `just bench` green (b1e6359f).
- 2026-10-26 01:50 · Phases 9 and 10 (TSC-321, TSC-322) · integrated together: parts and integrations 71549cec…2fe9eb53, fixes through 8f762fc0 (app jemalloc, ADR 0120: 1,160 → 331 MB under the bench); `just check`, `just mac-check`, `just bench` twice green (e5392d00).
- 2026-10-25 13:40 · Phase 8 (TSC-320) · timeline data path, rows and cards, composer and chat tabs, attachment store, `@` file index; integration fde07ede fixed a composer leak and a renderer cycle; `just check` green, 5522 tests (ea9a6b79); `just mac-check` green, 5293 (e1270a46); 712 snapshots; bench: frame p99 7.1 ms, input 13.7 ms, composer input 12.5 ms, first paint 25 ms, app RSS 323 MB (`bench/phase-08.md`); commits ca20c154..a3fa4dd4
- 2026-10-25 07:20 · Wave 3 · the session hit its usage limit around 00:00 and eleven of the twelve builders stopped mid-work (phase 9 part B had finished). Resumed after the user pressed Continue; each builder carries on from its saved state in its copy.
- 2026-10-24 23:30 · Wave 3 (TSC-320, TSC-321, TSC-322, TSC-327) · four step-0 contracts in copies, merged into one tree with protocol v4 and an app-only `code-grammars` feature so Concierge's Markdown doesn't change; `just check` and `just mac-check` green; commits e4872374..b7a48f4a; twelve builders started
- 2026-10-24 19:20 · Phase 7 (TSC-319) · parts B (sidebar, Board with ranks, command table, strings), A (title band for both chromes, Ensemblr look, main window regions, landing, History), C (`crates/ensemblr-desktop`: tray, login, single instance; quit flow; app bench) and integration 2c57efca + 1e3ee0ca; `just check` green, 5337 tests (3417bdab); `just mac-check` green, 5109 (3f22c178); 272 deterministic snapshots in `/tmp/tsc312/snapshots/phase-07/`; bench: frame p99 3.8 ms, max 5.1 ms, input p99 9.4 ms, switch 9.2 ms, cold start 136 ms, app CPU 24.7%, RSS 141 MB, `bench/phase-07.md`
- 2026-10-24 17:10 · Phase 6 (TSC-318) · parts A (driver mechanisms; Claude Code, Codex and Pi started by the daemon, Harness picked from the model id), B (session manager, permission modes per Workspace, follow-ups, resume, branch, CLI `session`/`harness`/`model`), C (normalizer for every Harness, timeline paging, throttled summaries); integration ffa2f200 plus fixes for the daemon lock on macOS, live-test waits and Claude branching after a restart; `just check` green, 5203 tests (059300b7); `just mac-check` green, 4987 (75f1d652); bench: p99 2.1 ms, CPU 4.4%, RSS 37.3 MB (+4 MB, the drivers now linked), `bench/phase-06.md`; live: Claude Code and Codex pass, Pi blocked
- 2026-10-24 14:30 · Phases 6–7 (TSC-318, TSC-319) · joint step 0: protocol v3, Session records, driver mechanism stubs, `ensemblr-app` and `crates/ensemblr-desktop` skeletons, `ensemblr-ui` chrome and snapshot harness, design language in `docs/plan/ensemblr/design-language.md`, ADR 0119; rust-doctor fix moved the shared tokio `Io` into new `crates/ensemblr-runtime` and Concierge onto `ensemblr_ui::chrome` (bc40bb28); `just check` green, 5049 tests (cafd8d33); `just mac-check` green, 4833 tests (9f910f55); commits 6cd47782, bc40bb28. Six builders started in copies at 6cd47782.
- 2026-10-24 13:00 · Phase 5 (TSC-317) · fake Harness player and scripts (A), the daemon's Sessions with batched timeline writes and 8 ms coalesced feeds (B), `ensemblr-bench` with `just bench`, `bench-soak`, `bench-profile` and the slow-mode gate test (C); fixes: e2e test ordering (e8522e43), shutdown with a held-up store (be29b0a4), jemalloc in one arena (70fb0c57, ADR 0118); `just bench`: ready 31 ms, p99 2.1 ms, CPU 4.5%, RSS 33 MB, idle 0%; soak +0.1%; `just check` green, 5038 tests, no retries (ed7c50e0); `just mac-check` green, 4822 tests (6a842b75); summary in `bench/phase-05.md`
- 2026-10-24 06:10 · Phase 5 (TSC-317) · step 0: fake Harness script format and parser, latency stamps, metrics counters, the local `timeline` table with batched writes, `fake/<script>` model ids, protocol version 2, `hub::FRAME` = 8 ms; `just check` green, 4931 tests (35cb71fd); commit dc4ffb7e. Side fixes: TSC-331 daemon bug (a0308395); a name given at create now names the folder and a cut branch (132b4206)
- 2026-10-24 05:20 · Phase 4 (TSC-316) · parts A (core: branch rules, naming, settings.toml and config.json readers and writers, places, folds), D (one watcher, incremental change stats, coalesced hub), C (Projects, Workspace create/copy/setup/rename/archive/restore/delete over local tables and the log), B (socket server with lock, client with auto-start, `ensemblr` CLI, systemd unit) and the integration; CLI end to end on a temp clone; `just check` green but for TSC-331 (5423787a, 4910/4911); `just mac-check` green, 4725 tests (f7de4d05); commits e88e8d41..d501b4e0
- 2026-10-24 03:10 · Phase 4 (TSC-316) · step 0: five crates scaffolded under `apps/ensemblr/crates/` with frozen contracts (core and protocol types, daemon seams), gix 0.90.0 and toml_edit 0.25.16 pinned, schemas and settings fixtures copied; `just check` green (c4c3f245); commit 2fe207a0
- 2026-10-24 02:20 · Phase 3 (TSC-315) · `crates/ensemblr-event` (EventId, Hlc, blobs, Subject, `Recorded<P>`, codec framework) and `crates/ensemblr-log` (SQLite log: app migrations, append, idempotent ingest with conflict refusal, subject reads, high-water marks, subscribe); Concierge rebuilt on them with 99+10 byte fixtures, a master-written `main.db` and master wire goldens unchanged; bench: 100k appends in 6.58 s (batches of 100) and 1.13 s (batches of 1,000), one subject of 2,000 read in 1.92 ms; fixed `just server-test` (broken on master since #90); `just check` green with one retry (14d8ebe8), `just server-test` green (e11d9cc9), `just mac-check` green, 4478 tests (75e936e1); commits d8ba7055..d7fed3f2
- 2026-10-24 00:30 · Phase 2 (TSC-314) · `crates/ensemblr-base` (22 names out of `concierge-core`, re-exported; compile test of all 107 public names), six crates moved and renamed to `crates/ensemblr-{harness,claude,codex,pi,sandbox,dictation}`, `crates/ensemblr-ui` (theme, fonts, icons, window frame and blur, markdown, generic parts, headless snapshot helper); escape tests with `CONCIERGE_REQUIRE_SANDBOX=1` 245 passed; `just package` same binaries; snapshots: no unexplained pixel difference; `just check` green, 4631 tests (f8757f18); `just mac-check` green, 4445 tests (fc140af5); commits 720e0726..af83cb31
- 2026-10-23 23:12 · Phase 1 (TSC-313) · moved every Concierge crate to `apps/concierge/crates/`, marked licenses, added `scripts/check-crate-boundaries.sh` and its test, rewrote AGENTS.md; bumped tokio past RUSTSEC-2026-0386 (master fails cargo-deny on it); `just check` green (job 75eab7ab), `just package` green (823c9b8f), `just mac-check` green (3e7853f9); snapshots: same 288 files and sizes, pixel diffs only where two renders of one commit also differ; commits 41539df8..fd0a4852
- 2026-10-23 21:47 · Plan (TSC-312) · committed the plan, its ADRs renumbered to 0102–0116 after master's 0097–0101 (see ASSUMPTIONS.md); TSC-312 and TSC-313 moved to In Progress; commit d52f753c

<!-- Example:
- 2026-10-24 03:10 · Phase 2 (TSC-314) · moved the harness drivers into crates/ensemblr-{harness,claude,codex,pi}; `just check` green; commit abc1234
-->

## UI QA follow-up: title mark, About and composer clearance (2026-11-12)

The shared title band now shows the e on every screen. About opens its own
Settings pane using Concierge’s composition and Ensemblr’s metadata; the
version-only dialog and General’s duplicate version section are removed
(ADR 0166, TSC-327). The chat timeline’s viewport reserves the composer’s
height plus the shared 4 px gap, matching Concierge (TSC-320).

Formatting and source review cover this follow-up. The user requested skipping
heavy compilation/tests, so runtime tests, snapshots, benchmarks and signoff
remain unverified. Linear is disconnected; its issues were not updated.

The final message also keeps Concierge’s 12 px trailing padding, replacing
Ensemblr’s former 24 px. Together with the 4 px viewport clearance this matches
the reference both while scrolling and at the end of the conversation.
- 2026-12-21 · Phase 32 (PS-427) · built part 4, the app: the shared line, the waiting Linear account, the Fleet-wide disconnect and delete questions, the "Only on this Machine" switch, the removal dialog's list, no Fleet-shared sign-ins in "Copy Sign-in to…", and the first-sync notice. The changed crates' tests and `just doctor` pass; `just check`, the signoffs and Linux were not run.
- 2026-12-21 · Phase 32 (PS-427) · five rounds of review by two models, with their fixes; nothing above a nit is open, and ADR 0259 states one known limit of the repair rule. The Linear probe and the check by hand with three Machines are still open.
- 2026-12-27 · Phase 34 (PS-433) · the factory's text is adapted to stand alone inside Ensemblr (ADR 0284). The council reviewed it in three rounds with two models, and both approved `465e115ea`. `just check` passes on macOS (12507 tests) and `just linux-check` on BigTasty (12638 tests) with the fixes those runs needed. The signoffs and the manual test list are open.
- 2026-12-28 · PS-401 · built: the live Pi tests' default model is written once, in `ensemblr_pi::live_test_model`, for both apps. `just test-live-pi` and the full check were not run.
- 2026-12-28 · PS-399 · built: a fling through the timeline no longer renders every row in view on each frame. In a test window, a fling of 60 wheel events through real answers moves the drawn rows in 28 of its 104 frames; most of the others still paint them again, because gpui-base asks for a whole refresh when new selectable text joins the window (`docs/gpui.md`). `just bench` and `just bench-soak` on the Linux desktop are still open; the full check was not run.
- 2026-12-28 · PS-415 · built: the session, queue, update, sandbox and Plan Mode fixes (ADR 0293, 0294), and a lost reply no longer sends a message twice. Plan Mode was run live once each on Claude Code and Codex; live Pi and Linux are still open. The full check was not run.
- 2026-12-28 · PS-439 · built: the cutover from Ensemblr 0.2 and its old forms are gone (ADR 0295). The update from an installed 0.3.x is still open, to be checked on the release draft; the full check was not run.
- 2026-12-28 · PS-489, 496 to 506, 508 to 512 · built in one pull request: the Bridge's saved messages, outcomes and confirmations (ADR 0301 to 0312), sandbox, Move, factory and skill fixes, and both guides. The by-hand checks with both apps together, the live tracker writes on scratch issues and Linux are still open; the full check was not run.
- 2026-12-29 · Phase 35 (PS-514) · built so far: the contract (protocol 103), the daemon's listing, search, detail, editing and pictures, New Workspace from an assigned forge issue, and the app's model and state (ADR 0314). The view, the ways in, the snapshot scenes and the guide are in progress. The live check of writes on private repositories, `just bench`, `just check` and the signoffs are open.
- 2026-12-29 · Phase 35 (PS-514) · built: the view, the ways in, the snapshot scenes, the design pass and the guide pages, after four rounds of review. `just check` passed on Linux through `just linux-check` on `aeb67bf88` (13,515 of 13,515 tests, clippy, rust-doctor and the other gates). The live check on private repositories, `just bench`, `just check` on macOS and the signoffs are open; the signoffs run in another Workspace after the merge.
- 2026-12-29 · PS-515, 516, 517 · built in one pull request: an Automations page for each repository and one under You (ADR 0315), a Machine for a single repository beside the default (ADR 0316), and every repository's state, earlier runs, notices and pickup marks (ADR 0317). `PROTOCOL_VERSION` is 104. A check by hand with two real Machines is still open. Full checks: see the pull request.
