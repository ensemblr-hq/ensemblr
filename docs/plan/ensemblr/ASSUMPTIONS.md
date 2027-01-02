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

### 2027-01-02 · A wake is noticed within seconds (ADR 0334)

- **Phase:** 19 (TSC-408). No issue; the user reported it.
- **Decision:** chosen without the user:
  - After a wake a connection to another Machine has 3 seconds to send a byte, and Concierge's push socket 5.
  - Two questions have to be answered after a wake before the 15 and 25 seconds come back, and more than 32 KiB written without an answer counts as an upload still on its way.
  - A sleep under 5 seconds counts as no sleep.
  - The open Workspace waits 30 seconds for its Machine, up from 10.
  - `ssh`'s shared master stays open when silence ends a connection, although a dial through a dead one hangs for up to about 45 seconds.
- **Why:** 3 seconds keeps a wake to about 4 seconds of a dead connection. Closing the master could ask for a password again while the login still worked.
- **How to undo:** `PULSE` in `ensemblr-client/src/connection.rs`, `WOKEN_LIMIT` in `ensemblr-sync/src/client/push.rs`, `SLEEP` in `ensemblr-host/src/awake.rs`, `AWAY_WAIT` in `ensemblr-app/src/state/app/away.rs`. Minutes.
- **ADR:** 0334.

### 2027-01-02 · Needs you opens the terminal that waits

- **Phase:** none; asked for directly, on phase 9's dock and phase 12's focus requests.
- **Decision:** the user asked that the terminal opens when Needs you is about a `sudo` password or input in a terminal. The rest was decided without them:
  - The dock opens on the script that waits for a password when the user selects its Workspace, by any route, and when the prompt appears in the Workspace on screen. Closed while that prompt waits, it stays closed until the user selects the Workspace again, Jump to Needs You included. A prompt or a terminal in a detail kept from an earlier visit opens nothing until the daemon says it again.
  - A prompt that appears doesn't take the dock from a Shell on screen. Coming to the Workspace does. The password field still never takes the keyboard by itself.
  - Of the root's Setup and a Child worktree's, the Setup tab shows the one that waits for a password. While two scripts wait, the dock stays on the first until it is answered.
  - An agent's `focus_dock_tab` for a Workspace that isn't on screen is kept, one for each Workspace, and its terminal shows when the user goes there, if it still exists. A script that waits for a password there shows instead, and the request is spent. Before, the app dropped it (2026-11-11, focus requests). The user still isn't moved.
  - A Shell at a password prompt still doesn't make its Workspace Needs you: the detector reads only the cursor line, so a file with a `password:` line open in an editor would set it off.
- **Why:** Needs you led to a chat with the dock closed, so the prompt had to be looked for. An agent that needs `sudo` runs it in a Shell and asks for that Shell to be brought forward, which was lost whenever the user was in another Workspace.
- **How to undo:** `show_waiting` and `show_asked` in `ensemblr-app`'s `state/dock.rs`, and the `DockTab` lines in `ui/control/focus.rs`. Minutes.
- **ADR:** none.

### 2026-12-31 · A Machine that went to sleep, and its open Workspace (PS-527)

- **Phase:** 19 (TSC-408), PS-527.
- **Decision:** chosen without the user:
  - A connection to another Machine counts as gone after 40 seconds in which nothing arrived: 15 before the client asks for `Status`, 25 for any answer, counted from when the question has left the app. The issue only says "soon"; triage read that as 45 seconds, what `ssh` is set to.
  - The open Workspace closes 30 seconds after that (10 until 2027-01-02, ADR 0334). No notice says why: the Environments popover shows which Machines are away.
  - The Workspace doesn't open by itself when its Machine is back.
  - The chat tabs hold still while the Machine is away. Before, a Workspace with a New chat tab jumped to it.
  - A Workspace on this computer never closes this way.
- **Why:** a sleeping Machine closes no connection, and nothing on the Fleet's route checked. The wait keeps a short network drop or a daemon restart from closing a Workspace someone is reading.
- **How to undo:** `PULSE` in `ensemblr-client/src/connection.rs` for the first; `state/app/away.rs` in `ensemblr-app` and its three `watch_away` calls for the rest. Minutes.
- **ADR:** 0323.

### 2026-12-30 · The M1 Pro benchmark: what is read when a turn ends, and a closed dock's marks (PS-522)

- **Phase:** none, PS-522.
- **Decision:** the user chose MacFlurry as the reference machine (ADR 0322) and approved the closed dock's still marks. Chosen without them:
  - When a turn ends, only the Child worktree its Session ran in is read again. Before, every child of the Workspace was. A root agent that edits a child by hand no longer refreshes that child's row when its turn ends; the next merge, discard, ref move or turn in that child does.
  - The count of changed files beside a child is read with file times compared to the nanosecond, where git compares seconds. A file written in the second its index was written in, but before it, counts as unchanged without being read. The count is only shown; whatever deletes, merges, discards or keeps by a status reads it with git's own care.
  - The refreshes of one Workspace's children take turns, and so do the counts of its uncommitted files, so that the last answer is the last one read.
  - The Checks tab's count of uncommitted files doesn't wait in the Workspace's review turn (ADR 0274), because it keeps nothing. It still takes one of the daemon's four slots.
  - The bench opens the tab of a Session whose turn runs before its steps, and gives a closed dock 250 ms before it counts terminal frames.
- **Why:** the first two together took the daemon's CPU under the bench's load from 45 % to 16 % on Whopper, and the uncommitted count held up an open diff. The scenario has 20 children on a repository of 11,000 files, and a checkout ends in the second its index is written in, so every turn's end read and hashed every file of three worktrees. The count diffs every uncommitted file on each change of the worktree, and a diff opened meanwhile waited for it. Without the bench's change, its streaming steps had the long, idle transcript on screen.
- **How to undo:** `workspaces/children/watch.rs`'s `turn_ended` (call `refresh_soon` instead), `git/read.rs`'s `open_to_show` and `review/changes.rs`'s `out_of_turn` in `ensemblr-daemon`; `app/bench/transcript.rs`'s `show_streaming` and `app/bench/dock.rs`'s `SETTLE` in `ensemblr-app`. Minutes each.
- **ADR:** 0322 for the machine; none for the rest.

### 2026-12-30 · Plans from a Claude Code Session (PS-520)

- **Decision:** chosen without the user:
  - The check that matches a memory write to a call the gate passed now covers `exit_plan_mode` too, in one place.
  - It covers Claude Code only. Codex and Pi don't tell the daemon which calls come from a native sub-agent.
  - A script the root runs itself can't submit a plan by posting it, because the daemon can't tell that post from a sub-agent's.
- **Why:** the issue asked for the same check as PS-519's and left its reach open.
- **How to undo:** the `exit_plan_mode` arms in `ensemblr-daemon/src/control/dispatch.rs`; small.
- **ADR:** 0321.

### 2026-12-30 · Shared memory: the daemon (PS-519)

- **Phase:** 36, PS-519.
- **Decision:** chosen without the user:
  - A Concierge Task leaves a review no Task started alone only while Shared memory is on. With it off, ADR 0256's adoption is unchanged.
  - The index and the reminder are joined to the turn's preamble in the daemon, not as `BriefFacts` blocks in `ensemblr-policy`.
  - The reminder asks the control registry what the process may save, so a Session started while the control server is down gets the index and no reminder.
  - Recall without arguments lists all repositories first.
  - A note's text is indented two spaces under its line in `<ensemblr-memory>`, so it can't read as a heading or another note.
- **Why:** the design leaves these open, or they keep existing behaviour.
- **How to undo:** `ensemblr-daemon/src/memory.rs`, `memory/`, `control/ops/conversation/spawn.rs` and `ensemblr-base/src/memory.rs`; small.
- **ADR:** 0318.

### 2026-12-30 · Shared memory: what the import reads, and how it guesses (PS-519)

- **Phase:** 36, PS-519.
- **Decision:**
  - A file without a `type` is `project`; without a `name` it takes the file's name; without a `description`, the first line of its text.
  - The 16,384-byte limit is applied to the whole file, front matter included. A file over it, a link, a file that isn't UTF-8 and one with no text are skipped and counted.
  - `CLAUDE_CONFIG_DIR` is the login shell's, which is what Claude Code's Sessions get. When it is set, `~/.claude` isn't read.
  - A walk that would list more than 1,000 folders for one name matches nothing.
  - A launch waits only until an import was ever stored.
  - `Config::import_memories` is off in `Config::new`, so no test reads the real `~/.claude`; the daemon binary turns it on unless Harnesses are off or faked.
- **Why:** the design leaves these open.
- **How to undo:** `ensemblr-daemon/src/memory/import.rs`; small.
- **ADR:** 0318.

### 2026-12-30 · Shared memory: unsorted notes and a first `origin` (PS-519)

- **Phase:** 36, PS-519.
- **Decision:**
  - A Project's rows move to its new `origin` in place and keep their ids. They never crossed the Fleet.
  - The move runs wherever a place is resolved. Until a Session does that, the app still lists them under the Project.
  - A move that fails is logged and tried again the next time; the caller still gets the repository.
  - An unsorted memory is answered with `place: "unsorted"` and `folder`. A clone without `origin` may file one under its Project.
- **Why:** the design leaves these open.
- **How to undo:** `ensemblr-daemon/src/memory.rs`; small.
- **ADR:** 0318.

### 2026-12-30 · Shared memory: the pages (PS-519)

- **Phase:** 36, PS-519.
- **Decision:**
  - A memory added in Settings is named by the first 64 characters of its summary, with the type Feedback.
  - A row's menu has Edit and Delete; the memory dialog has no Delete.
  - Nothing new tells the user that joining a Fleet shares memories.
- **Why:** the screen has no Name or Type field; the other panes delete from the row's menu; there is no Join dialog to put the words in.
- **How to undo:** `ensemblr-app/src/model/memory.rs` (`name_from`), `ui/settings/memory.rs` (`menu`), or the Fleet messages in eleven languages.
- **ADR:** 0318.

### 2026-12-26 · Issue pickup follows the picked Issue links

- **Phase:** 33, PS-430.
- **Decision:** chosen without the user, when the two features were merged:
  - A pickup takes its Linear and Kaneo issues from the Issue links in effect, so a pick in Settings counts in place of the file there too. Turning the pickup on approves the pick, and it runs only while that pick is in effect.
  - An empty pick, or one that can't be read, starts nothing.
  - `[linear] projects` narrows `teams` for the Backlog and New Workspace too, and alone it takes those projects' issues from any team.
- **Why:** a pick wins over the file everywhere else, and two rules for the same question would show one set of issues and start agents on another. A merge reviews the file, but nothing reviews a pick, so the approval does.
- **Known limit:** a pick starts from the file in the clone, and pickup without a pick reads the file on the Base branch. When the clone is behind, the first pick starts from the older list, which the pane shows.
- **How to undo:** `find` in `src/integrations/trackers/ready.rs` of `apps/ensemblr/crates/ensemblr-daemon/` would read the verified settings alone again; an hour, plus the wording in the pane and the guide.
- **Decided after the review of the merge:** the approval holds the picks, so nothing waits for the Fleet's picks and no run compares links. A pick that is changed back leaves the pickup off. A file list with a mistake in it can't be the start of a pick, for Kaneo as for Linear. An idle Session holds a move of the automations Machine while its issue still carries its own block's marker, and so does an issue that no connected account can tell of. Pickups that a development build turned on before this have to be turned on again.
- **ADR:** 0275, 0278.

### 2026-12-26 · Issue pickup: small choices in finding and starting

- **Phase:** 33, PS-430.
- **Decision:** chosen without the user:
  - Blocks of one Project with different `max_active` each compare their own number with the Project's total.
  - An empty `linear.projects` narrows nothing.
  - A ready marker that names a completed, canceled or final status finds nothing, because only open issues are read.
  - A pass that finds nothing is recorded as a run.
  - A Workspace that arrived by a Move blocks its issue for every block here. A Workspace whose Session never started counts again for the other blocks once its run's report is pruned.
  - The Base branch, the branch prefix and the copied files come from the user's checkout, as for any Workspace.
  - GitLab's label filter is taken to be case-sensitive, which nobody has tried against a server. The finder asks for the labels first, so it is right either way.
- **Why:** the brief settles the behaviour and leaves these edges open. Where one could start an agent too many, the choice is the one that starts none.
- **How to undo:** the pickup module in `apps/ensemblr/crates/ensemblr-daemon/src/automation/` and the finders in `src/integrations/`; hours each.
- **ADR:** 0275.

### 2026-12-26 · The automations Machine: which way it leans when it can't tell

- **Phase:** 33, PS-430.
- **Decision:** chosen without the user:
  - Nobody can be deselected. "No selection" exists before the first one and after the selected Machine was removed. Turning automations off is the way to stop them all.
  - A Machine whose Fleet key can't be read fires nothing until the key loads, so in a Fleet the first tick after a start can come 30 seconds late.
  - The app greys a Machine it can't reach in the picker, since it can't show what would run there. The CLI can still select it.
- **Why:** each trades a late run for the promise that two Machines never run at once.
- **How to undo:** `may_fire` and `select` in `ensemblr-core`, and the picker in the app; small, but a change to `may_fire` needs ADR 0276's argument checked again.
- **ADR:** 0278.

### 2026-12-26 · Settings and the CLI for issue pickup

- **Phase:** 33, PS-430.
- **Decision:** chosen without the user:
  - The pane shows the switches, the state and the runs of the Machine that would run the automation, so it reads the same from every Machine. Another member shows its limit and no switch; what is on there shows, ticked, in the dialog that selects it.
  - A Machine that is off has a row only when it is selected or stopping, since the app doesn't know what the others hold.
  - Command automations stay without Add, Edit and Remove, and a pickup can't be renamed there: a new name is another automation with its own approval.
  - "It won't come back" is offered only while the app can't reach that Machine.
  - An Environment reached only over SSH gets a standing alert in place of a question at each switch.
  - Settings shows the latest run only. The CLI's `--run` reads an older one.
  - The file's keys have no CLI writer.
  - The marker picker never says that a tracker lacks a name while its list is unread or was cut off.
- **Why:** the brief asks for every value in Settings and leaves the layout open. A switch on a Machine that starts nothing would look as if it worked.
- **How to undo:** the app's model of the Machine rows and the pickup pane, and `ensemblr-cli/src/automation.rs`; a day for the first point, hours for the others.
- **ADR:** 0275, 0276.

### 2026-12-26 · Agents that fail at once don't pause a pickup

- **Phase:** 33, PS-430.
- **Decision:** chosen without the user: a failed Session frees its place and nothing pauses the block, as the brief has it. A run fails before it creates anything when the daemon already knows that the Harness is missing or signed out.
- **Why:** a pause after several failures needs a state, a counter and a way out of it, and the brief rules out retries and names no such state.
- **How to undo:** add a count of failures in a row to the run's end and turn the block off at a threshold; about a day with its words in eleven languages.
- **ADR:** 0275.

### 2026-12-26 · Continue refuses a merge into another repository

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: Continue answers "not merged" when the remote no longer names the repository the pull request merged into, also when that changes while it fetches the base.
- **Why:** it could move the branch onto another repository's base and leave the Workspace's commits behind.
- **How to undo:** the second check in `apps/ensemblr/crates/ensemblr-daemon/src/workspaces/successor.rs`; minutes.
- **ADR:** 0272, 0156.

### 2026-12-26 · Prompts take the pull request from the last refresh only

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: prompts, the compare link and Mark ready no longer fall back to the pull request in the log. In a Workspace never refreshed on this Machine, the agent looks the pull request up by branch.
- **Why:** the log could bring back a pull request the last refresh had rejected.
- **How to undo:** the commit "fix: decide locally whose a stored pull request is"; an hour.
- **ADR:** 0272.

### 2026-12-25 · A pull request whose repository can't be verified is stored and shown nowhere

- **Phase:** codebase revamp; corrected 2026-12-26.
- **Decision:** chosen without the user: a refresh stores the repository it verified beside the pull request. From then on this Machine decides alone, from that record and the git configuration, whether the pull request may be shown or acted on, so no view waits for `gh`. Checks, the sidebar's pill and number, the review's threads, Add all to chat and the action prompts all follow that one answer. While the remote names another repository, they show nothing of the stored pull request, and a refresh is scheduled. The sidebar follows a switched remote with Checks closed too. If the lookup itself failed, Checks says so and since when, and keeps its Refresh button. For an SSH alias, only a change to a remote's name, its `gh-resolved` mark or the addresses it fetches from and pushes to hides the pull request. Comments, fetch refspecs, the order of sections and credentials don't.
- **Why:** after a remote changed, Checks hid the old pull request while the sidebar and the review still showed it as this Workspace's. Asking `gh` each time lost the merged mark of an alias or a renamed repository after a restart offline, and could hold a comment for 45 seconds.
- **Known limits:** after the update, a stored pull request of an SSH alias or a renamed repository stays hidden until its first refresh, because the earlier version didn't record what it had verified. Threads it stored are read again before they show, on every kind of address. When a remote's change hides a pull request that `gh` still confirms, it takes about two minutes to come back unless you press Refresh.
- **How to undo:** `Stored::current` in `apps/ensemblr/crates/ensemblr-daemon/src/review/forge/store.rs` is the test, `RemoteKey` in `src/git/remote.rs` what it compares; an hour. The extra field in the store is ignored without them.
- **ADR:** 0272.

### 2026-12-25 · A daemon its service manager didn't bring up reads as unreachable

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: the no-daemon screen says "Can't reach the Ensemblr daemon." with the service manager's own reason, instead of asking whether Ensemblr is installed. When systemd won't start the unit, the reason also names what the daemon last refused to start over.
- **Why:** the unit is installed and may even be running, so the old hint was wrong.
- **Known limits:** the last refusal can be older than what holds the unit back now, so it comes second and is named as the last one.
- **How to undo:** `DaemonDown::Service` in `apps/ensemblr/crates/ensemblr-app/src/model/daemon_down.rs` and `Unit::start` in `apps/ensemblr/crates/ensemblr-client/src/start.rs`.
- **ADR:** 0193.

### 2026-12-25 · Enter no longer does anything destructive by itself

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: in both apps, a question with a red button opens with Cancel focused, so Enter cancels and Tab then Enter goes ahead. Trusting an SSH host key and restoring a checkpoint's files work the same way. About 25 dialogs change. A titled dialog with no button stays open on Enter and closes on Escape.
- **Why:** each dialog wired Enter for itself. In one it deleted a Workspace for good, in the next it did nothing, and a held key could delete work.
- **How to undo:** `enter` in `crates/ensemblr-ui/src/dialog/opening.rs` and the tests that hold it; an hour.
- **ADR:** 0266.

### 2026-12-25 · Dialogs look and close a little differently

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: forms with Cancel lose the ×. Buttons sit below the scrolling body. Some moved question texts are 13 px where they were 14 px. A click outside now leaves Concierge's three larger delete dialogs. The command palette and Go to File open a tenth of the way down the window, as Create from… does. The Issues picker's Create button loses its ↵ mark, its Cancel reads Close while the repository is cloned, and its status line moves above the list. Concierge's delete and clean-up dialogs that list files use the 28 px buttons.
- **Why:** one module now draws every footer and every way out, so the dialogs that drew their own follow it.
- **Known limits:** a fast double click on the update notice's Restart can close the question it opens, because the second click lands outside it. Add Environment's Connect button shows no spinner while it dials.
- **How to undo:** `crates/ensemblr-ui/src/dialog/opening.rs` for the shared parts, the view itself for the rest.
- **ADR:** 0266.

### 2026-12-25 · A dialog can be left while it works, and a failed preview stays

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: Restore and Merge can be closed while they run, and a refusal that arrives afterwards is a notification. A merge or discard preview that fails stays in the dialog with Try again.
- **Why:** those dialogs were locked only so that a late answer couldn't close a different one. The dialog module now closes only its own.
- **How to undo:** `apps/ensemblr/crates/ensemblr-app/src/ui/review/dialogs.rs`, `dialogs/discard.rs` and `ui/agent/files/dialog.rs`; a few hours.
- **ADR:** 0266.

### 2026-12-25 · A cancelled Kaneo browser wait isn't an error

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: the app treats the daemon's permission-denied reply to a browser wait as expected only once that browser opening has been left. A refusal while it is still open shows as an error.
- **Why:** the daemon answers a cancelled callback and a refused one the same way.
- **How to undo:** the Kaneo connect task in `apps/ensemblr/crates/ensemblr-app`; an hour.
- **ADR:** none.

### 2026-12-25 · Updates count a prompt still being recorded

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: an update counts a prompt that is still recording at its deadline as running work before it checks the approval, and a Bridge hint waits when that work isn't approved. Once the installed copies are exchanged, neither daemon takes new work, even if verification fails. Claude Code repeats an early Stop when the turn starts, unless a newer message or a Result has cleared it.
- **Why:** the updater must not interrupt a prompt before it is recorded or accept a message in a daemon about to exit, and the Harness driver owns the timing of its interrupt.
- **How to undo:** the admission and Session contracts in the updater, the Harness drivers and both daemons; about a day.
- **ADR:** 0269.

### 2026-12-25 · Live subscriptions keep their reconnect behaviour

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: after a reconnect both apps show one gap and then replace the opening state before later changes. A deleted Workspace ends its route at once, and another read asks the daemon, which can say it no longer exists. A pinned update watch fails back to its desktop supervisor and doesn't move to another daemon connection, and update commands are never retried on their own.
- **Why:** moving both clients onto one subscription implementation was not meant to change what the screen does.
- **How to undo:** the shared subscription code in `crates/ensemblr-socket` and both clients.
- **ADR:** 0267.

### 2026-12-25 · Every single-choice dropdown opens the same way

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: in both apps a picker with nothing to offer, or a locked one, is off with a grey caret; picking the current choice writes nothing; a refused choice shows why and can't be picked. Several dropdowns now draw their rows at the composer menu's width with their own check mark, the worktree and Settings Project pickers show the shared caret, and only a Repository pane ticks a Project.
- **Why:** each trigger decided for itself whether to open and whether a pick writes.
- **Known limits:** the caret takes room in the review tabs' strip, so at the narrowest window a long Child worktree name is cut earlier. Compact pick names are cut past 180 px.
- **How to undo:** `crates/ensemblr-ui/src/settings_parts/choices/picker.rs` and its callers.
- **ADR:** none.

### 2026-12-25 · Editing an Environment keeps what is on screen

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: saving an edit to an Environment that is still the same Environment keeps its rows, its open Workspace and its Ready state until the new connection answers, and the Workspace then follows the new route. For those seconds requests still go over the old one. Removing an Environment no longer dials the ones listed after it again.
- **Why:** an edit blanked the rows and closed the Workspace although the Machine was the same, and the dialog saves only after a probe has reached the new route.
- **How to undo:** `apps/ensemblr/crates/ensemblr-app/src/state/environments/change.rs`; a few hours.
- **ADR:** none.

### 2026-12-25 · A forge issue is matched by the forge's own id

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: a GitHub or GitLab issue is matched by its forge's id, and by its page while either side has none. A Workspace's source now carries the id, which raised the protocol version, so every Machine of a Fleet needs the update. The Backlog cache gains a `forge_id` column when the store opens. It is no migration, so the history schema stays at 26 and the updater can still roll back to 0.3.4.
- **Why:** an ssh `origin`, a daemon restart or a repository rename put an issue back in the Backlog while its Workspace was live. A migration for one column of replaceable cached rows would have cost the release its rollback.
- **Known limits:** a Workspace made earlier has no id, so a dismissed issue still returns once after a rename. A developer database that ran the removed migration 27 is refused as newer; `PRAGMA user_version = 26` fixes it.
- **How to undo:** the commits "a forge issue is the same issue after a rename or a restart" and "keep the history schema at 26"; the column can stay unused. A few hours.
- **ADR:** 0271.

### 2026-12-25 · A pull request from another repository gets a branch of your own

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: a Workspace made from another repository's pull or merge request cuts its own branch at the request's head commit and pushes to the Project's repository. Your own fork and the Project's parent ask nothing; any other repository asks every time, about one commit, before anything is fetched. Only the app can answer, so agents, automations and `ensemblr workspace create --pr` are refused. While the branch has commits the base lacks, Resolve conflicts merges the base instead of rebasing, and the merge dialog starts on a merge commit.
- **Why:** the parent's `main` can't be adopted or pushed to, and rewriting its commits would leave the original request open with the same conflicts.
- **Known limits:** the Workspace doesn't follow a head that moves later. A head force-pushed away after you agreed fails with a git fetch error, and the fetch gives up after 60 s. GitHub marking the original request merged after a merge commit wasn't tried.
- **How to undo:** `apps/ensemblr/crates/ensemblr-daemon/src/workspaces/create/request_head.rs` holds the trust rule, and `Source::PullRequest.from` is what cuts a branch.
- **ADR:** 0272.

### 2026-12-25 · `gh` acts on the repository `origin` is on

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: every `gh` call Ensemblr makes names that repository with its host, a new clone of a fork gets it as `gh`'s default, and agents in a fork are told to pass `--repo`. With `show_upstream_issues` on, the Backlog reads the `upstream` remote before `gh`'s default. An alias or Enterprise remote is allowed when `gh` reports the same repository path, ignoring ASCII case. The configured address is read before `insteadOf`; when neither it nor its rewritten form names a forge, `gh`'s answer has to match the rewritten path. Running code from someone's repository takes a fresh login for that host, and a null repository or a subgroup under the login still asks.
- **Why:** `gh repo clone` of a fork makes the parent the default, so a bare `gh` listed and opened pull requests there. The rewritten address is the repository git talks to.
- **Known limits:** an existing clone of a fork keeps the parent as `gh`'s default, so a `gh` you type still goes there. If you set another default and keep an `upstream` remote, the Backlog lists `upstream`'s issues.
- **How to undo:** `repo_clone` in apps/ensemblr/crates/ensemblr-daemon/src/gh/cloning.rs`, `own_repository` in `forge/mod.rs`, and the order in `integrations/trackers/github.rs`.
- **ADR:** 0272.

### 2026-12-25 · Agents can't override the protection of carried history

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: the app's dialog and an explicit CLI method are user choices; an agent's merge, Concierge's included, goes through the same daemon guard. A bare CLI merge takes the safe method and reports it. A parent adopted locally keeps its commit ids without a made-up original request.
- **Why:** rewriting commits another request carries would leave it open with the same conflicts.
- **Known limits:** a clone with neither provenance nor the fetched refs can't infer that history, so keep the ids when unsure.
- **How to undo:** `apps/ensemblr/crates/ensemblr-daemon/src/workspaces/carried.rs` and the merge control handler.
- **ADR:** 0272.

### 2026-12-25 · A remote `gh` can't identify is asked again after a minute

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: a failed or mismatched `gh repo view` stands for 60 seconds for Checks, briefs and timers, and refuses forge actions. A request you make, Check again and a sign-in ask at once. A matching answer is kept while the address and the repository's git configuration are unchanged, so it works offline. The stored pull request is erased only when the forge is off or no address of the remote names a repository.
- **Why:** an offline start must neither lose the pull request nor run `gh` on every turn.
- **Known limits:** the time stamp of `.git/config` doesn't see a change to an included file, or to `gh`'s default when that lives elsewhere.
- **How to undo:** `ASK_AGAIN` in apps/ensemblr/crates/ensemblr-daemon/src/forge/lookup.rs`.
- **ADR:** 0272.

### 2026-12-25 · A remote on a host no forge knows reports `gh`'s failure

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: Create from… and the prompts say `gh` failed there. The Checks tab shows no forge, and the timer keeps retrying with backoff.
- **Why:** a failed read must not be taken as confirmed absence.
- **How to undo:** `repository_at` in apps/ensemblr/crates/ensemblr-daemon/src/gh.rs`.
- **ADR:** none.

### 2026-12-25 · Create from… tags have more room

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: the tag at the end of a row in Create from… and the Issues picker may be 260 px wide.
- **Why:** at 160 px `author · owner/name` cut off the repository, which you should read before agreeing to run its code.
- **Known limits:** long tags leave less room for long titles.
- **How to undo:** `max_w` in apps/ensemblr/crates/ensemblr-app/src/ui/create_from/rows.rs`.
- **ADR:** none.

### 2026-12-25 · A Folder change outlives the app that asked for it

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: a change to a Project's Folders (attach, detach, read only) is finished by Concierge's daemon even when the app that asked for it dies or falls too far behind, and a daemon that drops a slow client logs it.
- **Why:** the change could be stored while the running Claude was never told, so it kept write access to a Folder you had just made read only.
- **How to undo:** the commit "a Folder change outlives the connection that asked for it"; an hour.
- **ADR:** none.

### 2026-12-25 · A Child worktree's preview tab names the Child

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: a preview of a file or diff read in a Child worktree shows as "a.rs · parser", its tooltip "src/a.rs · parser". The dot and the Child's stored name are joined in code, outside the catalogue.
- **Why:** the same path open in the root and in a Child gave two identical tabs, and nothing in the label is a word to translate.
- **How to undo:** `preview_facts` in apps/ensemblr/crates/ensemblr-app/src/ui/chat/tabs.rs`.
- **ADR:** none.

### 2026-12-25 · Go to File and Open Diff act on the root

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: Go to File and a Checks thread's Open Diff act on the root whatever the worktree picker shows. Toggle Viewed does nothing for a file whose worktree the change list isn't showing. An absolute file outside a Child's folder opens the same tab from every chat.
- **Why:** both find their paths in the root, and a mark that isn't known can't be toggled.
- **How to undo:** `on_root_file` and `on_file_from` in apps/ensemblr/crates/ensemblr-app/src/ui/review/commands.rs`, and `worktree_for` in `ui/chat/attachment.rs`.
- **ADR:** none.

### 2026-12-25 · Pictures and files of a Child worktree are read in the Child

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: chat pictures of a Session in a Child resolve in that Child, on a remote Machine too, with the shared `.context/` reachable, and a file or diff tab is read in the worktree it was opened for. A merged or discarded Child's Session shows its local pictures as missing, never the root's file of the same name; its web pictures still show, its file tabs fail with "worktree not found", and its chat opens files in the root. A conflicted file picked in a Child opens as a diff. An agent's call to focus or open a view opens in the root. A Child's `.context/` link lists as a folder in All files and reads as inside the Workspace.
- **Why:** the picture or file a Session means is the one in its own worktree. The conflict view reads only the root, and a focus call names no Session.
- **Known limits:** a diff tab of a worktree the picker isn't on doesn't re-read until the picker returns.
- **How to undo:** the commit "fix: show a Child worktree's pictures on another Machine" (`ensemblr-daemon/src/media.rs` and `blobs.rs`, the app's `state/review/code_doc/`).
- **ADR:** none.

### 2026-12-25 · The checkpoint and cutover git time limits stay as they are

- **Phase:** test reliability.
- **Decision:** chosen without the user: a turn still goes ahead without a checkpoint after 2 s, and the cutover scan still gives a `git` command 5 s. Both are `Config` fields that only the tests raise.
- **Why:** on a machine at load 100 or more `git` overran both and about fifteen tests failed. A user's machine under that load drops checkpoints too, with a "checkpoint failed" notice, and changing that wasn't part of the work.
- **How to undo:** `checkpoint_limit` and `cutover_git_limit` in apps/ensemblr/crates/ensemblr-daemon/src/config.rs`.
- **ADR:** none.

### 2026-12-25 · A Session's answer to a plan reaches clients in one update

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: the Session's state and the plan's state arrive together.
- **Why:** a client could show the Session idle for one update while its plan still read as waiting, which failed `plans::approve_refine_hand_off` on Linux.
- **How to undo:** `SessionFeed::follow` in apps/ensemblr/crates/ensemblr-daemon/src/hub/sessions.rs`.
- **ADR:** none.

### 2026-12-25 · A multi-line script shows as its first command where there is one line

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: one-line places show the first line that is neither blank nor a `#` line, then `…`, with the whole script in the tooltip. The Repository's Scripts fields grow to eight lines; Enter saves and Shift+Enter breaks a line.
- **Why:** joining lines with `; ` can't always be pasted back (`then;` is a syntax error), and the single-line fields removed line breaks, so leaving the Setup field saved the script as one broken line.
- **Known limits:** the Scripts pane's "In effect" note prints the whole script, the Default script menu has no tooltip, and a script already saved joined stays joined.
- **How to undo:** `one_line` in `crates/ensemblr-ui/src/commands.rs` and `script_state` in apps/ensemblr/crates/ensemblr-app/src/ui/settings/repo/scripts.rs`.
- **ADR:** none.

### 2026-12-25 · A stopping daemon drops the tasks that hold its store

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: in both apps a task with no handle that still holds the daemon's state is cancelled at shutdown, after the time it already had to finish (1 s in Ensemblr, 10 s in Concierge). Ensemblr waits for its store to close until the end of its 10 s closing grace. The total shutdown budget is unchanged.
- **Why:** a task waiting on a Fleet member or a silent `claude`, or a store close stretched by a busy disk, kept the daemon's locks after shutdown had returned.
- **Known limits:** an installed daemon showed no symptom, since the kernel releases the locks when its process exits. A blocking call can't be cancelled and keeps the locks until it returns.
- **How to undo:** `crates/ensemblr-socket/src/tasks.rs`, `release_store` in `ensemblr-daemon/src/daemon.rs` and `shutdown` in `concierge-daemon/src/daemon.rs`.
- **ADR:** 0273.

### 2026-12-25 · The Changes list follows the git index and survives a watcher restart

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: Ensemblr watches each Workspace's git index, so `git add`, `git reset` and a resolved conflict update the list at once. On macOS, creating or archiving a Workspace works every other open one out again, because the file watcher restarts and hears nothing meanwhile. Concierge gives each watched Folder its own watcher.
- **Why:** the list stayed stale until the next edit, and a Folder's change could be lost so that its Run never started.
- **Known limits:** a `git status` that rewrites the index recomputes that Workspace. On Linux, Concierge takes one inotify instance per watched Folder.
- **How to undo:** `apps/ensemblr/crates/ensemblr-daemon/src/watch/` and `automation/watch.rs` in `concierge-daemon`.
- **ADR:** 0274.

### 2026-12-25 · On Linux, an installed user service is the only daemon a client starts

- **Phase:** codebase revamp.
- **Decision:** chosen without the user: when `ensemblr-daemon.service` is installed and nothing answers, the app, the CLI and `daemon pipe` start the service and wait for it. When it fails to start, the error names the unit and `journalctl`, and no other daemon is started.
- **Why:** `systemctl start` returns before the daemon listens, so a daemon started right after usually won the socket and ran without the unit's port range, log filter, PATH and restart, inside the `ssh` session.
- **Known limits:** a daemon already running outside the service stays until `ensemblr daemon stop`. A user service manager `systemctl` can't reach counts as no unit. A shell whose XDG directories differ from the service manager's gets a timeout.
- **How to undo:** `user_unit` in `apps/ensemblr/crates/ensemblr-client/src/start.rs`.
- **ADR:** 0193, 0196.

- **Date:** 2026-12-25
- **Phase:** none; Concierge's `AppState`, part of the codebase revamp (P8).
- **Decision:** Concierge asks "Save the changes to this Skill?" before Back, closing the window, Quit or a restart would drop text typed in Settings' Skill editor. Leaving either editor while its save is still on its way now waits for that save without asking. While a question is up, a second destination is ignored; before, it replaced the first. Ensemblr gets nothing: the change is to Concierge's own state.
- **Why:** The Skill text was lost without a word. A save already sent needs no second answer, and one question holding one destination is what keeps it from being answered for something else.
- **How to undo:** `apps/concierge/crates/concierge-app/src/state/app/leaving.rs` and the registration in `src/ui/settings/skills.rs`; a few hours.
- **ADR:** none.

### 2026-12-25 · What an agent is told when a control call is refused (phase 12)

- **Phase:** 12, the control layer (TSC-324).
- **Decision:** chosen without the user: a refusal that lasts (the op, or what it names, isn't the caller's) is told before one that passes (Plan Mode, AFK, the Permission mode), and a withheld op never answers with an argument error. A call that is out of reach no longer asks the user to confirm it first. The Concierge's `focusTab` now brings a linked Project's tab forward, where it always answered `invalid-args`. A caller's own `workspaceId` written with spaces or in upper case is accepted on a write.
- **Why:** told the mode first, an agent waits for the user to change it and is then refused for good. The Concierge holds `focusTab`, so refusing it for having no Workspace of its own was a bug.
- **How to undo:** the order is `policy::decide` in `apps/ensemblr/crates/ensemblr-control/src/policy.rs`, one function; `focus_tab` is in `apps/ensemblr/crates/ensemblr-daemon/src/control/ops/workspace/focus.rs`. An hour, and both golden tables to review.
- **ADR:** 0270.

### 2026-12-25 · One Questions card for both apps

- **Phase:** revamp after phase 19, TSC-312.
- **Decision:** chosen without the user: Ensemblr's chat shows the card Concierge shows (ADR 0129). Visible changes in Ensemblr: previews of an option now show beside or under the choices; a recommended option carries a "Recommended" tag; the footer shows one Enter hint instead of two, with every key behind the keyboard button; Tab steps between Questions; Enter on a focused button presses it instead of sending; ⌘↵ is listed; the approval card gets the accent edge. A half-made answer is still dropped when the chat tab changes.
- **Why:** two cards had drifted apart, and three keyboard faults (Tab never stepping in Ensemblr, Enter on Decline sending the answers, Enter in the note leaving the keyboard in a gone field) had to be fixed twice.
- **How to undo:** `crates/ensemblr-ui/src/question/`, `ensemblr-app/src/ui/chat/questions.rs` and `concierge-app/src/ui/question.rs`.
- **ADR:** 0129.

### 2026-12-25 · Concierge history measurement (P5)

- **Phase:** Codebase revamp, P5 (Concierge Task history).
- **Decision:** An arriving picture measures every opened tool row again, including rows outside the viewport. Fold presses update the history list without rebuilding the Outputs panel or watched file set.
- **Why:** Those changes affect row heights and opened state; the Task's file facts have not changed.
- **How to undo:** Change `apps/concierge/crates/concierge-app/src/ui/task_view/layout.rs` and `apps/concierge/crates/concierge-app/src/model/rows/history.rs`.
- **ADR:** None; ADR 0131 keeps each app's row layout separate.

### 2026-12-21 · One row per repository in the Project pickers (phase 19)

- **Phase:** 19, Environments and the Fleet.
- **Decision:** chosen without the user: the Settings nav's Project picker, the issue dialogs' repository lists and the default repository treat clones with one `origin` as one repository, as ADR 0189 says, and list it only while a connected Environment has it. A Repository pane has a computer picker beside its title when several connected Environments hold a clone, or when another computer's copy stands in for the one picked, so the title names where edits go. This replaces "the Repository panes keep reading the Environment that holds the Project's clone", with no picker, under "Settings edits another Environment's settings (2026-11-16)": the panes still read the Environment of the clone shown, and the picker chooses the clone.
- **Why:** the picker listed a repository once per Machine. Repository settings differ per Machine, so the other copies still need a way to be reached.
- **Known limits:** two clones on one Environment are one row and the computer picker can't tell them apart; the second is reached from one of its Workspaces with Open Repository Settings. A Project with no `origin` keeps one row per Environment.
- **How to undo:** `rows` and `project_of` in `ui/settings/nav.rs`, `copies` in `ui/settings/header.rs`, `repositories` in `ui/integrations/trackers.rs` and `connected_copy` in `state/app.rs`, all in `apps/ensemblr/crates/ensemblr-app/src/`.

### 2026-12-21 · A working account repairs one that needs reconnecting

- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: an account that is Reconnect required takes any version of the same name with another refresh token or key, whatever the revisions say, so a sign-in on a Machine that never got the refused one repairs the Fleet. The repair raises `renewal`, never a shared `revision`, so a disconnect still wins. An account whose secret is gone from the keyring takes another version ahead of its own only where one of the two was never shared.
- **Why:** a refused account isn't offered, so a member with a working one would raise its own to `revision` 1. The Fleet's higher `revision` would then keep the working one away from the other members until the user connected again on one of them.
- **How to undo:** `out_of_order`, in `apps/ensemblr/crates/ensemblr-daemon/src/fleet/items/take.rs`.
- **ADR:** 0259.

### 2026-12-21 · Linear's two tokens share one keyring entry

- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user, for every account and not only inside a Fleet: both tokens go into one entry as JSON. The two old entries are read until the next pair is written, about a day later, and are deleted then. An entry that can't be decoded counts as no tokens, so the account asks to be connected again.
- **Why:** with two entries, a stop or a refused write between them left half a pair, and every way to recover from that added a state of its own.
- **How to undo:** `pair` and `keep_pair` in `apps/ensemblr/crates/ensemblr-daemon/src/integrations/linear/tokens.rs`. Accounts moved by then need a read of the new entry.
- **ADR:** 0259.

### 2026-12-21 · How the app knows the first sync happened

- **Phase:** 32, Fleet accounts and Secret rows (PS-427), part 4.
- **Decision:** the daemon says `synced` in `FleetSharing` once an exchange has finished since it started. The app posts the notice when it first sees that, and writes `fleet-sharing-noticed` beside its saved Environments so it never posts again. With no window open it waits for the daemon's next update.
- **Why:** ADR 0259 asks for one notice after the first sync, and nothing told the app that a sync had happened. Being in a Fleet isn't enough, since no member may have answered yet. The app had no other place to remember it.
- **How to undo:** `announce_fleet_sharing` in `apps/ensemblr/crates/ensemblr-app/src/state/issues.rs` and `FleetSharing::synced`.
- **ADR:** 0259.

### 2026-12-21 · Which targets count as the same Fleet

- **Phase:** 32, Fleet accounts and Secret rows (PS-427), part 4.
- **Decision:** "Copy Sign-in to…" leaves out Linear, Kaneo and Infisical when the source and the target are both members in the Fleet list of the app's own Environment. Two Environments in a Fleet that this computer isn't part of are still offered them.
- **Why:** the app already holds that list. Asking both daemons for theirs would add two calls to the dialog for a case that only copies what is already there.
- **How to undo:** `same_fleet` in `apps/ensemblr/crates/ensemblr-app/src/state/environments/copy.rs`.
- **ADR:** 0259.

### 2026-12-21 · Linear accounts from before the client-id migration

- **Phase:** 32, Fleet accounts and Secret rows (PS-427), part 3.
- **Decision:** an account without a stored OAuth client id uses this Machine's configured id. Its first offer or successful refresh stores that id. Accounts received from another member always use the id sent with their tokens.
- **Why:** the old daemon refreshed with its configured id and recorded no other. There is no reliable way to recover an earlier configuration. If it changed, connecting once again repairs the Fleet.
- **How to undo:** the fallback in `apps/ensemblr/crates/ensemblr-daemon/src/integrations/linear/tokens.rs` and `apps/ensemblr/crates/ensemblr-daemon/src/fleet/items.rs`.
- **ADR:** 0259.

### 2026-12-21 · A new Project reuses the folder of its name

- **Decision:** chosen without the user: registering a Project reuses `workspaces/<name>/` unless a Project holds it, a Workspace record returns into it, it isn't a readable real directory of exactly that name, it is itself a repository, or a direct subfolder is a checkout of another repository. A symlinked subfolder isn't followed. A record counts when its worktree's parent is `<name>` and that parent's parent is named `workspaces`.
- **Why:** every entry of `workspaces/` counted as taken, so removing and re-adding a Project, or the cutover from 0.2, gave `-2`.
- **How to undo:** `apps/ensemblr/crates/ensemblr-daemon/src/projects/folder.rs` and its call in `register`.
- **ADR:** 0258.

### 2026-12-21 · The Linear refresh goes ahead when some members are away
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: after asking the members it reaches, a Machine refreshes with the pair it has. If Linear refuses, the account waits while any other member wasn't heard about it, and becomes Reconnect required once all were. A member that is off, on another protocol version or without an answering keyring wasn't heard, and neither was one that couldn't read its pair.
- **Why:** the user settled that members share one authorization and that the newest tokens win. What Linear does with a refresh token more than 30 minutes after it was replaced is unverified, and the probe needs the user. Waiting for every member would stop Linear whenever a laptop sleeps for a day.
- **How to undo:** one function, `refresh_step` in `ensemblr-core/src/fleet/refresh.rs`, and its tests. The stricter rule is `Wait` until every other member was heard.
- **ADR:** 0259.

### 2026-12-21 · Disconnecting a shared Linear account still revokes it
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: the Machine where the user disconnects revokes the authorization once, as today. A replaced authorization is never revoked, and leaving the Fleet revokes nothing.
- **Why:** a lost Machine keeps a working copy unless the authorization is revoked. Whether that also ends the same user's other authorizations is unverified.
- **How to undo:** drop the `oauth::revoke` call in `sign_out` (`integrations/linear/sign_in.rs`) and change the dialog's text. The authorization then lives until it expires.
- **ADR:** 0259.

### 2026-12-21 · What orders two versions of a shared item
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: a counter raised by what the user does, then present before deleted, then a counter of token refreshes and repairs, then a time, then the writer's key. When one Machine connects an account while another, out of reach, disconnects it, the account stays.
- **Why:** the settled design asks for an order that doesn't trust clocks. With a single counter, a member that was off and kept refreshing could bring back an account the Fleet had disconnected. Losing a new connection is worse than having to disconnect twice.
- **How to undo:** the order of `Stamp` in `ensemblr-core/src/fleet/sync.rs`. Once released, a change needs a new protocol version, since every member has to order alike.
- **ADR:** 0259.

### 2026-12-21 · Every member calls the others every ten minutes
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: besides the exchanges after a change, at start and before a Linear refresh, each daemon runs one with every other member every ten minutes. Members in step trade only stamps.
- **Why:** a Machine with listening off, or behind a router, can't be told about a change made elsewhere. It has to call.
- **How to undo:** the round in `fleet/gossip.rs`. Without it such a Machine learns of changes only when it changes something itself, restarts or refreshes Linear.
- **ADR:** 0259.

### 2026-12-21 · What counts as the most recent account on a first sync
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: for Linear the pair whose access token expires last, for Kaneo the credential that lasts longest (an API key beats a session), for Infisical the one added last. An account that is already Reconnect required isn't offered. A joining Machine's account beats an old tombstone.
- **Why:** the user wants the most recent connection kept, but no table records it: `linear_accounts.added_at` stays at the first connection and `kaneo_accounts` has no such column.
- **How to undo:** how `fleet/items.rs` fills `fresh`. An exact time needs a new column, and accounts connected before it would still have none.
- **ADR:** 0259.

### 2026-12-21 · Different Secret rows on a first sync
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: two rows neither Machine has shared yet are both marked "Only on this Machine", as settled. If one is already the Fleet's, only the other is marked. If both were shared through a third Machine before they met, the stamp picks the Fleet's and the other is kept and marked.
- **Why:** the settled rule covers two Machines that hold different values. Marking the Fleet's row as well each time a Machine joins would break up a row the others use.
- **How to undo:** `meet_row` in `ensemblr-core/src/fleet/sync.rs`.
- **ADR:** 0259.

### 2026-12-21 · Shared Project rows are stored under the `origin`
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: a Project's shared rows are kept under its normalised `origin`, beside the Machine's own rows, which stay under the Project's id. The Machine's own row wins by name. A Project whose `origin` changes stops finding the rows shared under the old one until it points back.
- **Why:** rows have to wait for a Project that isn't there yet and outlive one that is removed. Stored this way, neither needs a move or a change to `sweep`.
- **How to undo:** the shared scopes in `integrations/secrets/rows.rs` and `local.rs`, with a migration that moves the rows under Project ids.
- **ADR:** 0259.

### 2026-12-21 · How a Secret row is marked and shared again
- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user: a new row in a Fleet is shared unless the user marks it as they add it. Marking a shared row keeps its value here and leaves the Fleet's alone. Sharing a marked row replaces the Fleet's row of that name, after a question. The CLI's `secrets set` shares a new row and has no flag for marking. The first-sync notice comes from the app, for its own Environment only.
- **Why:** the settled design has the mark but not what switching it does. A notice from each daemon would show once for every member, or never on a headless one.
- **How to undo:** `ShareSecretRow` and `SetSecretRow.only_here` in the protocol, and the switch in `ui/integrations/secrets.rs`.
- **ADR:** 0259.

### 2026-12-21 · What building parts 1 and 2 decided

- **Phase:** 32, Fleet accounts and Secret rows (PS-427).
- **Decision:** chosen without the user. Only a row typed on a Machine is ever marked "Only on this Machine": a Machine holding a copy received from another takes the winner instead. An exchange asks whether the keyring is open and, on Linux, unlocked; it never opens it. Sharing state is sent as `SecretRow.reach`, whose "only here" also says whether the Fleet has the name. The tests live inside the daemon crate.
- **Why:** marking a received copy would cover the Fleet's row with a value nobody typed there. The other three follow from what the code needs.
- **Known limits:** a macOS login keychain that was locked after the daemon opened it isn't detected, so a read there can put up a prompt. If two Machines exchange with each other at the very moment of their first sync, the Fleet can also get one of two differing values as a shared row; both Machines keep their own.
- **How to undo:** `meet_row` in `ensemblr-core/src/fleet/sync.rs`; `Keyring::quiet` and `Store::is_locked`.
- **ADR:** 0259.

### 2026-12-21 · A Kaneo Refresh costs one full sync, and a sync keeps a fifth of the limit for the user
- **Phase:** 30, Kaneo (PS-423).
- **Decision:** chosen without the user: a forced refresh is skipped when a full sync of that account succeeded after the request was asked, counted by a sync number taken as the request arrives. Every sync, a clicked Refresh included, leaves a fifth of the instance's limit unspent; only reads, writes and agents' tools may spend it. Without an `X-RateLimit-Limit` header nothing is kept back, and a reset without a `Date` header counts as a minute.
- **Why:** the app asks for the list and the metadata together, and Kaneo's list waits for Linear's, so a rule based only on who is waiting for the account would still sync twice. A time window would swallow a second click.
- **Known limits:** two clicks while one sync runs are one sync. On an instance without rate headers a big sync can still use up the local 100.
- **How to undo:** `IssueFilter::asked`, `sync::mark` and `answered` in `integrations/kaneo/sync.rs`; `USER_SHARE` in `ensemblr-kaneo`'s `pacing.rs`.
- **ADR:** 0257.

### 2026-12-04 · Restore clears the Workspace lock
- **Phase:** 7 (TSC-319).
- **Decision:** Restore clears the lock. A later archive starts unlocked.
- **Why:** The lock only applies in History. A live Workspace would otherwise carry a lock the user cannot see there.
- **How to undo:** Keep the flag on Restore and expose its state for live Workspaces.
- **ADR:** 0230.

### 2026-11-30 · Codex's approvals go to the daemon, and its hook refuses ordinary MCP calls in Plan Mode and Read only
- **Phase:** 25 (TSC-407), ADRs 0222 and 0224.
- **Decision:** both apps set Codex's approval reviewer to `user`, and Codex doesn't start if it reports another one. In Ensemblr, Codex's `PreToolUse` hook now sees every ordinary MCP call as well as every command. In Plan Mode and Read only, it refuses each MCP call except one whose name could be a control tool's. Those go on to the approval request, which has the real server and tool names. The hook never approves an MCP call. The oldest supported Codex is now 0.166.0, because Ensemblr can't check its hook on 0.163 to 0.165. ADR 0224 lists the calls it still can't cover. For example, the gate doesn't see a call if its server's name looks like ours to the hook (such as `ensemblr_`), its tool's name starts with `ensemblr_`, and Codex approves it without asking.
- **Why:** Codex can approve a plugin's tool, or an app tool an administrator allowed, without asking the daemon. The gate then never saw the call, even in Plan Mode (ADR 0121). Both reviewers in the last council round called this a blocker. The hook gets a shortened name that can't prove which server a tool belongs to, so it only refuses. Matching Connectors or trusted tools in the hook would need the real name, and Ensemblr has neither for Codex. Three limits are accepted for 0.3.0: the name clash above, the calls that go ahead when Codex can't start the hook or times it out (ADR 0169 already accepts this for commands), and Approval required, which can't ask about a call Codex doesn't ask about.
- **How to undo:** go back to the `Bash` matcher in `crates/ensemblr-codex/src/gate.rs` and remove the plugin and feature settings from `crates/ensemblr-codex/src/config.rs`; about an hour, but the gap comes back. Closing the rest needs Codex to give its hook the real server and tool names.
- **ADR:** 0222, 0224.

### 2026-11-30 · The AppImages need glibc 2.39, and older systems get a warning
- **Phase:** 25 (TSC-407), ADR 0024.
- **Decision:** the AppImages are still built on Ubuntu 24.04, so they need glibc 2.39. AppRun checks the version before it starts anything. On an older system, it says what it found and what to do, and Ensemblr's links to 0.2.6. The release notes give the minimum beside the macOS one. The build fails if a bundled file needs a newer glibc than AppRun allows.
- **Why:** 0.2.6 ran on glibc 2.36, and its updater can't filter by glibc. On Debian 12, for example, it can replace a working copy with one that won't start. The user's data isn't touched, and reinstalling 0.2.6 with its automatic updates off brings the old app back. The user made the same choice for macOS 13: warn, and keep 0.2.6 available. Nothing in 0.2's docs says that it shows the release notes before **Restart**, so AppRun's message may be the first warning. The final council's reviewers disagreed: Claude accepted this, and Codex wanted a safer hand-off. The user settled it on 2026-11-30: older systems don't need to work.
- **How to undo:** build on an older system, such as Debian 12, and test the AppImages again. The user decided against this for 0.3.0.
- **ADR:** 0024.

### 2026-11-30 · Concierge's downloads are called `EnsemblrConcierge`, and Linux data has a folder of its own
- **Phase:** 25 (TSC-407), ADRs 0218 and 0221.
- **Decision:** Concierge's release files start with `EnsemblrConcierge-`. The app is still called Concierge, and its feed documents and package names don't change. On Linux, Ensemblr's data is in `${XDG_DATA_HOME:-~/.local/share}/dev.ensemblr.app`, and nothing is migrated, because no Rust release has shipped. `just release-publish` refuses a draft in which GitHub lists a Concierge file before Ensemblr's file of the same kind.
- **Why:** 0.2's Linux installer takes the first AppImage in the newest release, and the website's downloads also take the first match. GitHub lists files by name, so `Concierge-` would have come first. The installer's uninstall command deletes the whole of `~/.local/share/ensemblr`, where the new app would have kept its database. The website is changed separately.
- **How to undo:** rename the files once the installer and the website match Ensemblr's exact name. Moving the data folder after the release would need a migration.
- **ADR:** 0218, 0221.

### 2026-11-30 · Concierge's waiting messages count as work, and stay in memory
- **Phase:** 25 (TSC-407), ADR 0220.
- **Decision:** messages that Concierge has accepted but not yet delivered (held messages, and the Bridge's queue) stay in memory. For an update, each Task with one counts once as running work. An update that comes from the other app's hint waits, and Restart asks first. If the user confirms, the restart treats these messages as any restart does today.
- **Why:** an update restarts the daemon, which would drop a message that was already accepted. Counting them means an update can't drop one without asking. Storing them would change a database format, so this first update couldn't roll back.
- **How to undo:** store them in Concierge's history and drop the count; about two days.
- **ADR:** 0220.

### 2026-11-30 · Ensemblr saves a prompt before its turn starts
- **Phase:** 25 (TSC-407).
- **Decision:** Ensemblr commits a prompt's row before its turn starts, and keeps a queued row until that is done. It retries a busy database for at most five seconds. If it still can't save, a queued prompt stays in the queue and a direct one is refused, and the composer keeps its text.
- **Why:** the updater's audit found that a crash, or an update's restart, could lose a prompt after it left the queue and before it was saved. It isn't an updater bug, but updates would make it more likely.
- **How to undo:** go back to saving the prompt after its turn starts; a few hours, but prompts can be lost again.
- **ADR:** none.

### 2026-11-30 · Each app installs its own update, and the Bridge only carries hints
- **Phase:** 25 (TSC-407), ADR 0220.
- **Decision:** Concierge and Ensemblr each check, install, confirm and roll back on their own. While both run the same version, the Bridge carries two hints: a version one app has seen, and a version its user is installing. A hint never forces an install and never closes an app. If work is running, or a desktop app is connected to the daemon (an app in the tray or menu bar counts), it installs at the next daemon start, if that version is ready and updates are still on. An open app shows its own Restart notice.
- **Why:** decision 7 says both apps install an update together, but not what happens when one fails. The first build made both commit or both roll back. The council found that two apps on different versions waited for each other forever, and that one app's failure rolled back the other's working update. One click on Restart usually updates both when the other app isn't running, not even in the tray. If it is running, an install there would close it without being asked and could lose text that wasn't sent.
- **How to undo:** bring back a shared transaction in `crates/ensemblr-update/src/daemon/` and its Bridge exchange; several days, and it needs an answer to each of those failures.
- **ADR:** 0220.

### 2026-11-30 · The daemon updates itself with exec, and rolls back only when no database format changes
- **Phase:** 25 (TSC-407), ADR 0220.
- **Decision:** before a swap, the daemon runs a self-check of both copies. Then it replaces itself with the new copy through `exec`. If an update can be rolled back and the new copy doesn't start serving within 60 seconds, it ends itself, and its next start puts the old copy back. An update that changes a database format never rolls back. If one is interrupted, the next start finishes it, unless updates are off or that setting can't be read.
- **Why:** an earlier build used a watchdog process. Its restarts, signals and lock checks depended on launchd, systemd and `lsof`, and couldn't work on macOS. Confirming before a migration left gaps when several users or instances share one install. This changes a default the user confirmed: the old copy now comes back at the next start after a minute, not right after that minute.
- **How to undo:** bring back a watchdog and the confirmation before migrations; about a week, and both come with those problems.
- **ADR:** 0220.

### 2026-11-30 · An unpacked AppImage doesn't update itself
- **Phase:** 25 (TSC-407), ADR 0220.
- **Decision:** an AppImage that runs unpacked, because the machine has no FUSE, shows the new version with a link to its download. At login, Ensemblr runs unpacked only if it did when Open at login was set.
- **Why:** relaunching an unpacked copy safely needs private folders, cleanup and launch variables that must reach the updater but not agents. Few machines lack FUSE.
- **How to undo:** pass the launch mode to the new daemon's `exec` and to reopening the app, and give each launch its own folder; two or three days.
- **ADR:** 0220.

### 2026-11-29 · The path guard asks the daemon what it runs, and `Channel` keeps one variant
- **Phase:** 25 (TSC-407), ADR 0218.
- **Decision:** `ensemblr_core::paths::forbidden` takes an `Isolation`. `Installed` refuses only Concierge's places. `Scratch` also refuses the installed app's defaults (`~/Ensemblr`, its config and data, `$XDG_RUNTIME_DIR/ensemblr`). `Config::new` defaults to `Scratch`; `ensemblr-daemon`'s `main.rs` picks `Installed` only when it runs the user's own Harnesses (no fake Harness, `ENSEMBLR_HARNESSES` not `0`). `ensemblr-bench` guards its temporary root with `Scratch`. `Channel` stays as a one-variant enum so its callers don't change, and `ENSEMBLR_KEYRING_SERVICE` (read once by `ensemblr_core::product::keyring_service`) moves the keyring. The protocol version went to 50.
- **Why:** with one namespace nothing tells a test from the installed app except what the daemon runs, and a test that forgets its temporary directories must still fail. Dropping `Channel` would have touched about forty files for no behaviour.
- **How to undo:** make `Isolation` a flag the entry point sets by hand, or delete `Channel`; an afternoon either way.
- **ADR:** 0218.

### 2026-11-26 · `Rules::iter` allows dead code off macOS

- **Phase:** none; master failed `cargo clippy --workspace --all-targets -D warnings` on Linux, and the user asked for that to be fixed along with the Continue bug.
- **Decision:** off macOS, `Rules::iter` in `ensemblr-sandbox`'s `tree.rs` carries `allow(dead_code)` with its reason, where it had `expect(dead_code)`. The other three Linux-only failures are fixed in the code: `checkpoint.rs` compares the `OsString` with a `&str`, `Daemon::start` in `ensemblr-bench` is gone because nothing called it, and `bundle_cli` in `open_in/remote.rs` is built only on macOS, where its one caller is.
- **Why:** rustc 1.99 on Linux reported the expect as unfulfilled, yet reading the crate finds no caller of `iter` outside `macos.rs`. The fix was made on a Mac, which can't build the Linux side, so neither reading could be checked. An allow holds under both; an expect or a `cfg` gate would fail under one of them. The repository already allows `dead_code` with a reason where use differs between builds, in `ensemblr-daemon`'s test binaries.
- **How to undo:** go back to `expect(dead_code)`, or gate `iter` with `#[cfg(target_os = "macos")]`, once a Linux clippy run shows which reading holds; a few minutes.
- **ADR:** none.

### 2026-11-26 · A PR draft goes empty when its pull request leaves the Workspace

- **Phase:** none; a bug the user reported, on Continue (ADR 0156, TSC-312).
- **Decision:** a draft seeded from a pull request remembers the Workspace's branch at that moment. The app empties the Workspace's title and description draft when the Checks tab arrives with no pull request, or when the Workspace's branch in the app's store is no longer the one the draft remembers. It seeds a draft only from a pull request whose head is that branch. A draft the user wrote before any pull request existed stays.
- **Why:** after Continue, the draft kept the merged pull request's title and description, and Create PR put them in the agent's prompt. The Checks tab covers a Continue from the CLI or an agent, which the Continue button alone would miss. The branch covers the moments before that tab arrives: Continue's reply carries the new branch and can reach the app before the daemon's next Checks frame, and a Workspace continued from the CLI while another one showed keeps its old draft until its Checks subscription answers. The daemon finds a pull request by the Workspace's branch, so a Checks frame sent before Continue that lands after its reply names the merged branch and seeds nothing. The daemon keeps the last good snapshot when a refresh fails, so a Checks tab without a pull request means the Workspace has none, unless its stored snapshot couldn't be read; then the next refresh seeds the draft again. The daemon's Checks view now reads the pull request after the worktree's git reads, which narrows the window in which a view begun before Continue lands after the cleared one to the two statements between that read and the send.
- **How to undo:** `seed_draft` and `drop_left_draft` in `ensemblr-app`'s `state/review/draft.rs` and their callers in `state/review.rs`, and the order in `checks_view` in `ensemblr-daemon`'s `review/github/view.rs`; about half an hour.
- **ADR:** none.

### 2026-11-20 · A timeline window may hold more than its cap while one view spans it

- **Phase:** none; a bug the user reported, on phase 8's timeline (TSC-320).
- **Decision:** on a long thread the wheel stopped about halfway up, and after a rail jump to the top the timeline jerked and wouldn't scroll. A row folded into a settled turn's work line draws 0 px, so one view can span the whole 600-row window. The eviction rule, which dropped the side away from the middle of the view, then dropped the page just read, and the window read it again, over and over. Now a page drops rows from the side away from the edge it came in at, and eviction keeps the rows in view and 40 rows on each side of them (`KEEP`, twice `NEAR`). The window holds more than `CAP` while one view spans it, and the next page or feed entry trims it back. A page that lands while the view sits at the bottom drops the top. A list pinned to the end of a window without the newest entry is anchored where its view stopped, both after the wheel pins it and before a newer page goes in below: pinned, it jumped to the window's last row and rode down with every page.
- **Why:** these are the smallest changes that end the loop. Taking the 0 px rows out of the list would fix the mismatch between rows and pixels at its root, but every index the view uses would change, so it is left as a follow-up.
- **How to undo:** `Window::evict` and `Edge` in `apps/ensemblr/crates/ensemblr-app/src/model/chat/timeline/window.rs`, `evict` and `take_page` in `.../state/chat/timeline/fold.rs`, and `unpin` and `scroll_view` in `.../state/chat/timeline/scroll.rs`. One commit; reverting it brings the loop back.
- **ADR:** none.

### 2026-11-18 · A Workspace's row says what runs in its dock

- **Phase:** none; asked for directly, on phase 9's dock and phase 7's sidebar.
- **Decision:** the user asked for a sign on a Workspace's row while a run script or a busy terminal runs in its dock. The rest was decided without them, while AFK. The daemon folds each dock into the summary's new `running` list: each Run script that runs, with its port, and each Shell running a foreground program. The setup script and a Shell idle at its prompt don't count. The row shows one 12 px glyph on its second line, before the Environment's chip: the Run tab's play triangle while a Run script runs, else the Terminal tab's prompt. It is drawn in the meta ink and doesn't move. Its tooltip names each program ("dev runs on :3000", "bun runs in Terminal 2"), and so does the name's, because under the pointer the pin and menu cover the line's end, glyph included. Clicking the glyph does nothing of its own, and the Board's cards don't show it. The protocol is at 38.
- **Why:** only the selected Workspace's detail reaches the app, so the fact has to travel on the summary that every list already gets. The hub already keeps every dock for the password prompt's Needs you. The summary changes only when the list does; a Shell setting a new title leaves it alone. A Shell at its prompt runs in every Workspace whose dock was ever opened, so counting it would mark nearly every row. A green glyph would read as a status, since green already means added lines and a pull request ready to merge, and a spinner means an agent is working, while a dev server runs for hours (design language §2.3).
- **How to undo:** `Running` and `WorkspaceSummary::running` in `ensemblr-protocol`, `running` and `put_dock` in `ensemblr-daemon`'s `hub/terminals.rs`, and `ensemblr-app`'s `ui/sidebar/running.rs` with its one line in `rows.rs`. About twenty minutes.
- **ADR:** none.

### 2026-11-17 · The Workspaces' port range from `ENSEMBLR_PORT_RANGE`

- **Phase:** none; asked for directly, on phase 9's `ENSEMBLR_PORT`.
- **Decision:** the user asked for `ENSEMBLR_PORT_RANGE` and a Nix option for it. Chosen without them: Dev reads `ENSEMBLR_NEXT_PORT_RANGE`; the value is `FROM-TO`; an unreadable one refuses the daemon's start; existing Workspaces keep their ports; the NixOS module's `programs.ensemblr.portRange.openFirewall` opens the range for TCP only. ADR 0196 has the reasons.
- **Why:** every other runtime variable is the Channel's own, and the Home Manager module runs Release, so the user's name is the one their daemon reads. A wrong value that fell back to 41000-41999 would hand dev servers ports the firewall blocks, with no sign why.
- **How to undo:** `ensemblr-core`'s `port.rs` and `product.rs`, `ensemblr-daemon`'s `main.rs`, `config.rs` and `workspaces/create.rs`, and `nix/ensemblr-home-manager.nix`, `nix/ensemblr-nixos.nix` and their checks (about thirty minutes).
- **ADR:** 0196.

### 2026-11-15 · Phase 19 in use across three Machines: remote routing, the Fleet's refresh, ssh on a Mac and the NixOS port

- **Phase:** 19, TSC-408.
- **Decision:**
  - `ssh`'s control sockets go in `<run>/ssh` when the longest socket `ssh` makes there fits in `sun_path`, and otherwise in `/tmp/ensemblr-<uid>`. That folder is made 0700, an open one is tightened, and a link or another user's folder is refused, which fails the dial.
  - Requests about a Workspace, a Session or a Project go to the Environment that holds it, and a Session's answer folds into that Environment's Store. Setup, `config.json`, Linear and GitHub sign-in, Open in, dictation, secrets and the Fleet keep the own Environment.
  - Three paths still follow only the own Environment: the palette's file search for a remote Workspace, the job queue (a `JobView` carries no Environment) and Ensemblr Control's confirmations.
  - The daemon pushes `Update::FleetChanged`, with no payload, on the summaries subscription, and the app reads the Fleet again on it and on every new subscription. The protocol is at 32.
  - `nixosModules.ensemblr` holds only `programs.ensemblr.fleet.openFirewall` and `.port`, 7362 by default (Release's). It opens TCP only.
- **Why:** each was the smallest fix that let the user work in a Workspace on another Machine. A shorter hash in `<run>/ssh` would still overflow for a long user name. A pushed flag follows the Harnesses' one and needs no polling. The three paths left alone each need an Environment carried through the protocol or a second request merged into one answer, which is a design choice. A Home Manager module can't touch the system firewall, so the port needed a NixOS module of its own.
- **How to undo:** the socket folder is `ssh_control_dir` in `ensemblr-client`'s `dial/control.rs` (about fifteen minutes). The routing is `client_of_workspace`, `client_of_session`, `client_of_project` and `session_changed` in `ensemblr-app`'s `state/app.rs` and `state/app/fold.rs`, used by about twenty call sites. The push is `Hub::fleet_changed` in `ensemblr-daemon`'s `hub.rs` and a protocol bump. The module is `nix/ensemblr-nixos.nix` and its check.

### 2026-11-15 · Phase 19's run: review fixes, test budgets and the Environment mark

- **Phase:** 19, TSC-408.
- **Decision:**
  - Review of #183 and #184, finding 2 (a Task in a linked Project can read `.env`, `.git/config` and `.context/`, which holds terminal scrollback): ADR 0187's Consequences now say so. `.context/` stays reachable.
  - Finding 8 (a `!` line typed before the shell's rc files finish): ADR 0188 documents it and nothing is fixed. Waiting for the shell's first output needs a hook in `ensemblr-terminal` and a timeout on every `!`.
  - Finding 7: a multi-line `!` shows its first line and an ellipsis; the attachment's name holds the full command.
  - Finding 3: the local checks now run before the token is minted. At Full access, `runs_sandboxed` still needs Ensemblr's read-only paths, so that case mints first and releases the token on drop.
  - The held-up stop test's budget went from 10 s to 15 s (`6833a791`), because the stop waits out two 5 s busy timeouts by design.
  - An Infisical test's fake key was renamed because rust-doctor's credential rule matched its `sk-` prefix (`7bcf5f52`). The CLI end-to-end test creates a `main` branch when it clones a detached checkout (`22c9fbae`, `a181ef0a`).
  - The Environment mark ("This Mac") shows on every sidebar row and Board card once the app has more than one Environment, the own one included.
  - Part B's app commits (B1, B5 to B8) landed as one commit, `9feaf100`: the parts' files referenced each other and wouldn't compile apart.
- **Why:** the first four follow the cheapest fix that stays honest. Closing `.context/` or hooking the terminal would change a design, which is the user's call. The mark on the own Environment keeps every row the same shape; hiding it is a taste choice left to the user.
- **How to undo:** ADR 0187 and 0188 hold the two documented findings. Finding 7 and finding 3 are in the commits `ce5542de`, `dfb2d79e`, `68f9dfd2` and `eb6bbe33`. The mark is a one-line condition in the app's Environment model (about ten minutes). `9feaf100` can't be split without making each half compile.
- **ADR:** [0187](../../adr/0187-a-concierge-task-reads-its-linked-ensemblr-projects-and-never-writes-them.md) and [0188](../../adr/0188-the-composers-bang-runs-in-a-dock-shell-and-hands-the-agent-the-terminal.md), Consequences amended.

### 2026-11-15 · Phase 19 part D: the Fleet

- **Phase:** 19, TSC-408.
- **Decision:**
  - The app reaches the Fleet through a tunnel socket on its own Environment's daemon; only a daemon holds a Fleet key.
  - A daemon whose list changes passes it to every member it reaches, once per change, using the protocol's frame codec rather than `ensemblr-client`.
  - The version answer is `0x0000` followed by the responder's `u16`. The writer encrypts each write at once and never buffers plaintext.
  - `All` is one dual-stack listener on `[::]`, or `0.0.0.0` where IPv6 is off.
  - A member's listed addresses leave out loopback and IPv6 link-local, and are re-read every 60 s.
  - Candidates are tried 250 ms apart, all at once; the first to connect wins, and a handshake closed by one moves on to the next.
  - An Environment with both routes dials the Fleet first and falls back to SSH.
  - A Machine that finds itself removed deletes its key, clears its list and stops listening. Removing a Machine removes only that one, not the ones it added.
  - Hostnames are written to the member's own entry, so an Environment has to be reachable once to get one.
  - The protocol version is 30, after C's 29.
- **Why:** the plan and ADR 0192 fix the handshake but not these edges. Each choice keeps the key in one process, keeps a removal local and predictable, and avoids a second client in the daemon.
- **How to undo:** `ensemblr-fleet`, the daemon's Fleet listener (`b2552c28`), the client's dial (`b3ee804a`), the contract (`2ee4d34a`) and the app's views (`afefee63`, `00a8c10d`). The list passing and the dial order are each one function. About a day for any single choice.
- **ADR:** [0195](../../adr/0195-an-app-reaches-the-fleet-through-its-own-environment-and-members-pass-the-list-on.md).

### 2026-11-15 · Phase 19 part C: Move to...

- **Phase:** 19, TSC-408.
- **Decision:**
  - The source's Finish is the commit point: before it the Move rolls back, after it forward. The hold expires after 10 minutes without a `Read`, `Status` or `Finish`.
  - A Move is one package file in a format of the daemon's own, so there is no `tar` dependency. It holds at most 4 GiB; the target needs twice that plus 512 MiB free.
  - Shells stay open during a Move. What is typed after Prepare stays in the source's archive.
  - The archive a Move makes never deletes the branch, whatever the settings say.
  - Claude Code's `<id>/` folder beside a transcript travels with it. Its `file-history` and `todos` don't, and neither does the control layer's guardrail ledger.
  - Parked queued messages travel; unparked ones refuse the Move.
  - A moved-away copy can be restored after a question, which marks the Move Reclaimed. A move back replaces the archived copy's local leftovers; its events stay in the log.
  - The target runs the setup script and the files to copy after Commit, as for a new Workspace.
  - The dialog lists what is busy and offers no button to stop it.
  - "Move to..." is in the app only; the CLI holds one daemon and gets no Move command.
  - The protocol version is 29, after B's 28.
- **Why:** a Move has to be safe to interrupt, so the commit point sits on the one side that can finish. Claude Code's extra folders either belong to the transcript (so they travel) or are caches. Refusing busy work is safer than stopping it for the user.
- **How to undo:** `a732b6b3` (contract), `114eaf52` (daemon), `dbf14de3` (app) and `79deb1ca` (client). The limits are constants in the daemon's handover module (`HOLD_EXPIRES`, `MOVE_MOST`); changing one is a minute. Dropping the package format means rewriting `handover`, about two days.
- **ADR:** [0194](../../adr/0194-a-move-commits-when-the-source-archives-its-copy.md).

### 2026-11-15 · Phase 19 part B: several Environments in one app

- **Phase:** 19, TSC-408.
- **Decision:**
  - An Environment is identified by an `EnvironmentId` its daemon mints and keeps in `<data>/environment-id`. The app keys everything by it and saves an SSH entry only after one successful connection. A copied disk gives two Machines one id; the app says so and nothing regenerates it.
  - `DaemonStatus.addresses` is filled with `nix::ifaddrs`.
  - Existing answers keep their paths as handles the app passes back in a `BlobPlace`. Bytes from another Environment are cached under `<data>/app-cache/blobs/<sha256>` and swept after 7 days unused. Uploads are used for another Environment only; the own one keeps `AttachmentSource::External`.
  - "Same git remote" means the same normalised `origin`. GitHub's `owner/repo` stays for GitHub features, and `ProjectInfo` gains `origin_url`, the raw URL `ensure_project` clones.
  - The own Environment's daemon binds Linear's callback for a sign-in another Environment runs, so the client and the app gain no axum.
  - Folders on the app's disk can't be attached to a Workspace on another Environment; the app offers that Environment's folder browser.
  - Each Workspace row and Board card shows its Environment's mark once the list holds more than one Environment.
  - A Board drop sends a `before` from the card's own Environment; display sorts by `(rank, id)` across Environments.
  - The picker is disabled while the draft has attachments. A terminal the user opened doesn't make a Workspace touched.
  - "Copy settings to..." copies the `copyable` values of `config.json` only. Repository settings travel with git; personal layers stay per Environment.
  - The picker's switch, Copy settings and the sign-in copies live in `ensemblr-client/src/across.rs`, the one place that holds two daemons' clients.
  - The askpass variable is per channel and is checked before the single-instance claim.
  - Headless is a `programs.ensemblr.headless` flag on the existing Nix module, with the daemon's dictation kept.
  - Taken from the edges inventory: Cursor's CLI takes VS Code's remote forms; VS Code and Cursor are hidden for a remote Workspace unless the host is an `ssh_config` alias or the port is the default; macOS bundle CLIs are at `Contents/Resources/app/bin/`; the pipe falls back to `/run/user/<uid>` when `XDG_RUNTIME_DIR` is missing. None was checked on a Mac or a non-PAM session.
- **Why:** an id the daemon mints survives renames and address changes, where a host name doesn't. Keeping bytes behind handles meant no answer's shape changed. `ifaddrs` was already in `Cargo.lock`.
- **How to undo:** `2b0ded9d` (contract), `95c79990` (client), `7419b193` (SSH route), `44eb9e68` (daemon serving) and `87470ebc` (tests); the app is in `9feaf100`. Each decision is local to the file named above. The blob cache's 7 days is `KEEP_DAYS` in the app. The mark's condition is the one decision wider than a file.
- **ADR:** [0193](../../adr/0193-the-ssh-route-runs-the-systems-ssh-and-the-other-machines-ensemblr-daemon-pipe-and-an-environment-is-known-by-an-id-its-daemon-mints.md).

### 2026-11-15 · Phase 19 part A: Workspace sync leaves Ensemblr

- **Phase:** 19, TSC-408.
- **Decision:**
  - "The outbox" in the phase file is the sync engine's push of own events, not the daemon's `outbox.rs`, which every connection uses and stays.
  - Only the pure parts of the transcript and `.context/` restore are kept (`Homes`/`place`, `ignore`, the safe-placement helpers). The part-streaming restore goes: part C sends whole files and writes its own restore on these helpers.
  - Temporary files are renamed `.ensemblr-bundle.` in `bundle-tmp/`. No store carries the old names, so nothing sweeps them.
  - `account.json`, any Account key in the keyring and an old `sync-tmp/` stay on disk, since nobody signed in (ADR 0189).
  - The lease's busy check goes with the lease. Part C rebuilt "refused while busy" for the Move; the old code is in git history.
  - `handover/place.rs` goes. Part B's "clone the Project first" is a different flow on a different type.
  - `MachineId` and `AccountId` stay in `ensemblr-core`, because part D's Fleet keys Machines.
  - The app's sync commands are deleted, not renamed; "Move to..." is a new command.
  - An interim `Failure::Sync(_)` arm in `strings/failures.rs` showed a generic string for one commit's life.
- **Why:** removing the Sync server from Ensemblr (ADR 0189) left a few modules whose purpose outlived it. Keeping the pure helpers saved rewriting path safety; deleting the rest avoids carrying dead code that nothing could test.
- **How to undo:** `881ff9e4`, `6838632a` and `5053b2e0`, which restore the daemon, the app and the protocol. The old sync code is also in git history before them. Bringing it back would be a phase of work, not a revert, because the Sync server is Concierge's alone now.
- **ADR:** [0189](../../adr/0189-a-workspace-lives-on-one-environment-and-ensemblr-leaves-the-sync-server.md).

### 2026-11-14 · Phase 19's step 0: the SSH route, the client's seam, Linear's copy, headless sign-ins

- **Phase:** 19, TSC-408.
- **Decision:**
  - The SSH route spawns the system's `ssh`, which runs `ensemblr daemon pipe` on the other Machine under the user's login shell (`exec "$SHELL" -lc ...`). That subcommand starts the daemon if needed and joins its stdin and stdout to the socket. Passwords and passphrases reach `ssh` through `SSH_ASKPASS_REQUIRE=force` and the app's own executable, which answers from the app Machine's keyring. `ControlMaster` keeps reconnects from logging in again. No `russh`.
  - `UnixStream` isn't in `ensemblr-client`'s public types. The client gains a dial seam over any pair of `AsyncRead`/`AsyncWrite` halves, and `Client::connect(socket)` stays as it is.
  - Linear rotates its refresh token on every refresh, so "copy a Linear sign-in" runs a fresh authorization for the target Environment instead of copying tokens, the fallback ADR 0191 names. Infisical's and `gh`'s copies carry the credential.
  - `claude` (`/login` with a pasted code, or `claude setup-token`) and `gh` (device flow, `--with-token`) both sign in from a terminal with no browser, so a headless Environment's Harness and `gh` sign-ins run in a Dock terminal.
  - A protocol mismatch names the older side from the two version numbers the client already holds; the wire doesn't change.
- **Why:** only the system's `ssh` honours the user's whole `~/.ssh/config` (jump hosts, agents, `Include`), and `russh` would bring a second generation of the RustCrypto crates with release-candidate pins. Linear's OAuth docs say a refresh "returns a new access token and refresh token", so two Environments sharing a pair would sign each other out within a day.
- **How to undo:** the SSH route sits behind the client's dial seam, so `russh` can replace `ssh` there without touching callers; about a day. The Linear copy is one action in the daemon's Linear integration.
- **ADR:** [0192](../../adr/0192-the-fleets-connection-is-noise-ik-over-tcp-keyed-by-each-machines-x25519-key.md) for the Fleet's handshake, cipher and port.

### 2026-11-13 · Delegation preferences guide explicit choices; agent branch names keep the configured prefix

- **Phase:** 12, TSC-324.
- **Decision:** Keep role assignments advisory and omitted spawn arguments compatible. Tell every delegating Workspace audience to consult preferences, choose thinking per task and explain overrides. Native Claude gains catalogue access; Codex disables both native multi-agent switches when Ensemblr delegates. Apply the configured branch prefix to agent-proposed names once, preserving an explicit user-requested exact rename.
- **Why:** The user wants sensible defaults with Orchestrator discretion, and expects the Git prefix setting to apply to agents. Hard role locks would contradict that discretion; silently changing a user's exact branch name would remove an existing override.
- **How to undo:** Revert the shared control playbook and catalogue audience, Codex feature override, and agent naming change in `workspaces/names.rs`.
- **ADRs:** [0183](../../adr/0183-delegation-consults-advisory-model-preferences.md), [0184](../../adr/0184-agent-branch-names-keep-the-configured-prefix.md).


### 2026-11-13 · A file link in an answer opens in a preview tab (TSC-312)
- **Decision:** A click on a link in a chat's text that names a file opens it in a preview tab, its path passed as the agent wrote it (`FileRef::External`). The daemon resolves a relative or `~/` path from the worktree and badges a file outside it. The path loses an anchor (`#L42`), a query, and a line and column after it (`main.rs:42:7`), since the preview has no line to jump to. An address with a scheme still opens in the system. Before, every link went to the system, which can't open a bare path.
- **Why:** the user asked for a file link to open "in preview". The daemon already resolves agent-written paths for the preview, so the app adds no path rules of its own. `name.rs:42` used to read as a URL scheme. A scheme followed only by digits now counts as a line number, so a `tel:` link of digits alone is read as a file.
- **How to undo:** `on_link` in `ensemblr-app`'s `ui::chat::attachment` and its two calls in `ui::chat::timeline::text`; the path rules in `ensemblr-ui`'s `markdown::target`. A few minutes. Jumping to the line needs a line on `Preview::File`, about an hour.
- **ADR:** none.

### 2026-11-13 · Agents hides closed Sessions until its toggle shows them (TSC-312)
- **Decision:** While the Agents tab shows, the tab strip's end holds an eye toggle like Changes' grouping. It starts off, so closed Sessions are hidden; selected, they show. It is kept per Workspace in memory while the app runs, as Changes keeps its grouping. A tab whose agents are all closed and hidden says "No open agents. Closed ones are hidden."
- **Why:** the user asked for the toggle, on by default, in the strip's tool area, and didn't say whether it survives a restart. Changes' grouping toggle is the nearest control and isn't saved, so this one matches it.
- **How to undo:** `show_closed_agents` in `ensemblr-app`'s `state::review` view, `ui::review::agents::tools`, `model::agents::rows`' `show_closed`, and `AGENTS_TOOLS` in `model::review::strip`. To save it, move the flag into the Workspace's saved view state. About half an hour.
- **ADR:** none.

### 2026-11-13 · An Orchestrator's tree takes one hue (TSC-312)
- **Decision:** Every delegation tree with at least one sub-agent takes one of the theme's five chart colours, picked from its root's id. Trees take their hues in their roots' id order, so none share one until all five are used. The hue goes on each row's icon and indent guide in the Agents tab and on the tab icons in the chat tab strip. A chat with no sub-agents keeps its plain ink, and a status mark (a bell, a failure) keeps its own colour over the hue.
- **Why:** the user asked for orchestrators and their sub-agents to be colour-coded and left the palette open. The chart colours already read in light and dark, so there are no new tokens, and the indent still shows the tree, so colour is never the only cue. Hues are worked out over open and recently closed Sessions, so hiding closed agents never changes a tree's colour.
- **How to undo:** `ensemblr-app`'s `model::agents::hue` and `tree_hues`, `ui::chat::sub_agent::tree_ink`, the `hue` on `ui::chat::tabs::TabFacts`, and the guide and icon inks in `ui::review::agents`. About an hour.
- **ADR:** none.

### 2026-11-13 · All files' magnifier opens Go to File, and the file index warms as a Workspace opens (TSC-312)
- **Decision:** While All files shows, the tab strip's end holds a magnifier that runs Go to File (⌘P), its tooltip naming the shortcut. The daemon's per-Workspace file index, which Go to File and the composer's `@` read, now starts its walk in the background when the Workspace's first detail subscriber arrives (the app opening or selecting it), not on the first search. The watcher keeps it current as before. Go to File still lists nothing until the user types.
- **Why:** the first search used to walk the worktree and usually answered "Building" with few matches. Warming every live Workspace at daemon start would hold up to 200,000 paths each in memory for Workspaces nobody looks at, so only an opened one warms.
- **How to undo:** `files::index::warm` and its call in `ensemblr-daemon`'s `live.rs`; `ui::review::files::tools` and `FILES_TOOLS` in `ensemblr-app`. A few minutes.
- **ADR:** none.

### 2026-11-13 · Codex and Pi keep the follow-up setting Claude has (TSC-312)
- **Decision:** No change to how a message sent during a turn is routed. The daemon decides it the same way for Claude, Codex and Pi (`ensemblr_core::followup::on_message`), from Follow-up behavior, which defaults to Steer. New tests show that a queued message goes out once a Codex or Pi turn ends, and the Harness takes it.
- **Why:** the user reported that Codex skips the queue Claude uses. In the live store, 47 of Codex's mid-turn prompts and all 12 of a Claude Session's were steered, and none were queued. Under Steer, every Harness shows the message in the chat at once, marked steered. Queuing only on Codex and Pi would make Steer mean different things per Harness, and changing the default would change Claude too; the user asked for neither.
- **How to undo:** to queue on every Harness, set Follow-up behavior to Queue in Settings, or change its default in `ensemblr-core`'s `config::spec`. To queue on Codex and Pi only, add a Harness check where `ensemblr-daemon`'s `sessions::actor` calls `on_message`, which needs an ADR. 15 minutes to an hour.
- **ADR:** none.

### 2026-11-13 · Initiating Task associations stay in memory (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** Ensemblr keeps which Concierge Task started a Session tree in memory only; after restart its reports go to the Bridge Task.
- **Why:** Persisting this association would add durable state for a routing convenience; the Bridge Task remains a receiver.
- **How to undo:** Persist the association in Ensemblr daemon control/bridge and session records; this needs a storage change and restart tests.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · Linear reads remain app-wide (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** Linked Projects restrict repository work, while Linear reads still reach every connected account.
- **Why:** An Ensemblr Project link does not define which Linear issues belong to it.
- **How to undo:** Define an issue-to-Project rule, then change control-layer Linear reads and their tests.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · The effective link union has a 64-Project cap (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** The union of Project and Task links is capped at 64; additions beyond that are refused.
- **Why:** The token contract accepts at most 64 Projects, so inherited and direct links need one shared limit.
- **How to undo:** Change the shared link limit, Concierge union validation and Bridge token parsing together.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · The server requires both a Connector and a link (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** A Task gets Ensemblr's server only with the Ensemblr Connector on and at least one Linked Ensemblr Project.
- **Why:** Turning the Connector on alone must not restore app-wide repository access.
- **How to undo:** Change Concierge daemon attachment and token scope validation, including the no-links tests.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · App settings remain app-wide (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** App settings remain app-wide and every write still asks the user, with ADR 0126's exact one-use permit.
- **Why:** Settings belong to the app, while Project links govern repository work; narrowing links cannot make settings Project-local.
- **How to undo:** Redesign the settings scope and change Bridge permits, policy and Concierge approval handling together.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · Merge follows the Task Approval mode (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** Merging inside a link follows the Concierge Task's Approval mode.
- **Why:** The Task already decides when its Connector tools need approval; another confirmation in Ensemblr would duplicate it.
- **How to undo:** Add a dedicated merge confirmation boundary in both daemons and cover every Approval mode.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · The warm spare stays off while Ensemblr is installed (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** Concierge disables its unsandboxed warm spare whenever Ensemblr is installed, including for Full access Tasks.
- **Why:** A prewarmed unsandboxed process cannot enforce the read-only root before it starts work.
- **How to undo:** Change Concierge daemon warm-spare eligibility only after it can enforce the same root protection.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · Version mismatch is a warning (TSC-325)

- **Date:** 2026-11-13; decision time was not recorded.
- **Phase:** 13, TSC-325.
- **Decision:** VersionMismatch warns that both apps must match and attaches no Ensemblr server; Concierge remains usable.
- **Why:** Users can use Concierge without Ensemblr, so an incompatible Bridge should not block unrelated Tasks.
- **How to undo:** Change Concierge's Bridge status presentation and attachment behavior; no wire-format change is needed.
- **ADR:** [0180](../../adr/0180-linked-ensemblr-projects.md).

### 2026-11-13 · No Ensemblr AppImage in the release (TSC-329)
- **Decision:** `just release` ships Concierge's AppImage and both apps' DMGs, but no Ensemblr AppImage. Linux users get Ensemblr from the flake.
- **Why:** the user decided on one release for both apps (ADR 0181) and left Linux open. TSC-333 still owns the AppImage and its writable-file updater (ADR 0127), and an AppImage that can't update itself would add a second Linux install path to support before the Nix package has been through QA.
- **How to undo:** add Ensemblr's AppImage build to `packaging/release.sh` beside Concierge's, and its file to the Release's uploads and `SHA256SUMS`. That is TSC-333's work: a day or more, with the updater.
- **ADR:** 0181.

### 2026-11-13 · The About pane names the licence "Apache License 2.0" (TSC-312)
- **Decision:** Concierge's About pane has a licence row that reads "Apache License 2.0" (`concierge-app`'s `model::about::LICENSE`).
- **Why:** the user moved Concierge to Apache-2.0 (ADR 0181) without choosing the wording. The license's own title is "Apache License, Version 2.0" and its SPDX id is `Apache-2.0`; "Apache License 2.0" is the short name people read most often and fits the row.
- **How to undo:** change `LICENSE` in `apps/concierge/crates/concierge-app/src/model/about.rs` and its test. A few minutes.
- **ADR:** 0181.

### 2026-11-13 · Ensemblr's DMG is built for the release Mac's architecture (TSC-330)
- **Decision:** `just release` builds Ensemblr's DMG for the release Mac's own architecture (`ENSEMBLR_MAC_ARCH=native`), as Concierge's DMG is, and ships no ZIP.
- **Why:** the user asked for one release of both apps (ADR 0181) and didn't say which architectures. Concierge's release already builds one DMG for the Mac it runs on, so the two apps' DMGs come out alike. Nothing reads the ZIP until an updater exists.
- **How to undo:** in `packaging/macos/release.sh`, build and sign Ensemblr for each of `arm64` and `x64` (`ENSEMBLR_MAC_ARCH`), notarize each DMG, and add them to the upload. About an hour, plus a cross-compile check on the Mac.
- **ADR:** 0181.

### 2026-11-13 · History deletes ticked Workspaces at once (TSC-319)
- **Decision:** Each History row has a box, and a click anywhere on the row outside its buttons ticks it too. A bar over the rows holds Select all ("3 selected" once rows are ticked) and Delete 3 in the danger ink. It asks once: one Workspace gets its row's own dialog, more get "Delete 3 Workspaces?", and every delete is sent at once for the daemon to run in turn. A row being restored or deleted can't be ticked, and its tick drops when it turns busy, is restored or is deleted. Narrowing History to another Project unticks every row, and so does Escape when no layer is open (design language §4.3, item 8). A ticked row takes the selected fill, and an unticked row now takes the hover fill of something that can be selected. The UI says Delete, as the glossary asks, never "clean".
- **Why:** the user asked for boxes and one button to delete many archived Workspaces, and left the rest open. GPUI Kit's Checkbox has no mixed state, so Select all stays unticked until every row is ticked, and a click on it then ticks them all. Delete 3 is red at rest, unlike the rows' Delete, because it appears once. Six red labels made red a texture (`design/shell.md`); a single one doesn't. Escape clearing the ticks follows how desktop lists behave, and it only unticks, which loses no work.
- **How to undo:** `ensemblr-app`'s `ui::history` (`row_body`, `actions`, `identity`), `ui::history::bar` and `ui::history::selection`, with History's words in `strings::shell`; Escape's branch in `ui::main_window::dismiss`; the `history-selected` scene in `ui::snapshots::shell`. About an hour.
- **ADR:** none.

### 2026-11-13 · Create from: Continue or New branch (TSC-312)
- **Decision:** A branch or pull request head no live Workspace has offers Continue (Enter), which takes it over with its pull request, and New branch, which cuts one from its tip; that new branch's Base branch is the one it came from (ADR 0178). Continue stays on offer when another worktree has the branch, and the daemon's refusal now says where: the Project's own folder, another Workspace, or the worktree's path. Duplicate branch is renamed New branch beside Open, and Use branch is renamed Continue.
- **Why:** the user asked for both choices after a pull request's Workspace came out on a fresh branch twice, because an old worktree still held its head. They also asked that the title band show the choice; with the new Base branch it reads "into <branch>" for a new branch and the pull request's base, with its PR band, for Continue. Making Continue the default even for a held branch costs one refused press, while the old silent fallback cost a Workspace the user didn't want.
- **How to undo:** `ensemblr-app`'s `model::create_from` (`Pick::Free`), `ui::create_from::buttons` and `strings::create_from`; the `BranchCheckedOut` words in `strings::failures`; `base` in `ensemblr-daemon`'s `workspaces::create::resolve`. About an hour.
- **ADR:** 0178.

### 2026-11-11 · Seven UI fixes: marks, title band, dock, previews (TSC-312)
- **Decision:** A merged pull request's mark is purple and a conflict has its own merge conflict icon (ADR 0165); a failing check keeps the crossed circle. Open in takes the PR band's corner radius, not the other way round. Closing a Workspace's last Shell closes the dock, whether from its tab, a command or `exit`. A Markdown preview of up to 800 lines scrolls its top and bottom room with the text; a longer one keeps the old virtualized list and its fixed room. A picture zooms with ⌘ or Ctrl and the wheel, or a pinch, up to 8× its fitted size; a drag or a plain scroll pans it once zoomed, and a double click fits it again.
- **Why:** the owner asked for each fix but left these details open. The band's radius is the larger one and keeps the corners inside it right. Laying out a whole long Markdown file on every scroll frame would risk the frame budget, and GPUI's text view keeps its padding outside the list it virtualizes. `exit` ends the last Shell as surely as its ×.
- **How to undo:** `ensemblr-ui`'s `status_mark` (`Tone::Merged`, `Shape::Conflict`) and `ensemblr-app`'s `model::workspace_mark`; `ui::open_in` and `ui::review::pr_band::corner`; `model::dock::last_shell_closed` and `state::dock`; `ui::review::markdown_preview` (`WHOLE_UP_TO`); `model::review::zoom` and `ui::review::code_surface::picture`. About an hour each.
- **ADR:** 0165.

### 2026-11-11 · Codex's `/` lists its skills, and `/<skill>` loads one
- **Decision:** a Codex session's slash commands are the enabled skills `skills/list` returns for its directory, each name once, read by the catalogue's probe and again at each session's start. A message line that starts with `/<name>` of one adds a `skill` input to `turn/start` or `turn/steer`; the text goes as typed. Codex's TUI commands (`/compact`, `/review`) aren't listed.
- **Why:** a new chat with Codex said "This agent hasn't listed any slash commands" while Claude Code's listed the same user's skills. The previous entry made a draft ask the daemon, but Codex's driver listed nothing at all. Skills are what Codex 0.167's app-server can list and load from a message; its TUI commands each need their own request and daemon handling.
- **How to undo:** `skills` and `Skill` in `ensemblr-codex`'s `options.rs`, `list_skills` and its two callers in `session.rs`, and `Translator::input` in `translate.rs`; half an hour.
- **ADR:** 0164.

### 2026-11-11 · A new chat's `/` lists its Harness's slash commands before its Session starts
- **Decision:** the daemon keeps the slash commands each Harness last listed: per Workspace from its live Sessions' init, and per Harness from the catalogue probe, which also lands in `harness_catalogue.commands` for the next run. A draft's `/` asks for them with `ChatTabRequest::ListCommands`, for its picked Harness, and asks again when that Harness changes. The per-Workspace lists live in memory and go when the Workspace is archived or deleted. An empty list from a Session never replaces a remembered one, as with models.
- **Why:** a new chat said "This agent hasn't listed any slash commands", so the user's skills (`/ponytail`) were out of reach until the first message. Starting `claude` in the Workspace to list them on the first `/` would cost a Harness start and run the user's SessionStart hooks, so a Workspace that has never had a Session shows the probe's user-level commands, and its project's own appear once a Session there has started.
- **How to undo:** `ListCommands` in `ensemblr-protocol`'s and `ensemblr-client`'s `chat_tab.rs`, the commands map in `ensemblr-daemon`'s `sessions/harnesses.rs` and its caller in `sessions/actor.rs`, `forget` in `workspaces/archive.rs`, and `list_commands` in `ensemblr-app`'s `state/chat/composer/popup.rs`; about an hour.
- **ADR:** none; it follows ADR 0002 and 0003 and the catalogue's Concierge ADR 0094.

### 2026-11-11 · A Workspace's name skips its pictures, and the title's rename reaches the app
- **Decision:** what names a Session and its Workspace from the first message reads `Message::own_words`, the text with every picture's chip taken out. That covers the tab title, the provisional name and the Text generation prompt. A file's or a folder's chip keeps its name, since the user mentioned it ("Fix the bug in lib.rs"). A message of pictures alone names nothing, and the next message does. `workspaces::retitle` publishes the Workspace after renaming it from the title.
- **Why:** a first message that opened with four screenshots named the Workspace "CleanShot 2026 11 11". The title renamed it a few seconds later in the daemon and in git, but `retitle` recorded the rename without publishing it, so the sidebar kept the screenshot's name until the app restarted. ADR 0152 already meant a pasted file never to name the branch. Its two steps (first message, then title) stay: naming from the title alone would leave the placeholder up for a minute or two whenever the fallback model is slow.
- **How to undo:** `Message::own_words` in `ensemblr-core`'s `message.rs`, its caller in `ensemblr-daemon`'s `sessions/open.rs`, and the `publish` line in `workspaces/names.rs`; a few minutes.
- **ADR:** none; ADR 0152 stands.

### 2026-11-11 · The dock's open tab hides its × until the pointer is on it
- **Decision:** a Shell's × in the dock shows only under the pointer or the keyboard, over its label's faded tail, on the open tab as on the others. Chat tabs already work this way. `tab_strip::close_room` and `Close::in_room`, which only the dock's open tab used, are gone.
- **Why:** on macOS the always-shown ×'s opaque box read darker than the translucent panel round it, and the owner asked for the chat tabs' behaviour.
- **How to undo:** `ensemblr-app`'s `ui/dock/bar.rs`, and the two items back in `ensemblr-ui`'s `tab_strip.rs`; half an hour.
- **ADR:** none.

### 2026-11-11 · A Workspace's Secrets notice can be hidden until the app restarts
- **Decision:** the Secrets notice over a Workspace's composer has a ×. It hides that notice, and every later one in that Workspace, for the rest of the app's run. The set lives in `AppState`, in memory; nothing reaches the daemon or disk.
- **Why:** the owner asked for "until next app launch", and memory clears on restart. The daemon sends the notice again at each launch, so a Workspace whose link gets fixed stops getting one.
- **How to undo:** `secrets_dismissed` in `state/app.rs` and `state/linear.rs`, and the × in `ui/integrations/secrets.rs`; a few minutes.
- **ADR:** none.

### 2026-11-11 · The daemon's children find Homebrew's and Nix's programs (TSC-330)
- **Decision:** the daemon's binary appends the install directories `ensemblr_harness` already searches for a Harness to the `PATH` every child gets: Homebrew's, Nix's per-user and system profiles, `/usr/local/bin` and the like. They go after the daemon's own entries, and empty entries are dropped.
- **Why:** on a Mac the launchd agent's `PATH` is `/usr/bin:/bin:/usr/sbin:/sbin`. The setup checks reported `gh` missing and signed out while it worked in every terminal, and every `gh` call the daemon made failed the same way. Asking the login shell for its `PATH` at start would also find programs only the startup files know (mise, `~/bin`), but it takes seconds, races the start's checks and the first `gh` calls, and runs the user's startup files in every daemon. Appending the directories is free and never shadows a program already on the `PATH`.
- **How to undo:** the `path` line in `ensemblr-daemon`'s `main.rs` and `with_install_directories` in `ensemblr-harness`'s `locate.rs`; a few minutes.
- **ADR:** none.

### 2026-11-11 · A Workspace's Base branch can change, and its open pull request follows (TSC-312)
- **Decision:** `SetBase` changes a live Workspace's Base branch to any branch that exists locally or on the remote, except its own, and leaves the worktree alone. When the stored pull request is open or a draft, the daemon first runs `gh pr edit <n> --base <branch>` and records the change only once that succeeds; a `gh` failure refuses `SetBase` and the base stays. The title band's chip and a new Change Base Branch… command open the picker. The protocol is at 18.
- **Why:** the plan didn't cover changing a base after creation. Changing it under an open pull request would split the diff, the ahead and behind count and the post-merge base sync between two branches. Retargeting won over refusing while a pull request is open, which would send the user to GitHub and back.
- **How to undo:** drop `Request::SetBase`, `review::retarget` and `fetch::pr_edit_base` in the daemon, `ReviewGh::PrEdit` in the protocol, and the picker and `ChangeBaseBranch` command in the app. About an hour.
- **ADR:** 0163.

### 2026-11-11 · Session summaries are saved in the Workspace and offered to new chats (TSC-312)
- **Decision:** each `set_summary` also writes `.context/summaries/<session id>.md` in the Workspace's worktree, one file per Session, and the answer names its `path`. `ChatTabRequest::ListSummaries` lists them newest first, and the composer offers them in its attach menu and as an empty chat's suggestions, without the chat's own Session's or one already in its draft. Saving is best effort.
- **Why:** a new chat started without what the Workspace's earlier chats had done, though their agents had written it down. A file under `.context/` attaches like any Workspace path, travels with a handover and stays out of git.
- **How to undo:** drop the daemon's `summaries` module and its call in `control/ops/conversation/record.rs`, `ListSummaries` and `SavedSummary` in the protocol, and the composer's summaries state and the menu and suggestion views in the app. Under an hour.
- **ADR:** 0162.

### 2026-11-11 · The PR band's hovers come from the shared state tokens (TSC-312)
- **Decision:** The PR band's chips and Continue take their hover and press from a new shared token, `ensemblr_ui::state::tint(hue)`: the hue at `LIT_ALPHA` (0.14) under the pointer and twice that pressed. `danger_tint` is now that token in the danger colour. Continue's press goes from 0.24 to 0.28 of the merged purple. The neutral primary on the PR band and the Missing banner takes its fills from `state::neutral_primary_fills`, at the same 90% and 80% as before.
- **Why:** `just check` failed on master: `ensemblr-ui`'s scan rejects a hover or press fill made outside `ensemblr_ui::state`, and these came in with #149 and #150. The PR band's hover was already the danger tint's strength, so one token covers both. The press now matches the danger tint's instead of keeping a third strength of its own.
- **How to undo:** bring back `HOVER_TINT` and `PRESSED_TINT` in `ui/review/pr_band.rs` and `PRIMARY_HOVER` and `PRIMARY_PRESSED` in `ui/review/parts.rs`, and teach the scan in `ensemblr-ui`'s `source_scan` an exemption. Under an hour.
- **ADR:** none.

### 2026-11-11 · All files lists again as entries come and go (TSC-312)
- **Decision:** All files follows a new review subscription, `SubscribeFiles`, while it shows. The daemon's watcher marks a batch when a file or folder appears, goes or is renamed in the root or in a folder git doesn't ignore, ignored entries included, and the subscription sends an update for each such batch and each rescan. The app lists the root and its open folders again on the subscription's first value and on every update. It also lists a folder again each time it opens, because a closed folder isn't kept current. All files no longer lists again when a change list arrives. The protocol is at 17.
- **Why:** the owner saw All files go stale until they left the Workspace and came back. It listed again only when a change list arrived while the tab showed, so it missed whatever happened while another tab showed, and it never heard of an entry git ignores (`target/`, `.context/`, `.env`), since those don't move a change list. The watcher already hears those events, so following them costs one subscription and no polling (ADR 0108). Nothing inside an ignored folder is watched (phase 10's watcher rule), so an open `target/` or `.context/` catches up on the next update from elsewhere in the worktree, or when it is opened again.
- **How to undo:** remove `Batch::entries` in `ensemblr-daemon`'s `watch` module, `SubscribeFiles` with its answer and update in `ensemblr-protocol`, the `Files` topic in `ensemblr-daemon`'s `review.rs`, `subscribe_files` in `ensemblr-client` and `follow_files` in `ensemblr-app`'s `state/review/follow.rs`, then bring back the relist in `receive_changes`. About an hour.
- **ADR:** none.

### 2026-11-11 · Sub-agent tab groups and the Agents panel (TSC-312)
- **Decision:** A sub-agent's tab closes when it is Idle or Failed, not only Idle; a working one can't be closed by the user, and an icon-only tab has no × at all (open it, then close it). The Agents tab sits first in the right panel, counts the Workspace's open Sessions, and lists the recently closed ones the Closed tabs list holds. A narrow panel keeps the shown tab's label and shows the others as icon and count. The old app's look came from its guide and screenshots (`docs/guide/09-agent-control.md`, `images/09-agents-panel.png`), not its `src/`, although the user offered the code (ADR 0103).
- **Why:** a failed sub-agent runs nothing, so nothing is lost by closing it; a × over a 38 px icon turns most clicks meant to open the tab into closes. Agents first follows 0.2's order; the count of open Sessions is the cheapest number that matches what the panel shows.
- **How to undo:** `model::chat::tabs::closable` and `ui/chat/tabs/tab.rs` for the close rule; `model::review::PanelTab::ALL` and `model::review::strip` for the order and the fit. Under an hour each.
- **ADR:** 0160.

### 2026-11-11 · Phase 8 (TSC-320), the queue's strip
- **Decision:** A message sent while a turn runs stays out of the timeline until the daemon answers. A queued one shows there only after the timeline has seen it in the queue and then seen it leave. The strip's rows reorder by dragging a grip; the Move up and Move down buttons are gone. Each row gets Send now, which takes the message out of the queue (`EditQueue`) and then sends it as a Steer under the prompt id it was queued with, so it starts a turn when none runs.
- **Why:** the owner saw a queued message flash in the timeline before it reached the strip, and asked for drag handles and a Send now button. The app can't predict a Queue: Codex turns a Steer it can't take into one, and the daemon's answer and the queue's detail reach the app by different paths. Hiding the message until the daemon answers covers both cases. The daemon records a steered prompt before it answers, so a steered message shows no later than before. Send now uses two existing calls, so the protocol doesn't change, and it takes the message out of the queue first so a turn that ends in between can't send it twice. Reordering is drag only, like the tabs and the sidebar, so the keyboard can no longer reorder the queue.
- **How to undo:** `ensemblr-app`'s `model::chat::echo` (`EchoState::Deciding`, `Echo::shows`), `state::chat::timeline::echoes` (`listed`), `state::chat::composer::send` (`first_state`, `move_queued`, `send_queued_now`) and `ui::chat::composer::queue`. About an hour.
- **ADR:** none.

### 2026-11-11 · A Workspace's PR mark agrees with the PR band (TSC-312)
- **Decision:** The sidebar's pull request mark takes the band's colours (amber while checks run, green when ready, red for failing checks or conflicts) and learns GitHub's conflicts through a new `PrPill::Conflicting`. A row shows only what GitHub knows. Uncommitted files and unpushed commits show in the band, which now says so in words and offers Update PR as its action. The band's Checks view is sent again on every worktree change while it shows. An open pull request whose merge GitHub hasn't worked out is asked about every 30 seconds instead of every two minutes.
- **Why:** the owner reported a ready pull request drawn yellow beside a green band, a conflict the sidebar didn't show, and rows that only caught up once opened. Showing the worktree's own state on every row would cost a status walk per Workspace per file change, and showing it only on the open row would make rows change colour on a switch. ADR 0159 has the options.
- **How to undo:** `ensemblr-core`'s `review::pr` (`PrPill::Conflicting`, `unsettled`, `TierFacts::unsettled`), `ensemblr-daemon`'s `review::github::worktree_changed`, `ensemblr-app`'s `model::workspace_mark` and `model::review::checks` (`BandWords`, `Next::Update`). About an hour.
- **ADR:** 0159.

### 2026-11-11 13:00 · Phase 12 (TSC-324), focus requests
- **Decision:** An agent's `open_tab`, `focus_tab`, `focus_dock_tab` and `focus_panel`, and the Checks pull after a comment op, act only in the Workspace on screen; for any other Workspace the app drops them and leaves the user where they are. The Concierge Bridge's `focus_workspace` and `create_workspace` still select their Workspace. The daemon still answers `focused: true` whenever an app is connected.
- **Why:** the user asked that an agent never switch them to another Workspace, since they may be typing. A dropped request loses nothing the user needs: the agent's work is in that Workspace when they go there. Concierge's two ops exist to show a Workspace the user asked Concierge for, so they keep switching. The daemon can't tell what the app shows (ADR 0105), so its answer stays as it was.
- **How to undo:** `bring` in `ensemblr-app`'s `ui/control/focus.rs`. Minutes.
- **ADR:** none.

### 2026-11-11 12:30 · Phase 9 (TSC-321), the dock's redesign
- **Decision:** While a Shell runs a program in its foreground (`bun`, `vim`), its tab shows that program's name; otherwise it is "Terminal N", where N is its place among the Shells. The daemon checks the PTY's foreground job every 500 ms with one `ioctl` and reads the name only when the job changes, from `/proc/<pid>/comm` on Linux and `/bin/ps` on macOS. It sends the name as `TerminalInfo::command`. The title a program sets moves to the tab's tooltip. A Shell whose program exits closes its tab and forgets its saved scrollback; a Shell that couldn't start keeps its tab. Once a Workspace has had a Shell, the default Terminal tab no longer starts one by itself.
- **Why:** the user asked for VS Code's naming, and for a closed terminal to lose its tab with the numbers closing up. VS Code names an idle shell after the shell itself; "Terminal N" stays here so the numbers the user asked about still show. An exit code can't tell a crash from `exit` after a failed command, so every exit closes the tab.
- **How to undo:** `foreground_loop` and `pty::process_name` in `ensemblr-terminal`, `registry::on_status` in `ensemblr-daemon`, `model::dock::tabs` and `state::dock::sync` in `ensemblr-app`. About an hour.
- **ADR:** none.

### 2026-11-11 12:30 · Phase 9 (TSC-321), the dock's redesign
- **Decision:** Open :PORT moves from the Run header into the bar, outlined beside the run button. The Run header loses Start and Restart, since the run button starts and stops the script. New Terminal sits right after the last tab. Script headers are 28 px tall like the bar, with 24 px controls whose right edge lines up with the bar's. Dragging the dock's edge below half its least height (80 px) collapses it and keeps its height for next time.
- **Why:** the user asked for Open in the bar in the run button's style, no second Start or Restart, a visual pass over the dock, and a drag to the bottom that collapses it. VS Code's panel also snaps closed at about half its least height.
- **How to undo:** `ui/dock/bar.rs`, `ui/dock/pane.rs`, `model::layout::dock_dragged` and `ui/main_window/panels.rs` in `ensemblr-app`. About an hour.
- **ADR:** none.

### 2026-11-11 · Only a chat the user talks to asks for attention (TSC-312)
- **Decision:** A sub-agent waiting for an approval or an answer lends its Workspace Working, not Needs you, and raises no notification. A sub-agent's own tab keeps its working, needs-you and failed marks and loses only the unread dot and the Finished check. A chat at depth 0 that is waiting for the user or failed shows the dot too, as long as it has something unread.
- **Why:** the user asked for "no notifications, dots or anything else" from sub-agents, and for attention when an agent asks, finishes or fails. A sub-agent's request does wait on the user, but the request named no exception. The tab's own mark describes the tab the user is looking at, so hiding it would misreport that tab.
- **How to undo:** the `depth > 0` arms of `mark` in `ensemblr-daemon`'s `hub/activity.rs` (map a sub-agent's waiting states back to Needs you), and the `depth > 0` skip in `ensemblr-app`'s `app/notify/sessions.rs`. Ten minutes.
- **ADR:** 0158.

### 2026-11-11 · The merge dialog opens at its summary's size (TSC-312)
- **Decision:** While GitHub is asked, the merge dialog lays out its summary as it will look. The title, the pull request's title and its branch come from the Checks tab behind it. Checks, Comments, Todos, the After merging lines and the methods show flat bars. The footer has the spinner and "Asking GitHub what a merge would do…" where the override goes, then Cancel, and Merge switched off. After merging gets three bars, and a fourth when the Workspace links an issue. Before, the dialog opened one line tall, then grew and re-centred when the summary arrived.
- **Why:** the user called the jump sloppy and offered two fixes: a loading cover like the one archiving shows, or a loading state at full size. The design language's Loading row already asks for the final layout with flat bars and no layout shift. A cover would have needed a second surface and new state in the panel, and the dialog asks again inside itself after a push (`head_moved`), so it needs a loading state either way. Blockers are unknown until GitHub answers, so a blocked pull request still grows by the height of its blockers' box.
- **How to undo:** `waiting_summary`, `waiting_picker`, `asking` and the `Preparing` arm of `MergeDialog::render` in `ensemblr-app`'s `ui/review/dialogs.rs`, and the `review-merge-preparing` scene. Ten minutes.
- **ADR:** none.

### 2026-11-11 · A Projects header below the pinned group, and Nix highlighting (TSC-312)
- **Decision:** The sidebar lists a Projects header above the first Project, drawn like Pinned's with a folder icon, but only while the pinned group is listed, a filter's result included. With nothing pinned, the Projects start the list as before. The header takes no keyboard stop. Nix files (`.nix`) are coloured in diffs and previews, and so are `nix` blocks in answers, by `tree-sitter-nix` 0.3 (MIT), which `ensemblr-ui`'s `code-grammars` registers with gpui-component's language registry. A derivation's `''…''` phases and scripts are coloured as bash. `flake.lock` stays JSON.
- **Why:** the user asked for the header to set the Projects apart from the pinned Workspaces. With no pinned group there is nothing to set apart, and the row would only push the list down. gpui-component bundles no Nix grammar, but its registry takes one at run time, so it needs no fork.
- **How to undo:** `Row::ProjectsHeader` in `ensemblr-app`'s `model/sidebar.rs` (to show it always, drop the `pinned_listed` test), its arms in `ui/sidebar/rows.rs` and `ui/sidebar/keys.rs`; `register_grammars` in `ensemblr-ui`'s `highlight.rs`, the `nix` line in `model/review/language.rs` and the `tree-sitter-nix` dependency. Fifteen minutes.
- **ADR:** none.

### 2026-11-10 · Read-only sub-agent tabs, Promote, follow-ups that steer, the Delegation settings (TSC-324)
- **Decision:** "Sub-agents are read-only" is read as the tab, not the agent's tools: a Manager's or a Leaf's tab has no composer, and its tools stay as phase 12 set them, so a Builder sub-agent still writes. Promoting stops the sub-agent's running turn and restarts its Harness as a root on the next message. Its own sub-agents stay its own. `send_follow_up` steers every target, not only sub-agents. The on-request block is advisory and skips AFK turns. "Don't restrict the amount of sub-agents" removes the lifetime cap per tree by default, and keeps the depth bound and the 10 spawns a minute as the guard against a runaway agent; a cap set in config.json still holds. The copied schema in `apps/ensemblr/schemas/` still says 0.2's default, 20.
- **Why:** the user's message pairs "read-only" with "composer disabled; they can only see the context and the model". A Harness's token and playbook are fixed at launch, so a promotion that kept the process would leave the agent refused the spawn ops. 0.2's follow-up submits to a running conversation whatever its role. The user had 0.2's source read for this work, as an exception to ADR 0103's docs-only rule; nothing was ported from it.
- **How to undo:** `depth` on `SessionSummary`, `PromoteSession` and `SessionPromoted` across `ensemblr-protocol`, `ensemblr-core`, `ensemblr-daemon`'s `sessions::edit` and the actor's `Retire`; `SendHow::Steer` in `control/ops/conversation/wait.rs`; `on_request_block` in `ensemblr-policy`; `ControlConfig::default`'s `spawns_per_tree` and the playbooks in `ensemblr-control/src/playbook/`; the app's sub-agent strip and role picker. About half a day.
- **ADR:** 0157.

### 2026-11-10 · Changes and All files rows get 0.2's Keep Open and Open in ▸ (TSC-312)
- **Decision:** A Changes row's menu is now Open Diff, Keep Open; Attach Diff to Chat, Attach to Chat; Open File, Open in ▸, Copy Path; Mark Viewed; Discard Changes…. An All files row's is Open File, Keep Open; Attach to Chat; Open in ▸, Copy Path. A folder leaves out Open File and Keep Open. Items carry 0.2's icons. Keep Open opens the row's diff or file, then keeps its tab. It shows no ⇧⌘O, because that chord keeps the preview in front, not the row. Open in ▸ lists every Open in target and opens the row's path there: an editor gets the file, a terminal or a file manager the folder the path is or sits in, else the Workspace's folder. An editor given a deleted file gets the folder it sat in, because `open -a` on the Mac fails on a missing file. The target picked becomes the primary, as it does from the title band. `SettingsRequest::OpenIn` has a `path` now, and the protocol is at 16.
- **Why:** the user asked for 0.2's row menus and sent screenshots of them. 0.2's guide says only that a row offers Attach (diff) to chat and Discard, so the rest follows the screenshots. The items 0.2 lacks stay (Open File and Attach to Chat on a change, Mark Viewed, Discard), and Discard moves last because it destroys work. The submenu shows no 1 to 9 keys, since those are bound only in the title band's menu. Launching from the app would have skipped the daemon's launch environment and primary, so the daemon takes the path.
- **How to undo:** the places of `KeepPreviewTabOpen`, `OpenFile`, `CopyPath`, `ToggleViewed` and `DiscardFile` in `command/review.rs`; `ui/review/menus.rs`; `keep_open` in `ui/review/commands.rs`; `path_submenu` in `ui/open_in.rs`; `path` on `OpenIn` in `ensemblr-protocol` and `ensemblr-client`, and `place` in `ensemblr-daemon/src/open_in.rs`. About an hour.
- **ADR:** none.

### 2026-11-10 · Linear's logomark in the nav and in Create from (TSC-312)
- **Decision:** The sidebar's Linear row shows Linear's logomark instead of Lucide's `list-checks`, as the user asked. Linear issues in Create from show it too, beside GitHub issues' GitHub mark. The file is Simple Icons' (CC0-1.0) with its path untouched. Its viewBox is widened to 30 so the disc spans about 19 of Lucide's 24 units, and it takes its neighbours' muted tint.
- **Why:** the user's request overrides the 2026-11-07 choice below. Linear's brand page asks that its files not be altered and prefers monochrome use, so the path stays as drawn and the tint is one colour. The Claude and Codex marks already sit in the same Apache-2.0 tree. Rendered beside Board and History at 16 px, the unpadded disc looked larger than both; a 3-unit pad matched them. Create from's `list-checks` stood in for the same missing logo, so it changed with the nav's.
- **How to undo:** `crates/ensemblr-ui/assets/icons/linear.svg`, its `EXTRA` entry in `crates/ensemblr-ui/src/assets.rs`, and the `icons/linear.svg` paths in `ui/sidebar/nav.rs` and `ui/create_from.rs`. Minutes.
- **ADR:** none.

### 2026-11-10 · A Project header's settings and Create from… on hover (TSC-312)
- **Decision:** While the pointer or the keyboard is on a Project header, two buttons show before its +: Repository settings (gear) and Create Workspace from… (link), as in 0.2. They sit on the header's hover fill, which fades in over the name's end and the count the way a Workspace row's pin and menu do, so a header at rest looks as it did. A header the keyboard is on now takes the hover fill, as a Workspace row does. The + stays visible at rest.
- **Why:** the user asked for 0.2's hover buttons back and sent a screenshot of them. Laying the buttons out in the header's row would have pushed the folded count away from the name and shortened every name at rest. The link icon matches the screenshot; the header menu's Create from… item keeps its branch icon.
- **How to undo:** `apps/ensemblr/crates/ensemblr-app/src/ui/sidebar/header_actions.rs` and its call in `project_header` in `rows.rs`. Ten minutes.
- **ADR:** none.

### 2026-11-10 · The daemon's git and gh use the login shell's SSH agent (TSC-312)
- **Decision:** The daemon asks the user's login shell for `SSH_AUTH_SOCK` and `SSH_AGENT_PID` once, when it starts. Every git, gh and archive process it starts then gets them, and so do the terminals unless a layer sets its own. If the shell names no socket, the daemon's agent stays.
- **Why:** the app's systemd unit starts the daemon with the desktop session's agent. On a NixOS machine with gpg-agent's SSH support that is gpg-agent, which asks for the key's passphrase whenever its cache expires, while the shell's agent (keychain) holds the key unlocked and the Sessions and terminals already use it. Creating a Workspace, pushing or syncing the base after a merge could each bring up a pinentry dialog, and `NO_ASKPASS` can't stop it because the dialog is the agent's. Ensemblr 0.2 ran its own git and gh with the login shell's environment. Copying that whole environment was the other option, but it would also bring the shell's `GIT_*` variables into the daemon's git.
- **How to undo:** `adopt_login_agent` and `ssh_agent` in `apps/ensemblr/crates/ensemblr-daemon/src/spawn.rs`, the call in `daemon.rs`, `Config::ssh_agent`, and the `agent` parameter of `build` in `terminals/env.rs`. Half an hour.
- **ADR:** none.

### 2026-11-10 · Archiving stops the Workspace's agents (TSC-312)
- **Decision:** Archiving or deleting a Workspace stops its Sessions' Harnesses without closing them, cancels its compute-queue jobs, and only then removes the worktree. An agent mid-turn loses that turn and resumes after a restore.
- **Why:** `short-names` broke because its agent's build kept writing `target/` while git removed the worktree. Refusing to archive while an agent works would block archive-on-merge, which runs when a merge is noticed; closing the Sessions would end every chat tab of a restored Workspace.
- **How to undo:** `quiesce` in `apps/ensemblr/crates/ensemblr-daemon/src/workspaces/archive.rs`, `sessions::stop_workspace` and `compute_queue::workspace_closed`. About half an hour.
- **ADR:** 0154.

### 2026-11-10 · Continue moves the card back and allows adopted Workspaces (TSC-312)
- **Decision:** A merged PR's band offers Continue and Archive… (ADR 0156). After Continue, a card in Done moves to In progress; an adopted Workspace may continue and stays marked Adopted; a base that can't be fetched forks the successor from `HEAD` with a notice.
- **Why:** 0.2's guide doesn't say where the card goes or whether adopted Workspaces continue. A continued Workspace is being worked on again, so Done would be wrong; refusing adopted ones would leave them with Archive only, and keeping them Adopted means Ensemblr never deletes the successor it cut.
- **How to undo:** `apps/ensemblr/crates/ensemblr-daemon/src/workspaces/successor.rs`. About fifteen minutes each.
- **ADR:** 0156.

### 2026-11-10 · The PR band lives in the title band, with a neutral action (TSC-312)
- **Decision:** The PR band moved from above the right panel's tabs into the title band, and every action button on a tint (the band's, the Missing banner's Restore) is the neutral primary instead of the accent blue. Green and red tints stay at 12%; merged purple takes 0.2's 18%.
- **Why:** the owner disliked the misaligned tab strips and the blue button on green, and asked for a taste pass. At 18% the light red text falls to 4.43:1, under the 4.5:1 minimum.
- **How to undo:** `apps/ensemblr/crates/ensemblr-app/src/ui/review/pr_band.rs` and `ui/main_window/title_band.rs`. An hour.
- **ADR:** 0155.

### 2026-11-10 · "Agents working" means inside a turn (TSC-312)
- **Decision:** The PR band shows a spinner instead of its action while one of the Workspace's Sessions is starting, running, or waiting for an approval or an answer. A plan waiting for review doesn't count, and Archive… in the menu stays usable.
- **Why:** 0.2's docs don't say which states hold the button. A plan waiting for review is the agent waiting for the user, who may well want to merge or archive instead.
- **How to undo:** `in_turn` in `apps/ensemblr/crates/ensemblr-app/src/model/workspaces.rs`. Five minutes.
- **ADR:** 0155.

### 2026-11-10 · A mode switched on mid-turn reaches the turn (TSC-323)
- **Decision:** When the user switches AFK or Plan Mode on while a turn runs, the daemon steers that mode's blocks into the turn (`ensemblr_policy::brief::switched_block`), after a line saying they hold for the work in hand. Switching a mode off sends nothing, and so does switching one on while no turn runs: the next turn's preamble carries it, as before.
- **Why:** in the Workspace `short-names` the user switched AFK on mid-turn, right after answering a question. The blocks rode only on a turn's start, so the agent finished that turn without the delivery loop (no review, no commit, no pull request) until the user typed "Create PR". Ensemblr 0.2's ADR 0060 has the gate read the mode live, which the gate here already does, and says nothing about telling a turn that runs. The other option, a queued follow-up turn, would add a turn the user never sent. A Harness that can't take a Steer at that moment (Codex in some turns) gets the blocks at its next turn.
- **How to undo:** drop `tell_turn` in `apps/ensemblr/crates/ensemblr-daemon/src/sessions/modes.rs`, `Command::Brief` and `Actor::brief` in `sessions/actor.rs`, and `switched_block` in `ensemblr-policy`. About twenty minutes.
- **ADR:** none.

### 2026-11-10 · Colourful file type icons (TSC-312)
- **Decision:** File type icons are Material Icon Theme's (MIT), logos included, drawn in their own colours in both apps, in place of ADR 0146's muted Lucide glyphs.
- **Why:** the owner asked for a more colourful pack like Ensemblr 0.2's and was away. 0.2's tree looks like vscode-icons, whose icons are CC BY-SA and whose brand icons have terms it doesn't list; Material is MIT throughout and close to that look. Showing a technology's logo beside its own files is how every editor's file icons use those marks; ADR 0146 asked for each mark's policy to be checked, and that wasn't done one by one.
- **How to undo:** restore `crates/ensemblr-ui/src/file_icon.rs` and the Lucide SVGs from before this change, drop `assets/file-icons/`, and turn `FileIcon` and `Glyph` back into `IconName` at the callers. About two hours.
- **ADR:** 0153.

### 2026-11-10 13:40 · Live sidebar stats (TSC-312)
- **Decision:** The daemon watches every live Workspace from its own start, or from the Workspace's creation or restore, until the worktree goes. Before, it watched only the Workspaces a detail subscriber had open. This reverses phase 4's "one watcher per open workspace, dropped when it closes". A Workspace nobody has open still waits for one of two turns before a full recompute.
- **Why:** the owner saw the sidebar's `+a −r` move only for the Workspace on screen. The others kept the stats worked out once while their agents went on editing. Watching them also hands a push from any Workspace to the PR monitor at once, so the git mark follows. The other option was a recompute after each agent tool call, which would miss terminal edits and pushes and run a full status per call. The cost is one inotify watch per directory git doesn't ignore in each worktree: about 600 for this repository, against a default limit of 524,288 on current kernels, and one FSEvents stream per worktree on macOS. A commit shows under every Workspace's `refs/heads` in the Project, so each of them recomputes, two at a time.
- **How to undo:** `Worker::step` and `started` in `ensemblr-daemon`'s `live.rs`, and its call in `ops::started`. About an hour.
- **ADR:** none; ADR 0108's rules on bounded watching still hold.

### 2026-11-10 13:40 · Sidebar row gap (TSC-312)
- **Decision:** Workspace rows in the sidebar sit 6 px apart, 2 px more than the shared nav row's gap, which Board, History and both Settings navs keep.
- **Why:** the owner asked for the gap between Workspaces to be a notch bigger. The next step on the spacing scale, 8 px, would double it.
- **How to undo:** `WORKSPACE_GAP` in `ensemblr-app`'s `ui/sidebar/rows.rs`. Minutes.
- **ADR:** none.

### 2026-11-10 13:20 · Backlog cards (TSC-326)
- **Decision:** An issue card's first line ends with where the issue comes from: "Linear · <project>", its team key when it has no project, or "GitHub · <repository>" without the owner, so it stays whole on a narrow card. The card no longer names the repository or counts the repositories that take it ("28 repositories").
- **Why:** the user couldn't tell a Linear card from a GitHub one, or which Linear project it belonged to, and the count said nothing when every repository takes every issue. Linear's team name isn't fetched and the key already starts the identifier, so the project comes first. A Linear logo in the lead was the other option, but the icon set has none and the lead already shows the issue's state.
- **How to undo:** `strings::integrations::trackers::origin` and `face` in `ui/board/issue.rs`; minutes.
- **ADR:** none.

### 2026-11-10 13:20 · Backlog cards (TSC-326)
- **Decision:** Dragging an issue that several repositories take to a working well, or choosing Create Workspace from Issue… on one, opens a small dialog listing only those repositories, with Cancel and Create. No repository is chosen until the user picks one. The Issues dialog with its search, Assignee filter and issue list opens from New Workspace from Issue, and for an issue one repository takes.
- **Why:** the user asked for a repository selector and nothing else. Preselecting the first of many repositories would let Create put the Workspace in an arbitrary one.
- **How to undo:** `ui/integrations/trackers/repository.rs` and `choose` in `ui/integrations/trackers.rs`; an hour.
- **ADR:** none.

### 2026-11-10 · Pictures in the code surface (TSC-312)
- **Decision:** A picture file (png, jpg, gif, webp, bmp, svg, tiff, ico) opened from a chip, All files or Changes shows as its picture, shrunk to fit and never enlarged. An SVG file gets Markdown's Preview and Source switch. A binary picture's diff shows the worktree's picture under the sizes notice. A commit's diff, a deleted picture and an SVG's diff show as before. A pasted picture's chip now shows its file's name (`ensemblr-paste-<pid>-<n>.png`), which is also the name the store keeps and the preview tab's title. It used to say "Pasted image.png".
- **Why:** the user asked for it, which replaces phase 10's rule that images render only inside the Markdown preview. The app draws the file at the path the daemon resolved, as the Markdown preview does. A commit's side and a deleted side are blobs the daemon doesn't hand over, so they get no picture without a protocol change.
- **How to undo:** `CodeDoc::picture` and `load::pictured` in `state/review/code_doc/`, `picture` in `ui/review/code_surface.rs`, the toolbar's `picture` flag in its header, and `attach_picture`'s token name. About an hour.
- **ADR:** none.

### 2026-11-09 · Changes and Checks look (TSC-312)
- **Decision:** The Checks tab's status band (pull request chip, state, next action) is the tab's pinned head, not a band above the right panel's tab strip as in Ensemblr 0.2.
- **Why:** the right panel's tab strip shares one 36 px row with the chat tabs, and the pull request's feed is followed only while Checks shows; a band on every tab would poll `gh` for Workspaces nobody is looking at. The title band (design language §3.2) was the other home, but it changes every view's chrome.
- **How to undo:** move `rows::pull` out of `ChecksTab` into `RightPanel` above the strip and follow the checks feed on every tab. About half a day.
- **ADR:** 0150.

### 2026-11-09 · Changes and Checks look (TSC-312)
- **Decision:** A modified file's square mark is muted, and a pull request whose checks are running has no tint, where 0.2 drew both amber. Ready and merged tint green, failing red.
- **Why:** ADR 0138 keeps yellow for agents; an amber mark in the file list would read as needs-you.
- **How to undo:** `parts::change_mark` and the band's tint in the Checks rows; minutes.
- **ADR:** 0150.

### 2026-11-09 · Changes and Checks look (TSC-312)
- **Decision:** The Changes rows lose their Viewed checkbox; a viewed row dims to half opacity with a tick, and under the pointer its end becomes one 28 px button that marks it viewed or not. The "N of M viewed" count is gone, and viewed rows keep their place instead of sinking to the bottom as in 0.2.
- **Why:** 0.2's rows have no checkbox; 0.2 set Viewed from the diff, which this app's diff header doesn't offer yet, so the row keeps one mouse affordance. Sorting on toggle would move the row out from under the pointer.
- **How to undo:** `ensemblr-app`'s `ui/review/changes/row.rs` and `changes/tools.rs`; an hour.
- **ADR:** 0150.

### 2026-11-09 · Changes and Checks look (TSC-312)
- **Decision:** Rows stay 28 px (0.2: 32), line counts are 12 px mono (0.2: 11), and the row's renamed-from note is dropped.
- **Why:** the app's tests hold every control to a 28 px hit floor, every gap to the spacing scale and no text under 12 px; the design language sets file rows at 28. The diff header still names a rename's old path.
- **How to undo:** the sizes in `ui/review/changes/row.rs`; minutes, plus the tests' floors.
- **ADR:** 0150.

### 2026-11-09 · Changes and Checks look (TSC-312)
- **Decision:** The Checks tab follows 0.2's section order: the pull request, Git status, Conflicts, Checks, Comments, Your todos. The "Not in this merge" callout and the folded Details (branch and preview) become the always-open Git status section, with Commit and push or Push on the line they act on.
- **Why:** the owner asked for 0.2's look, and the order is most of it. Failing checks no longer lead the list, but the status band above it names a failing pull request and offers Fix errors.
- **How to undo:** `model::review::checks::rows` and its tests; an hour.
- **ADR:** 0150.
### 2026-11-09 · Infisical and the keyring (TSC-312, phase 14)
- **Decision:** A keyring that fails to open is opened again by the next call that needs it (every 2 s at most, a locked one every 60 s or when the user clicks Check again), instead of staying unavailable until the daemon restarts. A Machine Identity that can't read its client secret shows Keyring unavailable or Client secret missing, two new `InfisicalProblem`s (protocol 15), never Client credentials refused. Each fresh login, not only Check again, updates the row.
- **Why:** the daemon starts with the session, and on KDE it asked before ksecretd answered. The one failed open stuck until restart, and every Infisical login then read as Infisical refusing the credentials. The keyring's module says nothing polls (ADR 0108), so retrying on demand won over a background retry loop. A dismissed unlock prompt shouldn't come back at every launch, which is why a locked keyring gets the longer wait.
- **How to undo:** `ensemblr-daemon`'s `integrations/keyring.rs` (`reopened`, `attempt`, `lost`), `integrations/infisical.rs` (`Trouble`) and `infisical/account.rs` (`record`), plus the two variants in `ensemblr-protocol`; about an hour.
- **ADR:** none; ADR 0125's decision stands.

### 2026-11-09 · Infisical's API (TSC-312, phase 14)
- **Decision:** The client lists only projects whose `type` is `secret-manager` (or none, on an older instance), falls back from `/api/v1/projects` to `/api/v1/workspace` on a 404, and asks for imports explicitly (`includeImports` on v4, `include_imports` on v3).
- **Why:** Infisical's API reference gives v3's `include_imports` a default of `false`, so the v3 fallback dropped imported secrets. `/api/v1/projects` also lists KMS, certificate and PAM projects, which hold no secrets, and instances older than that route only have `/api/v1/workspace`.
- **How to undo:** `ensemblr-infisical`'s `client.rs`, a few minutes.
- **ADR:** none.

### 2026-11-09 · Sidebar Workspace rows like 0.2's (TSC-312)
- **Decision:** A sidebar Workspace row is laid out as Ensemblr 0.2's was. Line 1 has the mark, the name cut to one line with an ellipsis, the unread dot, and the change stats `+a −r` in the diff's green and red at the line's end. Line 2 has the branch in the secondary ink, or another Machine's lease while one holds the Workspace. A long name no longer takes both lines, and the agent's last line moves to the name's tooltip, under the whole name. The pin and menu sit on the row's own fill, which fades in over the ends of both lines, so under the pointer they cover the stats and the end of the branch. The lines no longer keep an empty 60 px gutter for them. A row the keyboard is on takes the hover fill. Below a 252 px sidebar the stats leave the row, as §3.5 of the design language already said. The mark's icons and colours, the Project headers and the Board card are unchanged.
- **Why:** the owner asked for rows closer to 0.2's and sent screenshots of both apps. For this change the owner allowed reading 0.2's `src/` (`workspace-sidebar-item/`), which ADR 0103 otherwise forbids. Only the visual layout came from it: what each line shows, the stats' colours and where they sit. The GPUI code is new. The mark keeps ADR 0138's colours (blue only for Needs you, muted git states) instead of 0.2's green pull request icon, since the screenshots don't ask to reopen that ADR.
- **How to undo:** `workspace_row`, `title_line`, `second_line` and `glyphs` in `ensemblr-app`'s `ui/sidebar/rows.rs`, and `change_stats_in_color` in `ui/review/parts.rs`. The width check for two-line names was `ui/sidebar/fit.rs`, deleted here. About an hour.
- **ADR:** none.

### 2026-11-09 · Sidebar Workspace rows like 0.2's (TSC-312)
- **Decision:** A Project header shows its Workspace count only while it is folded and the count isn't 0. An unfolded header and a folded empty one show no number.
- **Why:** the owner asked for the count only on folded Projects, after a screenshot of a column of headers each reading 0. Unfolded, the rows show how many there are. A folded empty Project hides nothing, so its 0 would be the same noise.
- **How to undo:** the `.when(facts.collapsed && count > 0, ..)` in `project_header`, `ensemblr-app`'s `ui/sidebar/rows.rs`. Minutes.
- **ADR:** none.

### 2026-11-09 · rusqlite 0.41 for RUSTSEC-2026-0459
- **Decision:** `rusqlite` moves from 0.40.2 to 0.41.1, which brings `libsqlite3-sys` 0.39.1 and bundled SQLite 3.54.1. It ships on the sidebar branch (#118) because the owner asked for that pull request's CI to pass.
- **Why:** `cargo deny` started failing on RUSTSEC-2026-0459 (SQLite before 3.54.0 can return uninitialized page-cache memory for a crafted database and `-wal` pair), so `just ci` was red on master too. 0.41 is the first release with the patched SQLite. No code changed: the six pragmas the code sets are all on SQLite's `pragma_list`, which 0.41 now checks.
- **How to undo:** revert the `rusqlite` line in `Cargo.toml` and its two `Cargo.lock` entries. Five minutes, but `cargo deny` fails again.
- **ADR:** none.

### 2026-11-09 · Sidebar drag reorder (TSC-312)
- **Decision:** A Project header or Workspace row dropped on another takes that one's place: dropped on one below it, it lands after it, and on one above it, before it. The target shows a 2 px `drag.border` line on that edge. Pinned Workspaces keep their own order (`pinned_order` in the layout file), and they drag and move with ⌥↑ and ⌥↓ inside the pinned group only. A drag never pins or unpins a Workspace, or moves it to another Project.
- **Why:** the owner reported that Projects couldn't be reordered by drag. The old drop always put the dragged item before the target, so a drag one place down did nothing and the last place was out of reach. Pinned rows couldn't be dragged at all. Placing by which half of the target the pointer is over, as the Board does, would need view state updated on every pointer move. Taking the target's place reaches every slot with the drop alone.
- **How to undo:** `placed` and `keep` in `ensemblr-app`'s `model/sidebar.rs`, and `landing` in `ui/sidebar/rows.rs`. About half an hour.
- **ADR:** none.

### 2026-11-08 · Board and issue marks (TSC-312)
- **Decision:** An issue in a `started` state whose name contains "review", in any case, wears In review's green check; every other `started` state wears In progress's yellow ring.
- **Why:** the owner asked issues to wear the Board's column marks, and Linear has no review type: "In Review" is a `started` state, the one agents move issues to.
- **How to undo:** `issue_shape` in `ensemblr-app`'s `model/issue_mark.rs`, a few minutes.
- **ADR:** 0148.

### 2026-11-08 · Board and issue marks (TSC-312)
- **Decision:** Todo (Linear's `unstarted`) takes the circle round a dot that started issues wore, and the Linear view's state filter lists Linear's own state names. The issue a jump or a click opened stays in the list though the filters leave it out.
- **Why:** the owner's screenshot gives In progress the empty circle and has no Todo column; leaving Todo's empty circle would set it apart from In progress by colour alone (ADR 0138). A filter by workflow type couldn't separate In Progress from In Review. Keeping the open issue listed is what lets a jump scroll to it without changing the user's filters.
- **How to undo:** `IssueShape::asset` in `crates/ensemblr-ui/src/status_mark.rs`; `LinearModel::shown` in `ensemblr-app`'s `model/linear.rs`. Under an hour.
- **ADR:** 0148.

### 2026-11-07 · Text generation model (TSC-312)
- **Decision:** The Text generation model titles Sessions only. Ensemblr asked no model for text before: tab titles and Workspace names came from the first line, and nothing wrote commit messages, pull request bodies or summaries. Workspace names keep coming from the first line.
- **Why:** the brief asked to cover every existing generated-text path and invent none. The owner asked for chat titles from a separate model, so a title is the one new path.
- **How to undo:** drop the `titles::generate` call in `ensemblr-daemon`'s `sessions/naming.rs`.
- **ADR:** 0147.

### 2026-11-07 · Text generation model (TSC-312)
- **Decision:** With no small model on any ready Harness, no model is asked and the first line stays. The Session's own model is asked only after a chosen model failed.
- **Why:** the brief's default order ends on "the Session's own model, which is today's behaviour"; today's behaviour asks no model. Asking the Session's model by default spends its most expensive model on a title, and a fake Session would replay its script under `just bench`.
- **How to undo:** in `sessions/titles.rs`'s `asks`, push the Session's own ask when nothing was chosen.
- **ADR:** 0147.

### 2026-11-07 · Text generation model (TSC-312)
- **Decision:** The app resolves the default it shows with `ensemblr_core::text_generation::default_model` on the catalogue it already has; the protocol gains nothing. Title instructions over 500 characters are kept as written and cut where the daemon uses them.
- **Why:** the UI climb branch takes protocol version 14; a second bump for one derived field would conflict. A refusal on save needs a new diagnostic code, which is a protocol change too.
- **How to undo:** add the default to `Response::Models` and a length diagnostic to `config::patch`, with a protocol bump.
- **ADR:** 0147.

### 2026-11-07 · Text generation model (TSC-312)
- **Decision:** The ADR is 0147.
- **Why:** the UI climb took 0144 and 0145, and the Lucide file icons took 0146, while this branch waited.
- **How to undo:** rename the file and the references.
- **ADR:** 0147.
### 2026-11-07 · UI climb 3, round 12: tabs (TSC-312)
- **Decision:** Closing a chat tab is optimistic. The app keeps the Session in `WorkspaceTabs::closing` until the daemon answers, and the tab order leaves it out. So the tab, its timeline and the neighbour that opens all change in one update. A refusal, or no daemon, brings the tab back at its place and in front, and a toast says why.
- **Why:** the daemon answers `CloseSession` only after the Harness process stops. Until then the app rebuilt the tab order from the summaries, where the Session was still open, so the tab stayed while its timeline had already gone.
- **How to undo:** `WorkspaceTabs::closing`, `ChatTabs::closing` and `closed`, `tabs::order`, and `TabsModel::close`, `close_session` and `refused_close`. About an hour.
- **ADR:** none.

### 2026-11-07 · UI climb 3, round 12: tabs (TSC-312)
- **Decision:** The Closed tabs list reads closed Sessions from the daemon, which already keeps them. `WorkspaceEvent::SessionClosed` now records when (`at`, absent in older events), the summary carries `closed_at`, and the new `ReopenSession` request records `WorkspaceEvent::SessionReopened`. A reopened tab goes last (as `MoveSession` with no `before`) and comes to the front; its Harness resumes on its next message. The list shows Sessions closing now, then timed closes, newest first, at most 20. Closes from before the time was recorded aren't listed. Every Session tab counts, sub-agents' included. Protocol stays at 14, with serde defaults.
- **Why:** 0.2's docs say closing archives a tab and keeps it with its close time, but nothing about a list or how to reopen one. Behaviour belongs in the daemon, and it had the records already; it lacked the time and a way back. Leaving out untimed closes keeps the button off Workspaces whose tabs were closed long before this change, where "when" can't be shown. A Machine that predates `SessionReopened` reads it as an unknown event and keeps the Session closed.
- **How to undo:** the event and record fields in `ensemblr-core`, `closed_at` and `ReopenSession` in the protocol, `edit::reopen` and `record_closed` in the daemon, `reopen_session` in the client, `model::chat::closed` and `ui/chat/tabs/closed.rs` in the app. About half a day.
- **ADR:** none.

### 2026-11-07 · UI climb 3, round 12: tabs (TSC-312)
- **Decision:** Reopen Closed Tab is a command in phase 8's chat tab table, in the File menu after Close Tab, on ⌘⇧T (macOS) and Ctrl+Shift+T (Linux), which no table used. It is unavailable, with its reason, while the Workspace has no closed tab. The Closed tabs button's tooltip names it with its keys.
- **Why:** the owner asked for the browser's shortcut if it was free. As a global binding it also wins over a focused terminal on Linux, where some shells' programs read Ctrl+Shift+T; none of Ensemblr's own terminal keys use it.
- **How to undo:** the table entry and action in `command/chat.rs`, its label, handler and `DisabledReason::NoClosedTab`. Minutes.
- **ADR:** none.

### 2026-11-07 · UI climb 3, round 12: tabs (TSC-312)
- **Decision:** A draft tab's heading names the Harness of the model its composer's trigger shows, the default model's until one is picked, in both places it draws (over the composer, and over a card that took the composer's place). Before the model catalogue arrives it says just "New chat", with the branch line, never the first ready Harness.
- **Why:** the first ready Harness could be Claude Code while the trigger showed a Codex model. The trigger and the heading read the same catalogue entry now, so they can't disagree.
- **How to undo:** `ComposerState::picked_harness`, `empty::heading` and the chat view's `picked`. Minutes.
- **ADR:** none.

### 2026-11-07 · UI climb 3, round 12: the sidebar's Linear row (TSC-312)
- **Decision:** The sidebar's top nav shows a Linear row under Board and History only while a Linear account is on this computer (signed in or due to sign in again). With none, there is no row and no connect state: Settings → Integrations and the View menu's Go to Linear (⌘⇧L, Ctrl+Shift+L) stay the way in. Its icon is Lucide's `list-checks`, which already marks Linear issues in Create from, not Linear's logomark. Superseded on 2026-11-10: the user asked for the logomark.
- **Why:** a connect row would sit in every user's nav for an integration many never use, and the Issues view can do nothing without an account. Linear's brand guidelines (https://linear.app/brand) call its graphics proprietary, forbid altering them or combining them with other graphics without written consent, and want monochrome use in their own two colours; a nav icon tinted like its neighbours would alter it, and bundling the file would put a proprietary asset into the Apache-2.0 tree.
- **How to undo:** `ui/sidebar/nav.rs`'s `.when(app.linear().connected(), ..)`; drop the condition and give the row a connect action when none is connected, about an hour with its scene.
- **ADR:** none.

### 2026-11-07 · Bug fixes: avatars and tabs (TSC-312)
- **Decision:** A draft tab's first message names its Session's id in `NewSession.id`, and the draft tab becomes that Session's tab as soon as its summary arrives, before or without the daemon's answer. The daemon refuses an id another Session has. Protocol version 13 adds the field.
- **Why:** the daemon records a new Session, which every client hears about, then starts its Harness and only then answers. Until the answer the app couldn't tell the new Session was the draft tab's, so it showed it as a second, unfocused tab. When the start failed the tab stayed, and each retry opened another. Guessing from "a Session that appeared in this Workspace meanwhile" would adopt agents' sub-agent tabs too.
- **How to undo:** `NewSession.id` and `Opened.id` in the protocol and `sessions/open.rs`; `ChatTabs::adopt`, `settle` and `given_back` in the app. About two hours.
- **ADR:** none.

### 2026-11-07 · Bug fixes: avatars and tabs (TSC-312)
- **Decision:** A Project with a GitHub remote shows its owner's avatar again in the sidebar's header, the Settings picker and its menu, the Board's Project filter and Create from…'s picker. A Project with none, or whose avatar hasn't come yet, shows its own mark (its initial on its tint) in place of the folder the 2026-10-28 QA pass 2 entry named.
- **Why:** the owner asked for the avatars on every Project and owner picker. The climb's change to the marks had replaced them everywhere, so every Project slot looked like a placeholder. The marks still tell apart Projects with no GitHub owner.
- **How to undo:** `project_avatar` in `ui/avatar.rs` and its five callers; back to `project_mark` is about fifteen minutes.
- **ADR:** none.

### 2026-11-07 · UI climb 3, removals (TSC-312)
- **Decision:** "The composer's preview feature" the owner asked to remove is the composer's Markdown preview: its Preview toggle and the Toggle Markdown Preview command. The review's preview tabs, where Changes opens a file or a diff, stay, with Keep Preview Tab Open.
- **Why:** only the Markdown preview belongs to the composer. The preview tabs are how every file and diff opens; removing them would leave the Changes panel with nowhere to open anything.
- **How to undo:** restore the composer's `preview` field, toggle and command from the commit that removed them, about an hour. The entries on Terminal agents and the architecture diagram below are superseded by ADR 0141.
- **ADR:** 0141.

### 2026-11-07 · UI climb 3, dictation (TSC-312)
- **Decision:** `app.dictation.enabled` defaults to on, and the retired endpoint keys load without a diagnostic while the schema still closes `app.dictation`.
- **Why:** with a local model there is nothing to set up before the microphone works; an editor flagging the old keys is accurate, since nothing reads them.
- **How to undo:** `spec.rs` and `RETIRED` in `ensemblr-core`'s `config`, and the schema.
- **ADR:** 0142.

### 2026-11-07 · UI climb 3, dictation (TSC-312)
- **Decision:** The app asks the daemon for dictation's status every 250 ms while the model downloads, instead of subscribing; Concierge keeps macOS's own dictation although the crate now records there.
- **Why:** a download happens once per Machine, and a subscription would add an update type for it; Concierge's macOS choice is ADR 0063's.
- **How to undo:** `ensemblr-app`'s `state/dictation.rs`; the `cfg!(target_os = "macos")` in `concierge-app`'s `state/dictation.rs`.
- **ADR:** 0142.

### 2026-11-06 · UI climb 2, rich answers (TSC-312)
- **Decision:** Ensemblr's daemon resolves an answer's pictures as Concierge's does, through the shared `ensemblr-media` crate, with two differences. A local file shows only inside the Workspace's worktree (not its linked directories), and Concierge's rule that a Task below Full access gets no picture fetched unasked has no twin: an Ensemblr Session isn't sandboxed from the network. The switch is the new `config.json` key `app.appearance.loadImagesFromWeb`, on by default as Concierge's is, in Appearance's Timeline group. Fetched pictures are kept under the data directory's `cache/media/<session>`. Protocol version 11 adds `Request::Media` and `Response::Media`.
- **Why:** the task named the worktree as the reach; a linked directory is a read grant for the agent, not for the UI. The Access level rule exists to stop a fetch carrying what a sandboxed Task wrote past its sandbox, and nothing in Ensemblr sandboxes the network.
- **How to undo:** `ensemblr-daemon`'s `media.rs`, the protocol's `media.rs`, the setting in `spec.rs` and the schema. About an hour; Concierge keeps `ensemblr-media` either way.
- **ADR:** none (ADR 0132 already covers rich answers).

### 2026-11-06 · UI climb 2, rich answers (TSC-312)
- **Decision:** Answers' code blocks in both apps use one highlighter, `ensemblr_ui::highlight` (Ensemblr's off-thread cache, moved), installed by `theme::init_with`. Concierge now turns on `code-grammars`, so its code blocks gain colour in the same languages. Every colour is lifted, keeping its hue, to 4.5:1 on the code block's `muted` surface, because the code themes were drawn for their own editor backgrounds (Catppuccin Latte had 29 scopes under 4.5:1 there).
- **Why:** Concierge's climb ledger 42.2 held this for the shared climb. Lifting at highlight time keeps the user's code theme and leaves the review code surface, which draws on its own colours, unchanged.
- **How to undo:** `crates/ensemblr-ui/src/highlight*`, the `code-grammars` feature in `concierge-app`'s manifest. Thirty minutes.
- **ADR:** none.

### 2026-10-28 · QA pass 3 (TSC-312)
- **Decision:** A right click on a Project header opens 0.2's repository menu: New workspace (⌘N), Create from… (⌘⇧N, a new `CreateWorkspaceFrom` command that File lists too), Workspace archive, Repository settings, then Delete repository… in red. Each item acts on the Project that was clicked, even when another Workspace is selected. Repository settings shows no ⌘, beside it as 0.2's does, because ⌘, here opens Settings where it was last.
- **Why:** the user asked for the menu shown in 0.2's screenshots, and the labels are theirs. For the dialogs behind the items, 0.2's guide (chapters 03 and 05) was read, and with the user's leave so were the English strings in its `src/renderer/lib/i18n/locales/en/workbench.json`. None of its code was read.
- **How to undo:** `ui/sidebar/project_menu.rs`, `open_project_menu` in `ui/sidebar.rs`, the right click in `ui/sidebar/rows.rs`, and `CreateWorkspaceFrom` in `command.rs`. About an hour.
- **ADR:** none.

### 2026-10-28 · QA pass 3 (TSC-312)
- **Decision:** Create from… puts 0.2's three tabs under one search. Pull requests lists the open ones from `gh pr list`, newest first, and a fork's has no button. Branches lists local and remote-tracking branches with the default first, read without a fetch. Issues lists the Backlog's Tracker issues the Project takes, as New Workspace's Issues tab does. Picking the default branch always cuts a new branch; a branch or pull request head that a live Workspace has offers Open and Duplicate branch; any other branch is taken over (Use branch). A Project with no GitHub remote opens on Branches. Protocol version 10 adds `ListBranches` and `ListPullRequests`.
- **Why:** guide 05 describes the tabs and buttons but says nothing about fetching, and fetching on every opening would make the dialog wait on the network. The Issues tab's Me toggle is left out because the app doesn't know who the user is on GitHub or Linear; the Board's Me filter passes nobody either, so the toggle would always show an empty list.
- **How to undo:** `ui/create_from.rs`, `model/create_from.rs` and the daemon's `workspaces/sources.rs`. Adding Me first needs the daemon to report the signed-in identities.
- **ADR:** none.

### 2026-10-28 · QA pass 3 (TSC-312)
- **Decision:** Workspace archive opens History narrowed to that Project, with a Show every project button; History from the nav or the View menu lists every Project again. Delete repository… makes Ensemblr forget the Project and its archived Workspaces and leaves the folder on disk. While the Project has live Workspaces, the dialog says to archive them first and offers no other action, since the daemon refuses the request then.
- **Why:** 0.2's delete also removes worktrees and branches, and the folder too when a box is ticked. Here `RemoveProject` has refused a Project with live Workspaces since phase 4, and deleting files from a menu needs the user's decision first.
- **How to undo:** `show_history` in `state/app/views.rs` and `subtitle` in `ui/history.rs`; `delete_project` in `ui/sidebar/dialogs.rs`. Archiving the live Workspaces as part of the delete needs a daemon change.
- **ADR:** none.

### 2026-10-28 · QA pass 2 (TSC-312)
- **Decision:** Closing Clone GitHub repo or Create project while it works no longer abandons the work. The clone or the new Project carries on, a toast says so, and its first Workspace opens when it's done; a failure after the close comes as a toast. The dialog closes itself on success only if the user hadn't closed it already, so a dialog opened over it stays open.
- **Why:** the user asked that a clone closed mid-way still end in a Workspace. Cancelling on close would need a cancel request in the protocol and deleting a half-cloned folder, and nobody asked to undo the clone.
- **How to undo:** `opened()` in `ui/projects/github.rs` and the `dismissed` flags in both dialogs.
- **ADR:** none.

### 2026-10-28 · QA pass 2 (TSC-312)
- **Decision:** Every picker of GitHub owners or Projects shows the owner's avatar: the Create project owner select and its menu, the clone dialog's repositories, the sidebar's Project headers, and the Board's Project filter with its button. A Project with no GitHub remote shows a folder.
- **Why:** the user asked for avatars on every org picker, always.
- **How to undo:** `project_avatar` and `owner_avatar` in `ui/avatar.rs` and their callers.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** The dialogs, dock and tabs were matched to Ensemblr 0.2 from its screenshots alone: the user's attachments and `apps/desktop/docs/guide/images/`. Its React code wasn't read, although the user offered it.
- **Why:** ADR 0103's clean room forbids reading `apps/desktop/src/**`, and the screenshots answered every layout question this pass raised.
- **How to undo:** nothing to undo.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** A running Run script's tab shows a spinner, as 0.2's does, which reverses phase 9's rule that it stays idle. The spinner shares the marks' synced 8 fps, and the dock's terminal is now a cached view, so each frame redraws the dock's bar and leaves the terminal grid alone.
- **Why:** the user asked for 0.2's spinner by screenshot. The old rule kept an idle window still; a running dev server now costs one small redraw 8 times a second.
- **How to undo:** make `model::dock::mark()` return `Mark::Idle` for a running run script again; one line.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** The dock stays under the centre and the right panel. Only its bar copies 0.2: the collapse chevron at the left, icon tabs, +, and the run split button listing every script and Configure. It can now be dragged to any height. In 0.2 the dock sits in the right column, under the panel.
- **Why:** the user asked to replicate the layout of the bar in their screenshot. Moving the dock into the right column would change the design language's §3.1 and raise what happens when the right panel is hidden, which nobody asked for.
- **How to undo:** move `DockView` into the right panel's column in `ui/main_window.rs`; an afternoon with the layout model.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** Open in offers an app as an editor only when its categories include `TextEditor`, `IDE` or `RevisionControl`. `Development` alone no longer counts.
- **Why:** Linear, Figma, Bruno, VIA and Ensemblr itself carry only `Development` and can't open a folder. Git clients such as Sublime Merge stay through `RevisionControl`; GitKraken and GitHub Desktop, which carry only `Development`, drop out.
- **How to undo:** `ensemblr_core::desktop_entry::classify`; one line.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** A Workspace's menu keeps Open, Open in Editor, Open In…, Pin, Rename… and Archive… at its top level with icons. The rest moves into Copy ▸, Move to ▸, Repository ▸ and Sync ▸, and a submenu with no item that can run is left out, so a Machine without Sync shows no Sync ▸.
- **Why:** the user found the 15-item menu too long, and it scrolled. Each submenu holds the items that act on the same thing.
- **How to undo:** `command::menus::submenu()` and Repository Settings…'s group in `command/settings.rs`.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** While a new Workspace is being made in a Project, and for 800 ms after it was asked for, no other is made there, whether from `+`, the chord, the palette or Settings. The `+` shows a spinner meanwhile.
- **Why:** the user asked for a debounce so a double click doesn't make two. A guard in `AppState` covers every path that makes one.
- **How to undo:** `state/app/create.rs`.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** GitHub owners' avatars, on repository rows, the owner select and every Project header, come from the daemon. It downloads `github.com/<owner>.png?size=64` into `<data>/cache/avatars/` and answers with the file, never refreshes a cached one, and retries a failed owner after 10 minutes. Protocol version 9 adds `GhAvatar` and the clone's `CloneProgress` lines.
- **Why:** the app fetches nothing itself (ADR 0105), and avatars rarely change.
- **How to undo:** `ensemblr-daemon/src/avatars.rs`, `ui/avatar.rs` and the two protocol variants.
- **ADR:** none.

### 2026-10-27 22:45 · QA pass 2 (TSC-312)
- **Decision:** The clone dialog has no "Branch new workspaces from" select, and neither dialog has a Cancel button; the close button stays. The clone log shows each of git's lines on one row, without wrapping.
- **Why:** nothing lists a repository's branches before it is cloned, so the select would have no choices. 0.2's dialogs have no Cancel. A wrapped line scrolled to the end showed cut in half.
- **How to undo:** `ui/projects/github.rs`; an hour for the select once branches can be listed.
- **ADR:** none.

### 2026-10-27 18:00 · QA pass (TSC-312)
- **Decision:** On macOS, when launchd has the daemon agent loaded for a program other than this bundle's daemon (a scratch build run from `/tmp`, a moved copy), the app boots the agent out and registers it again instead of kickstarting it.
- **Why:** BigMac's agent pointed at a deleted `/tmp` build and exited 78 on every kickstart, so the installed app never reached a daemon. The check reads the `"Executable"` path from `launchctl print`, whose format is undocumented; if it ever changes, the agent is registered again on each start that finds no daemon, which is slower but still works.
- **How to undo:** `crates/ensemblr-desktop/src/launchd.rs` (`runs_this_program`), an hour.
- **ADR:** none.

### 2026-10-27 18:00 · QA pass (TSC-312)
- **Decision:** A background `git fetch` (the base refresh, adopting a branch, the post-merge base sync, a handover) runs with no askpass helper, git's or ssh's, so a key the agent doesn't hold fails the fetch instead of opening a passphrase dialog. Pushes the user asks for are unchanged. A Base branch checked out elsewhere no longer raises a notice, because the Workspace still forks from the fetched upstream.
- **Why:** every new Workspace opened a passphrase dialog and then said "The base branch wasn't refreshed first: it's checked out elsewhere", which is always true for a Project opened in place and changed nothing about where the Workspace forked. The askpass variables stay out of `spawn::QUIET` because terminals strip those names, and a terminal keeps the user's own `GIT_ASKPASS`.
- **How to undo:** `NO_ASKPASS` in `ensemblr-daemon/src/git/cli.rs`; the notice in `ensemblr-daemon/src/workspaces/base.rs`. Half an hour.
- **ADR:** none.

### 2026-10-27 18:00 · QA pass (TSC-312)
- **Decision:** The right panel's left edge drags its width, kept in the layout file as `right_panel_width` and clamped so the centre keeps its 520 px; until dragged, the panel takes its share of the window as before. The sidebar is still a fixed width. The right panel's toggle shows, and its command runs, only on a Workspace's view.
- **Why:** the user asked for a resizable right panel and for no toggle outside a Workspace; they didn't ask for a resizable sidebar.
- **How to undo:** `model/layout.rs` (`regions`), `ui/main_window/panels.rs` (`right_edge`), `command/shell.rs`. An hour.
- **ADR:** none.

### 2026-10-27 18:00 · QA pass (TSC-312)
- **Decision:** Archiving the selected Workspace, from anywhere, drops the selection, so the centre shows the welcome screen. A Workspace row and a Board card show no change stats when the diff is empty or not known yet, and show `+a −r` in the diff's green and red otherwise. The dock's + starts its Shell in the dock's own Workspace.
- **Why:** an archived Workspace's view had no worktree behind it and every part of it failed; `±0` and the dash were noise on every quiet row.
- **How to undo:** `forget_the_gone` in `state/app.rs`; `change_stats` in `ui/review/parts.rs`. Half an hour.
- **ADR:** none.

### 2026-10-27 18:00 · QA pass (TSC-312)
- **Decision:** 0.2's icon and dot-matrix wordmark carry over, and a welcome screen with Open a project, Open a GitHub project and Quick start shows whenever no Workspace does. The sidebar's top button is New project; a Workspace comes from its Project header's +.
- **Why:** the user asked for 0.2's identity and its welcome screen, and found New workspace with no Project, or with several, unclear.
- **How to undo:** see the ADR.
- **ADR:** [0128](../../adr/0128-ensemblr-keeps-0-2s-identity-and-its-welcome-screen.md).

### 2026-10-27 08:20 · Phase 18 (TSC-330)
- **Decision:** The packaged app uses launchd only for the Release channel's default Places. Tests, cutover previews and any other custom Places start the daemon directly, so launchd can never redirect them into the user's Release data. A first start may take up to 10 seconds on a cold disk or under Rosetta.
- **Why:** A launch agent has fixed arguments and cannot safely represent caller-supplied Places. The longer first-start allowance covers Rosetta translation without weakening the normal reconnect path.
- **How to undo:** Change `ensemblr-client`'s start policy, `ensemblr-desktop`'s launchd service and the lifecycle tests; about half a day.
- **ADR:** 0127 fixes the channel and Places ownership; the launchd policy is macOS-only.

### 2026-10-27 08:20 · Phase 14 (TSC-326)
- **Decision:** Linear OAuth tokens, Infisical Machine Identity credentials and user Secret values live in the OS keyring. Accounts belong to one Machine and never sync; without a keyring, writes are refused until the user explicitly accepts the weaker file store.
- **Why:** A local account identifier is meaningless on another Machine, and a silent file fallback would make unavailable keyring protection look safe.
- **How to undo:** Replace `ensemblr-secrets`, the daemon's local integration tables and the Integrations UI; about two days, plus a replacement ADR and migration work.
- **ADR:** 0125.

### 2026-10-27 04:00 · Phase 17 (TSC-329)
- **Decision:** Product identity and update ownership are compile-time facts; Release, Canary and Dev own separate namespaces. Release cutover uses only documented config, filesystem, Git and Harness inputs, and apply requires an unchanged dry-run fingerprint.
- **Why:** Runtime inference could redirect state or updates after packaging, and the legacy SQLite schema is not a migration contract. A fresh fingerprint prevents reviewed facts from changing before writes begin.
- **How to undo:** Replace `ensemblr-core`'s product, path and cutover types, protocol v8, the package build variables and every platform identity; about two days, plus a replacement ADR and migration compatibility work.
- **ADR:** 0127.

### 2026-10-27 02:31 · Phase 13 (TSC-325)
- **Decision:** The Concierge Bridge uses renewable 120-second Task-token leases, exact one-use settings permits and acknowledgement-retained mailbox batches, as ADR 0126 specifies.
- **Why:** ADR 0124 left stale tokens, settings approval binding and lost long-poll responses insufficiently constrained.
- **How to undo:** `ensemblr-bridge`, `ensemblr-control`, both daemons' Bridge implementations and the phase 13 tests; about a day, plus a replacement ADR.
- **ADR:** 0126. It amends ADR 0124.

### 2026-10-26 17:40 · Phase 13 (TSC-325)
- **Decision:** Each Concierge Task's Harness gets its own Bridge token. The shared `ensemblr-bridge` crate defines the control file and the five Bridge operations used by both daemons.
- **Why:** Per-Task identity gives every Task a separate quota and revocation point. One shared wire crate keeps the trust boundary and JSON shapes in step.
- **How to undo:** Split the wire types between both apps and replace the per-Task registry with one shared token; about two days and new compatibility fixtures.
- **ADR:** 0124.

### 2026-10-26 17:40 · Phase 13 (TSC-325)
- **Decision:** The Ensemblr Connector is Off until a layer names it. Once enabled, it is available at every Access level through the Connector plan's existing forwarded-port rules.
- **Why:** Ensemblr's agents run outside Concierge's sandbox, so the user must opt in by name. Connector reachability remains defined in one place.
- **How to undo:** Change `ConnectorChoices::{opinion, effective}` and the Connector plan; about half a day.
- **ADR:** 0124.

### 2026-10-26 17:40 · Phase 13 (TSC-325)
- **Decision:** Concierge asks before every `ensemblr_update_app_settings` call, regardless of Approval mode, and approves the exact input before Ensemblr accepts one write. The `concierge` settings section is never writable through the Bridge.
- **Why:** Ensemblr might have no open window in which to ask, while Concierge already has the user and the original tool input in front of it.
- **How to undo:** Replace the approval and permit path in Concierge's connector plan and Ensemblr's control gate; about a day.
- **ADR:** 0124 and 0126.

### 2026-10-26 17:40 · Phase 13 (TSC-325)
- **Decision:** Bridge messages enter one Machine-local, non-archived Bridge Task as ordinary user messages. A busy Task holds them; an interrupt drops held messages with a notice. The Bridge Task defaults to None and never syncs.
- **Why:** A chat tab is already a Session, and the Bridge needs one explicit local destination without creating another conversation model.
- **How to undo:** Replace `concierge-daemon`'s Bridge actor and local meta key with a separate queue and UI; about two days.
- **ADR:** 0124.

### 2026-10-26 17:40 · Phase 13 (TSC-325)
- **Decision:** A normal poll waits 25 seconds, at most 60; a Concierge remains connected for 5 seconds after a poll; acknowledgement is due within 30 seconds; at most 16 messages, 8 per poll, and 64 Task tokens may be live. The control file sits beside Ensemblr's socket unless `CONCIERGE_ENSEMBLR_CONTROL_FILE` points elsewhere.
- **Why:** These bounded values cover cancellation, back-pressure and local discovery without a second service registry.
- **How to undo:** Change `ensemblr_bridge::ops` and both daemons' discovery code; about half a day, with wire tests updated at the same time.
- **ADR:** 0124.

### 2026-10-26 17:40 · Phase 13 (TSC-325)
- **Decision:** A Bridge sender is identified by its Workspace, Project and Session. Ensemblr has no Bridge Task CLI command and leaves ⌘⇧C unassigned.
- **Why:** The sender fields are enough to understand and resume the work. The Bridge Task belongs to Concierge Settings, so a second command surface would split ownership.
- **How to undo:** Extend `ensemblr-bridge::Sender`, then add CLI or command-table entries; about half a day.
- **ADR:** none.

### 2026-10-26 14:00 · Wave 5 (TSC-312)
- **Decision:** The daemon doesn't list `ensemblr-sync` or `ensemblr-crypto` yet. Phase 16's Builder who first imports one adds it under `[dependencies]`. The dev-dependency `ensemblr-server` (feature `testing`) stays.
- **Why:** rust-doctor fails a dependency no code uses, as at wave 3's merge. Step 0 had also put them under the Linux-only `[target]` table.
- **How to undo:** nothing to undo; the Builder adds the lines to `ensemblr-daemon/Cargo.toml`.
- **ADR:** none.

### 2026-10-26 14:00 · Wave 5 (TSC-312)
- **Decision:** The HTML escape that the Sync server's pages and Concierge's Published copy page share is `ensemblr_sync::html::escape`, in the one crate both already use. `concierge_published::escape` re-exports it.
- **Why:** step 0 copied it into `ensemblr-server` to drop its `concierge-published` dependency, and rust-doctor blocks a duplicate body in production code.
- **How to undo:** move it back into `concierge-published` with a copy in the server; rust-doctor then fails.
- **ADR:** none.

### 2026-10-26 14:00 · Wave 5 (TSC-312)
- **Decision:** Phase 12's three `control/ops/*::run` stubs call one `ops::unbuilt`.
- **Why:** rust-doctor read the three stubs as duplicate bodies.
- **How to undo:** the Builders replace the stubs anyway (`ensemblr-daemon/src/control/ops.rs`).
- **ADR:** none.

### 2026-10-26 14:00 · Wave 5 (TSC-312)
- **Decision:** Phase 16's `sync::started` runs its three parts (`engine`, `lease`, `handover`) from an array.
- **Why:** rust-doctor read its body as a duplicate of `agent::started`'s.
- **How to undo:** `started` in `ensemblr-daemon/src/sync.rs`.
- **ADR:** none.

### 2026-10-26 14:00 · Wave 5 (TSC-312)
- **Decision:** `workspace::Args::UpdateAppSettings` holds a `Box`.
- **Why:** the workspace turns on serde_json's `preserve_order`, so seven maps are 504 bytes and whole-workspace clippy fails `large_enum_variant`. The lead's per-crate clippy didn't see it.
- **How to undo:** `ensemblr-control`'s `args/workspace.rs`.
- **ADR:** none.

### 2026-10-26 14:00 · Wave 5 (TSC-312)
- **Decision:** ADR 0122's title has no number, like 0117 to 0121's.
- **Why:** step 0's draft title began `01NN:`, and the titles of 0117 to 0121 carry no number.
- **How to undo:** the title line of `docs/adr/0122-the-control-table-and-server-live-in-a-crate-and-the-daemon-answers-every-call.md`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** The Sync server, its wire types and the encryption move to the shared side, as `crates/ensemblr-{server,sync,crypto}` under Apache-2.0. The binary, the image, the NixOS module, the paths and the `server-v*` tags stay `concierge-server` until the cutover.
- **Why:** the plan's Q1, answered at step 0. Phase 3 didn't generalize these crates. The names stay because the user's own server runs them (ADR 0123).
- **How to undo:** move `crates/ensemblr-{server,sync,crypto}` back under `apps/concierge/crates/`, with the root `Cargo.toml`, every Concierge import, `packaging/server/`, `.github/workflows/server-release.yml`, the justfile's `server` recipe and `nix/concierge-server.nix`.
- **ADR:** 0123. It amends ADR 0102's table, which didn't list the encryption.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** The server keeps the apps apart by each Machine's app, set at sign-in. The wire's event envelope gets no new field.
- **Why:** the plan's Q2, answered at step 0. A Subject's kind already travels in the key id (`ensemblr/workspace@<epoch>`). A `kind` field would change the bytes the payload's seal covers (ADR 0123).
- **How to undo:** `ensemblr-server`'s app scoping, which Builder A adds with the bump to `0.2.0`, and the wire types in `ensemblr-sync`.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** The holder writes an idle Bundle part ten seconds after a Workspace goes idle, only when it changed and another Ensemblr Machine or a Collaborator exists.
- **Why:** the plan's Q3, answered at step 0. If parts were written only on release, a laptop closed mid-turn would leave the next Machine with the state from the last release (ADR 0123).
- **How to undo:** `ensemblr-daemon`'s `handover.rs` (`started`, the idle-part timer, and `store_part` with `PartReason::Idle`).
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** Timelines travel as read-only JSON-lines parts, one series per Session.
- **Why:** the plan's Q4 (phase 6's Q4), answered at step 0. Other Machines see completed turns, not live deltas, because ADR 0108 rules out per-delta events.
- **How to undo:** the timeline events in `ensemblr-core`'s `sync.rs` and `ensemblr-daemon`'s `handover.rs`.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** Orphaned refs are `refs/ensemblr/orphaned/<workspace>/<machine>/<utc>`.
- **Why:** the plan's Q5, answered at step 0. Refs belong to a Project's clone, which every Workspace of that Project shares, so the spec's path gains the Workspace (ADR 0123).
- **How to undo:** `ensemblr-daemon`'s `handover.rs` (`keep_orphan`), `ensemblr-protocol`'s `sync.rs`, the Orphaned ref entry in `apps/ensemblr/GLOSSARY.md` and `docs/plan/ensemblr/phase-16-workspace-sync.md`.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** Staged changes come back unstaged. The index's staged state isn't kept.
- **Why:** the plan's Q6, answered at step 0. It is ADR 0113's wording.
- **How to undo:** `ensemblr-daemon`'s `handover.rs` (`apply_latest`). The plan's option is a second parent holding the index tree, restored with `read-tree`.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** The Hand-over is an event, not a server push.
- **Why:** the plan's Q7, answered at step 0. The event costs nothing on the server and works with one that hasn't been updated yet (ADR 0123).
- **How to undo:** a `TurnWanted` push from the server, about 40 lines of `ensemblr-server` code, would make a Hand-over faster.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** A non-holder can't start a run script, a terminal, a checkpoint restore, an archive or a restore; each is refused with `workspace_elsewhere`, which offers Move here. Its messages wait in order for the lease.
- **Why:** the plan's Q8, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `lease.rs` (`intercept`) and the `parked_messages` table in `sync/local.rs`.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** One Account per Ensemblr database. Signing in to an existing Account takes its Recovery key.
- **Why:** the plan's Q9, answered at step 0. The Recovery key is ADR 0098's. Ensemblr never reads Concierge's `accounts.json`, since credentials never travel, even locally. Switching Accounts needs a fresh database (ADR 0123).
- **How to undo:** `ensemblr-daemon`'s `sync/account.rs`.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** Duplicate Projects, the same remote opened on two Machines before sign-in, group by remote. The sidebar shows one row and both ids map to the same local clone.
- **Why:** the plan's Q10, answered at step 0.
- **How to undo:** the fold that groups Projects by `remote`; there is no merge event to change.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** A bundle's chunk is `min(max_file, 64 MiB)`, and a release over `min(2 GiB, the Account's room)` is refused.
- **Why:** the plan's Q11, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `handover.rs` (`store_part`, `HandoverError::TooLarge`) and `sync/port.rs` (`max_file`, `SyncProblem::TooLarge`).
- **ADR:** none.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** An archive bundles the archive ref. Delete for good removes the Workspace from the server.
- **Why:** the plan's Q12, answered at step 0. Removing it frees its blobs (ADR 0079).
- **How to undo:** `ensemblr-daemon`'s `handover.rs` (`PartReason::Archive`) and the sync engine's removals.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** The Machine is named `<host> (Ensemblr)`, at most 64 characters.
- **Why:** the plan's Q13, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `sync` module, where it signs in.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** The wire keeps its names (`task`, `TurnClaim`, `/v1/turns`); only the id types became UUIDs. The plan's `subject` rename is declined.
- **Why:** the plan's Q14, answered at step 0. Ensemblr's `lease` module wraps the types in Workspace lease terms, and renaming the shared crate's types is a later refactor.
- **How to undo:** the wire types in `ensemblr-sync` and their uses in `ensemblr-server`, `concierge-daemon` and Ensemblr's daemon.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** Removals stay unscoped across apps.
- **Why:** the plan's Q15, answered at step 0. Each daemon ignores an id it doesn't know, which costs nothing.
- **How to undo:** `ensemblr-server`'s removals.
- **ADR:** 0123.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** Workspaces without a worktree on this Machine reach the app through the sync overview's `remote` record, not the Workspaces subscription.
- **Why:** decided at step 0. No shared summary type grows; the app joins `WorkspaceSyncView` to its Workspaces by id.
- **How to undo:** `ensemblr-protocol`'s `sync.rs` (`WorkspaceSyncView.remote`, `RemoteWorkspace`) and the app's sync model.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 16 (TSC-328)
- **Decision:** The CLI's commands are `ensemblr sync …`, `ensemblr move-here` and `ensemblr keep-it-there`.
- **Why:** decided at step 0. The plan's `workspace move-here` would edit phase 4's `workspace.rs`.
- **How to undo:** `ensemblr-cli`'s `src/sync.rs` and `src/main.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** `ensemblr-inventory.md` doesn't exist. 0.2's `agent-control.md` tables, which a parity test holds against 0.2's code, stand in for "the code's numbers", and phase 12's plan §1 picks a side on each drift.
- **Why:** the plan's Q1, answered at step 0. The user should say whether the inventory was meant to be written.
- **How to undo:** `ensemblr-control`'s `table.rs` and phase 12's plan §1.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Every envelope is HTTP 200. Only the transport answers 400, 401, 403, 404, 405 or 413.
- **Why:** the plan's Q2, answered at step 0. 0.2's docs list only 401 and 405.
- **How to undo:** `ensemblr-control`'s `server.rs` and `server/`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** `recall_memory` keeps its row, retired. It is refused for everyone, naming the Concierge's Project Memory, and the fixture keeps 54 tools.
- **Why:** the plan's Q3, answered at step 0. ADR 0111 counts 54 tools, and ADR 0112 drops `recall_memory`.
- **How to undo:** `ensemblr-control`'s `table.rs` and `policy.rs` (`decide`).
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Guardrails are configurable under a new `app.agentControl` key, with 0.2's numbers by default, read from the raw file. Agents can't patch it. Like phase 11's policy keys, it isn't a settings-spec id, so a managed lock doesn't reach it; phase 11's follow-up for that stays open, since phase 12 doesn't touch the policy or terminal readers.
- **Why:** the plan's Q4, answered at step 0. 0.2's schema has no such key and rejects unknown ones; ADR 0107 allows adding one.
- **How to undo:** `ensemblr-core`'s `config/control.rs` (`ControlConfig::from_raw`), `agentControl` in `apps/ensemblr/schemas/config.schema.json`, and `ensemblr-control`'s `guardrails.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Pi's control extension adds no `tool_call` hook (the spec's call to `checkPlanModeTool`). The spec line is amended.
- **Why:** the plan's Q5, answered at step 0. The shared permission dialog already gates every Pi call (ADR 0121).
- **How to undo:** the Pi extension in `ensemblr-control`'s `assets/pi/` and its line in `docs/plan/ensemblr/phase-12-control-layer.md`.
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Pi's control extension adds no `before_agent_start` hook (the spec's call to `getSessionBrief`). The spec line is amended.
- **Why:** the plan's Q6, answered at step 0. The per-turn blocks come with the daemon's preamble (ADR 0110).
- **How to undo:** the Pi extension in `ensemblr-control`'s `assets/pi/` and its line in `docs/plan/ensemblr/phase-12-control-layer.md`. The plan adds the hook if Plan Mode on Pi later needs to replace the role playbook.
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** The control token goes only into interactive shells and Terminal agents, never into setup, run or archive scripts.
- **Why:** the plan's Q7 (CT-05), answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `terminals/start.rs` and `control/launch.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Codex roots always delegate through Ensemblr, with Codex's multi-agent off. `claudeSubagentMode` is Claude Code's alone.
- **Why:** the plan's Q8, answered at step 0. A `codexSubagentMode` key can come later.
- **How to undo:** where a root's delegation is pinned at open, in `ensemblr-daemon`'s `sessions/open.rs`, and `native_subagents` in `control/launch.rs`.
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** The Concierge has no chat tab, so `ask_user_question` is withheld from it.
- **Why:** the plan's Q9, answered at step 0. The Concierge app asks through its own Harness; phase 13 confirms.
- **How to undo:** `ensemblr-control`'s `policy.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Pi's tools come from a per-session 0600 JSON file, named by `ENSEMBLR_CONTROL_TOOLS_FILE`, that the daemon writes from the same decision as `tools/list`.
- **Why:** the plan's Q11, answered at step 0. It's simple and needs no async registration at load.
- **How to undo:** `decorate` in `ensemblr-daemon`'s `control/launch.rs` and the Pi extension in `ensemblr-control`'s `assets/pi/`.
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** The architecture diagram's two tools have rows and policy only. With the flag on, they answer `internal`.
- **Why:** the plan's Q12, answered at step 0. The diagram is experimental and off by default, and its IR schema isn't in the docs; a later phase designs the IR.
- **How to undo:** `ensemblr-control`'s `table.rs` and the diagram handlers in `ensemblr-daemon`'s `control/ops/workspace.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Phase 11 built the compute queue and `ensemblr-policy`, so phase 12 builds neither.
- **Why:** the plan's Q13, answered at step 0. The plan gave them to phase 11 if it merged first, and it did.
- **How to undo:** nothing to undo; phase 12 reuses `ensemblr-daemon`'s `compute_queue.rs` and `ensemblr-policy`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** A questionnaire label is at most 80 characters, and a longer one is refused. A header is trimmed at 64.
- **Why:** the plan's Q14, answered at step 0. 0.2 doesn't document a limit.
- **How to undo:** `check` in `ensemblr-control`'s `args/conversation.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** `just <recipe>` isn't heavy by default. `nix develop -c <cmd>` recurses into `<cmd>`.
- **Why:** the plan's Q15, answered at step 0. Users who want `just` treated as heavy add it with `extraPatterns`.
- **How to undo:** `ensemblr-policy`'s `shell/heavy.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** The four Claude Code mods wait for a follow-up. `redactText` and `getLinkedIssue` are served and tested.
- **Why:** the plan's Q16, answered at step 0. ADR 0110 says the mods are written fresh, and the spec's Work list doesn't include them.
- **How to undo:** build the four mods in the follow-up issue.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** A chat tab is a Session (`chatTabId` = `SessionId`). A sub-agent is a Session of its parent's Workspace.
- **Why:** the plan's Q17, answered at step 0. ADR 0105 makes view state the app's.
- **How to undo:** `ensemblr-core`'s `control.rs` (`Lineage`) and `ensemblr-daemon`'s `control/ops/conversation.rs`.
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** `open_tab` and the focus ops broadcast on the app's control subscription. With no app connected they succeed and say so, and `open_tab` still spends its budget.
- **Why:** the plan's Q17, answered at step 0. ADR 0105 makes view state the app's.
- **How to undo:** `ensemblr-daemon`'s `control/feed.rs` and `ensemblr-protocol`'s `control.rs` (`ControlUpdate::Focus`).
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** `close_tab` on a running child hides the tab at once, lets the turn finish and stops the Harness when idle.
- **Why:** the plan's Q18, answered at step 0. A follow-up reopens and resumes it.
- **How to undo:** `ensemblr-daemon`'s `control/ops/conversation.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** The frontier tier is a small table of name segments (`*-pro`, `ultra`, `deep-think`, `fable`), read from the catalogue's display name first. Unknown ids are standard. The user should confirm the list.
- **Why:** the plan's Q19, answered at step 0. 0.2's docs say only "not Opus, Sonnet or GPT".
- **How to undo:** `ensemblr-control`'s `frontier.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** `ENSEMBLR_CONTROL_ROLE` is `orchestrator` or `subagent`, and `ENSEMBLR_CONTROL_DEPTH` is 0 to 2. Anything else reads as a leaf.
- **Why:** the plan's Q20, answered at step 0. 0.2 doesn't document the values.
- **How to undo:** `decorate` in `ensemblr-daemon`'s `control/launch.rs`, which sets the variables.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Phase 12 adds a lineage to `SessionOpened`, with a serde default. Events written before it read as roots.
- **Why:** decided at step 0. Phase 6 recorded no lineage, and nothing spawned a sub-agent.
- **How to undo:** `SessionOpened.lineage` in `ensemblr-core`'s `events.rs`, `SessionRecord.lineage` in `session.rs`, and `Lineage` in `control.rs`.
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** A branched Session starts as a root of its own, whatever its parent's lineage.
- **Why:** decided at step 0.
- **How to undo:** `ensemblr-daemon`'s `sessions/branch.rs`, which starts it with `Lineage::ROOT`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** `checkPlanModeTool` takes `{tool, command?}`, as 0.2's docs give it, not the plan's `{tool, command?, input?}`.
- **Why:** decided at step 0. ADR 0107 says to match 0.2 exactly, and no Harness calls the op.
- **How to undo:** `ensemblr-control`'s `args/workspace.rs`.
- **ADR:** none.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** Cancelling a control call is dropping its future. There is no cancellation token, and every handler that holds a question, a confirmation or a wait withdraws it on drop.
- **Why:** decided at step 0.
- **How to undo:** `ensemblr-control`'s `dispatch.rs` and the daemon's handlers in `control/ops/`.
- **ADR:** 0122.

### 2026-10-26 13:00 · Phase 12 (TSC-324)
- **Decision:** The bench's control budget (`Budget::ControlP99`, 5 ms) is the daemon's own histogram, from request read to answer written, reported on `ControlStatus.dispatch_p99_us`. The 50 fake agents call through the fake Harness.
- **Why:** decided at step 0.
- **How to undo:** `ensemblr-bench`'s `Budget::ControlP99` and `src/control.rs`, and the histogram in `ensemblr-daemon`'s `control/server.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Ensemblr doesn't use Claude Code's native plan permission mode. The daemon's gate runs Plan Mode on every Harness: `ExitPlanMode` submits the plan, and `EnterPlanMode` is refused. ADR 0223 supersedes the submission guidance.
- **Why:** the plan's Q1, answered at step 0. One gate in the daemon judges every agent tool call, whichever Harness makes it.
- **How to undo:** `ensemblr-policy` (`gate.rs`, `tool.rs`) and `ensemblr-daemon`'s `sessions/gate.rs`.
- **ADR:** 0121. It is 0121 because 0120 went to the app's jemalloc ADR first.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Codex and Pi can't submit a plan until phase 12's `exit_plan_mode`, and Codex's `collaborationMode: plan` is unused. The plan block can't tell which Harness reads it, so it names both `ExitPlanMode` and `exit_plan_mode`, "whichever you have", and otherwise asks for the whole plan as the turn's final message. The gate's refusals name the exact tool. ADR 0223 supersedes the submission guidance.
- **Why:** the plan's Q2, answered at step 0.
- **How to undo:** `ensemblr-policy`'s `brief/plan.md` and `reason.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A refusal on Codex is a decline followed by a Steer that carries the reason.
- **Why:** the plan's Q3, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `sessions/approvals.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** AFK approves only `Ask(ApprovalRequired)` and phase 12's `ControlWrite` confirmations. Writes outside the Workspace, app settings, merges, and peer and frontier spawns are refused with a reason. This amends phase 12's §3.8.
- **Why:** the plan's Q4, answered at step 0. Under AFK such an action is refused rather than approved or left waiting.
- **How to undo:** `ensemblr-daemon`'s `sessions/approvals.rs`, and phase 12's §3.8.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** AFK's history deny list covers merge, force push, amend, rebase, a pull or merge of the base, and review thread replies and resolves. It is a guard, not a boundary.
- **Why:** the plan's Q5, answered at step 0.
- **How to undo:** `ensemblr-policy`'s `shell/afk.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Modes are `ModeEvent`s on `ensemblr/workspace`, and they sync. A child's modes come in `SessionOpened.modes`; a draft tab's open with its Session (`NewSession.modes`).
- **Why:** the plan's Q6, answered at step 0. Recorded on the Workspace's Subject, they reach another Machine.
- **How to undo:** `ensemblr-daemon`'s `sessions/modes.rs` and the mode events in `ensemblr-core`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A restore puts files back only, as unstaged changes, after a backup checkpoint. It leaves a timeline notice and a one-time preamble note. Where the Harness can branch, a branch is optional.
- **Why:** the plan's Q7, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `checkpoints/restore.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A restore is refused while any of the Workspace's turns runs.
- **Why:** the plan's Q8, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `checkpoints/restore.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A Workspace keeps its newest 200 checkpoints, pruned once it passes 220. A permanent delete removes them all and an archive keeps them. Refs of Workspace ids the daemon doesn't know are never touched.
- **Why:** the plan's Q9, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `checkpoints.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A failed checkpoint never holds a turn back: the turn goes ahead with a `checkpoint_failed` notice. Capture is capped at 2 s.
- **Why:** the plan's Q10, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `checkpoints.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A turn with no file changes still records its checkpoint.
- **Why:** the plan's Q11, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `checkpoints.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Attachment limits stay phase 8's, which are 0.2's: copy up to 10 MiB, reference beyond that, 50 MiB for a payload with no other home, and no garbage collection. The store stays `<sha256>/<name>`.
- **Why:** the plan's Q12, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `attachments.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** No bytes go over the socket. A picture travels as phase 8's temporary file.
- **Why:** the plan's Q13, answered at step 0.
- **How to undo:** `ensemblr-protocol`'s attachment requests and `ensemblr-daemon`'s `attachments.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Linked directories live in a local table, at most 16 per chat; a draft tab's open with its Session. The gate refuses file tool writes under them in every mode. A branch starts with none. Codex's user MCP tools are refused while classifying, since there is no `codexReadOnlyTools`.
- **Why:** the plan's Q14, answered at step 0. Paths are per Machine, so the table is local (ADR 0113).
- **How to undo:** `ensemblr-daemon`'s `links.rs`, `ensemblr-core`'s `links.rs`, and the `session_links` table (`LOCAL_V8`).
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Guarded commands deny opaque words. A word is opaque when an unquoted expansion splits it, or when an expansion, glob or brace expansion has no literal text before it (or only `-`). Every guarded command refuses them, and so do `test`, `[`, `git`, `gh`, `sed`, `find`, `xxd` and `just`.
- **Why:** the plan's Q15, answered at step 0. Such a word could expand into a flag.
- **How to undo:** `ensemblr-policy`'s `shell/words.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** `caffeinateWhileRunning` is honoured (default false), and an AFK Session's turn always holds the sleep inhibitor. macOS answers unsupported until phase 18.
- **Why:** the plan's Q16, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `power.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The compute queue is built, but the refusal of heavy commands stays off until phase 12 serves `run_queued`.
- **Why:** the plan's Q17, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `compute_queue.rs` (`Queue::ops_served`).
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A plan is a file, `.context/plans/<YYYYMMDD-HHmm>-<slug>.md`, with 0.2's frontmatter keys, one per Session. Each revision rewrites it atomically.
- **Why:** the plan's Q18, answered at step 0. 0.2's files keep working (ADR 0107), and a failed write leaves the last plan whole.
- **How to undo:** `ensemblr-daemon`'s `plans/file.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Hand off opens a new chat in the same Workspace with modes off and the plan's file in its tray. It runs on this Session's model unless one is picked, at the default thinking level. Hand Off Plan… from the menu keeps the model; the bar's menu picks one. The review holds until the new chat opens.
- **Why:** the plan's Q19, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `plans.rs`, and the hand off command in `ensemblr-app`'s `command/agent.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** AFK looks neutral, never blue: a tab tint, and a dashed grey composer border or a pill.
- **Why:** the plan's Q20, answered at step 0. Blue means Needs you (ADR 0119).
- **How to undo:** the AFK styling in `ensemblr-app`'s `ui/chat/composer.rs` and the tab strip.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A mode changed mid-turn applies at the next tool call and in the next turn's preamble. No Steer is sent.
- **Why:** the plan's Q21, answered at step 0.
- **How to undo:** `ensemblr-daemon`'s `sessions/modes.rs` and `sessions/gate.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Read only lets the classifier's read-only shell commands run.
- **Why:** the plan's Q22, answered at step 0. ADR 0109 wins over phase 6's table.
- **How to undo:** `ensemblr-daemon`'s `sessions/approvals.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** ⌥⇧P and ⌥⇧A are bound in the composer's key context, so a menu shows no chord for them. The menu items are the fallback.
- **Why:** the plan's Q23, answered at step 0. They keep Ensemblr 0.2's chords (guide 13).
- **How to undo:** `ensemblr-app`'s `command/agent.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Claude Code's own checkpoints are off (`CLAUDE_CODE_DISABLE_FILE_CHECKPOINTING=1`).
- **Why:** Codex 0.163 has no undo and Pi has none, so the daemon's checkpoints are the one undo on every Harness.
- **How to undo:** drop the variable in `ensemblr-daemon`'s `sessions/launch.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A blank message records no prompt card. The turn that Approve starts shows the decision instead.
- **Why:** step 0 left open what a blank message shows.
- **How to undo:** `ensemblr-daemon`'s `sessions/actor.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The CLI's commands are top-level, `ensemblr mode|plan|checkpoint|link|queue`, not `session mode` and `session link`.
- **Why:** step 0 left open where the commands sit.
- **How to undo:** `ensemblr-cli`'s `main.rs` and `agent/`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The tool table is seeded from Claude Code 2.1.310's bundle, with each read checked against its `isReadOnly`. `LSP` counts as a read. `Workflow`, `CronCreate`, `SendMessage`, `RemoteTrigger`, `PushNotification`, `PowerShell` and every other tool are unknown, so they're refused while classifying.
- **Why:** 2.1.309 isn't installed.
- **How to undo:** `ensemblr-policy`'s `tool.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The guard is tighter than the plan's table: `tree -R`, `hostname -F`/`-b`, a `date` operand without `+`, `test`/`[` with `-v` or `-R`, `printf -v`, `${name@op}`, `$((…))`, `git ls-remote --upload-pack`/`-u`, and `gh auth status --show-token`.
- **Why:** the plan's table didn't cover these forms. Each row is in `plan-bash.tsv`.
- **How to undo:** `ensemblr-policy`'s `shell/read_only.rs`, `shell/read_only/git.rs` and `shell/read_only/tools.rs`, and the rows in `tests/fixtures/plan-bash.tsv`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The tolerant lexer never fails. It reads inside substitutions, subshells and heredoc bodies, line by line.
- **Why:** so the AFK and heavy lists err toward matching.
- **How to undo:** `ensemblr-policy`'s `shell/lex.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Under AFK, `gh api` to `…/pulls/N/merge` is refused whatever the method.
- **Why:** AFK never merges, and the plan's list didn't name `gh api`.
- **How to undo:** `ensemblr-policy`'s `shell/afk.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The preamble sits between `<ensemblr-context>` and `</ensemblr-context>` ahead of the prompt. A blank prompt sends only the preamble.
- **Why:** the plan didn't fix the preamble's framing.
- **How to undo:** `ensemblr-policy`'s `brief.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The heavy list adds cargo's short aliases, `cargo bench`, `npm|pnpm|yarn test`, `npm i`, `pnpm i`, `bun i`, `yarn install`, `nix-build` and the `gradlew` wrapper to phase 12's list.
- **Why:** phase 12's list didn't name them.
- **How to undo:** `ensemblr-policy`'s `shell/heavy.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The app's queue subscription starts once per app and relies on `QueueFeed`'s reconnects.
- **Why:** the plan didn't say who owns the subscription.
- **How to undo:** `ensemblr-client`'s `agent.rs` (`QueueFeed`) and the app's queue state.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** `ExitPlanMode` outside Plan Mode is refused with `not_planning` in every Permission mode.
- **Why:** the plan didn't say what a plan submission outside Plan Mode does.
- **How to undo:** `ensemblr-daemon`'s `plans.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A checkpoint's commit subject names its Session (`session=<id>`) or says `kind=restore-backup`. The ref is the record. The prompt comes from the timeline, flushed first.
- **Why:** the plan didn't say where a checkpoint keeps what it belongs to.
- **How to undo:** `ensemblr-daemon`'s `checkpoints.rs` and `checkpoints/prompts.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A checkpoint's time is its turn id's (UUID v7).
- **Why:** the plan didn't say where the time comes from.
- **How to undo:** `ensemblr-daemon`'s `checkpoints.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** `CheckpointInfo.files` counts what a restore would change now, from one `diff-tree --stdin` against a fresh snapshot tree, and is `None` if that fails. The preview gives statuses only (`lines: None`).
- **Why:** the plan didn't fix what the count is measured against.
- **How to undo:** `ensemblr-daemon`'s `checkpoints/plumbing.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** After a restore, each open Session's note names its first turn that took that checkpoint or a later one, else the turn after its last.
- **Why:** the plan didn't say which turn the note names.
- **How to undo:** `ensemblr-daemon`'s `checkpoints/restore.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A failed branch doesn't fail the restore. The answer has `branched: None`, and the failure is logged.
- **Why:** the branch is optional (Q7).
- **How to undo:** `ensemblr-daemon`'s `checkpoints/restore.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** With no index file, a snapshot starts from an empty index, which leaves out a force-added ignored file. The daemon never writes one.
- **Why:** the plan didn't cover a worktree without an index.
- **How to undo:** `ensemblr-daemon`'s `checkpoints/plumbing.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A link change restarts every Harness the same way, Codex and Pi included.
- **Why:** then nothing outside the Harness enum knows which one reads `--add-dir` (ADR 0110).
- **How to undo:** `ensemblr-daemon`'s `links.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Recent directories are the paths in `session_links`, ordered by when each was first linked to its chat. An unlinked path drops out of the recents unless another chat still links it.
- **Why:** the plan didn't say where the recents come from.
- **How to undo:** `ensemblr-daemon`'s `links.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The CLI's `link` makes a relative directory absolute from where it runs.
- **Why:** the plan didn't cover relative paths.
- **How to undo:** `ensemblr-cli`'s `agent/`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The Recent directories sit in the attach-and-link menu itself, not in a submenu.
- **Why:** one click away.
- **How to undo:** the attach menu in `ensemblr-app` (`state/agent/files.rs`).
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The gate's snapshot takes the Workspace's Permission mode when a turn starts, and Claude's hook uses it. Every permission request reads the mode live, so a change mid-turn reaches the hook at the next turn.
- **Why:** the plan didn't say when the hook reads the mode.
- **How to undo:** `ensemblr-daemon`'s `sessions/gate.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A Session's gate snapshot lives while its actor runs. A call from a Session the snapshot doesn't hold is refused as `unreachable`.
- **Why:** the plan didn't cover a call that arrives with no snapshot.
- **How to undo:** `ensemblr-daemon`'s `sessions/gate.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** AFK's auto-approval leaves no timeline entry. A refused write outside the Workspace, or a refused question, is a `ToolRefused` with code `afk`.
- **Why:** the plan didn't say what AFK's answers leave behind.
- **How to undo:** `ensemblr-daemon`'s `sessions/approvals.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Approve records only the `PlanDecided` entry, with no `ModesChanged` notice, and Plan Mode goes off with it.
- **Why:** the plan didn't say what Approve records.
- **How to undo:** `ensemblr-daemon`'s `plans.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A plan's title is cut to 80 characters and never refused. Only a plan over 60,000 characters is refused.
- **Why:** the plan set no limits.
- **How to undo:** `ensemblr-core`'s `plan.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Plan submissions are deduplicated by Session and tool call, and forgotten once decided.
- **Why:** the plan didn't cover a submission that arrives twice.
- **How to undo:** `ensemblr-daemon`'s `plans.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A queued job runs as `nice -n <niceness> sh -c <command>` in its own process group. It gets the environment the Workspace's terminals get (phase 9) as it was when the job was queued, plus `spawn`'s no-prompt variables. The panel keeps the last 50 ended jobs.
- **Why:** no pane can answer a prompt from a queued job.
- **How to undo:** `ensemblr-daemon`'s `compute_queue/runner.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A daemon with `Config::harnesses` off, as in tests and the bench, never asks logind for an inhibitor.
- **Why:** the plan didn't cover the inhibitor outside real use.
- **How to undo:** `ensemblr-daemon`'s `power.rs` and `power/linux.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** `caffeinateWhileRunning` is read again at each turn's start and end, not when `config.json` changes.
- **Why:** the plan didn't say when the setting is read.
- **How to undo:** `ensemblr-daemon`'s `power.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** When `exec_bash` is on, the fake Harness runs an allowed `Bash` command with its Session's environment. It numbers its gates apart from its permission requests (`gate-1`, `perm-1`).
- **Why:** the plan left open how the fake runs a command.
- **How to undo:** `ensemblr-fake-harness`'s `exec.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The Claude driver leaves `matcher` out of `initialize`'s hooks, which matches every tool. The hook fixture was written from Claude Code 2.1.310's bundle, not recorded.
- **Why:** Claude Code 2.1.310 refuses a `null` `matcher`.
- **How to undo:** `ensemblr-claude`'s `outgoing.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A setup or run script that the heavy classifier matches starts at once and holds one of the compute queue's slots until it exits, through phase 9's `Admission`. Agents' queued jobs wait for it. A Shell or a Terminal agent holds no slot.
- **Why:** phase 9 left `Admission::admit` as the queue's seam.
- **How to undo:** `ensemblr-daemon`'s `terminals/mod.rs` (`Admission`) and `compute_queue/slots.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Open plan opens the plan's file in a preview tab, and Open log opens the job's log. While a Session's detail has no plan record, Open plan expands the Plan card instead. A window with no Main window says where the file is in a toast.
- **Why:** preview tabs are where review shows a file (phase 10).
- **How to undo:** `ensemblr-app`'s `command/agent/handlers.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A folder from outside the Workspace, dropped on the composer or picked with Attach File…, offers Link Directory, as Attach Folder… does.
- **Why:** the parts handled only Attach Folder….
- **How to undo:** the composer's attach handling in `ensemblr-app`'s `state/agent/files.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Restore's notices and the links' notices go into a running Session's timeline the way a mode change does: through the actor, else after the Session's last entry.
- **Why:** the parts didn't say how a notice reaches a running Session.
- **How to undo:** `ensemblr-daemon`'s `sessions/modes/note.rs`, `checkpoints/restore.rs` and `links.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** Phase 15's `INERT` list loses the eight settings phase 11 now reads: `caffeinateWhileRunning`, `claudeReadOnlyTools`, `piReadOnlyTools` and the five `computeQueue` keys. Their rows in Settings lose "No effect yet".
- **Why:** phase 11 reads them now.
- **How to undo:** put them back in `INERT` in `ensemblr-core`'s `config/spec.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** `PolicyConfig` still reads the raw `config.json` (`PolicyConfig::from_raw`), as phase 9's `TerminalConfig` does. A managed lock on a compute queue or read-only tool setting doesn't reach the gate yet. The two readers agree on every range and default: concurrency 1 to 16, default 1; niceness 0 to 19, default 10.
- **Why:** the integration kept phase 11's own reader, as phase 15 kept phase 9's `TerminalConfig`.
- **How to undo:** read the policy from phase 15's resolved config in `ensemblr-core`'s `config/policy.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** `PROTOCOL_VERSION` is 5 and the store migration is `LOCAL_V8`.
- **Why:** phase 15 added neither, so phase 11's numbers stand.
- **How to undo:** `ensemblr-protocol`'s `PROTOCOL_VERSION` and the daemon's local migrations.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** A queued job's row offers Start now and Cancel; a running one offers Open log and Cancel.
- **Why:** the taste pass. The log is made when the job starts, so a queued job has none to open.
- **How to undo:** `ensemblr-app`'s `ui/agent/modes/queue.rs`.
- **ADR:** none.

### 2026-10-26 08:30 · Phase 11 (TSC-323)
- **Decision:** The gate's facts take the Permission mode as phase 15 resolves it: the Workspace's own, then the personal one for its Project, then `config.json`'s (`sessions::mode_of`).
- **Why:** phase 15's personal layer sits in that order.
- **How to undo:** pass the Workspace's own mode to the gate again, in `ensemblr-daemon`'s `sessions/mod.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** `RepoKeyView.effective` is `Some` with `Provenance::BuiltIn` when only the built-in applies and it has a value: remote `origin`, `[".env*"]`, the switches' defaults, `concurrent`, `workspace-trusted`, the branch prefix `app.git` makes. It is `None` only when nothing applies (no `branch_from`, no script, no prompt).
- **Why:** the doc comment in `settings/repo.rs` says "`None` for the built-in default". Only part A sends and reads it, so the wire stayed as it was; the comment may need rewording.
- **How to undo:** `ensemblr-protocol`'s `settings/repo.rs` and the daemon's repository settings.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Merge-file, status and show failures report `GitCommand::Read`; Restore reports `GitCommand::Restore`.
- **Why:** `GitCommand` has no `MergeFile`, `Status` or `Show`.
- **How to undo:** add the variants to `GitCommand` in `ensemblr-protocol`'s `failure.rs`, and use them in `ensemblr-daemon`'s `git/cli.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** `managed.locked` locks a key when `true` sits at the key or at a group above it (`{ "git": true }`). Only `app` keys can be locked.
- **Why:** the managed trees mirror `app`.
- **How to undo:** `ensemblr-core`'s `config/managed.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** A missing `config.json` counts as parsed defaults. `last_good_at_ms` is set by the first file that parses.
- **Why:** the plan didn't cover a missing file.
- **How to undo:** the daemon's config service, `ensemblr-daemon`'s `user_config/`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The daemon reads `ENSEMBLR_NEXT_ROOT` and `ENSEMBLR_NEXT_DIRS` from its own environment to lock the root (`root_from_environment`). No test sets them.
- **Why:** `Config` doesn't carry the root's source. A test would need an `unsafe` `set_var`.
- **How to undo:** carry the root's source in `Config`, and drop the read in `ensemblr-daemon`'s `root.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The root verdict's home is `$HOME`. The forbidden places come from `paths::forbidden`.
- **Why:** it is the one list.
- **How to undo:** `ensemblr-core`'s `paths.rs` and `ensemblr-daemon`'s `root.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** A merge preview's token is `<project>.<workspace>.<hash>` and keeps no state in the daemon, so it works once.
- **Why:** publishing changes the Workspace's file, which moves the hash.
- **How to undo:** `ensemblr-daemon`'s `repo_settings/merge.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Snapshots go to `<data>/settings-snapshots/<project>/<utc>-{workspace,root}.toml`. The merge writes its scratch files to a folder there and removes it.
- **Why:** the plan didn't fix the place.
- **How to undo:** `ensemblr-daemon`'s `repo_settings.rs` and `repo_settings/merge.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Repository > Environment leaves out phase 14's Infisical names and secret values, and the run script picker lists names without icon glyphs.
- **Why:** Infisical is phase 14's, and the 57 icons aren't bundled in `ensemblr-ui`.
- **How to undo:** the Repository panes in `ensemblr-app`'s `ui/settings/`, and the icons in `ensemblr-ui`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** An archive under an older root is no longer deleted.
- **Why:** the root in use lives in the config service now (`root::current`, `root::places`), so a new root takes effect without a restart. The archive's two delete guards check that root, which errs on the safe side.
- **How to undo:** the delete guards in `ensemblr-daemon`'s `workspaces/archive.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** `TerminalConfig::from_raw` (phase 9) still reads the raw file, so a managed lock on a terminal setting doesn't reach the terminals.
- **Why:** phase 9's reader predates the config model.
- **How to undo:** read the terminal settings from the resolved config, in `ensemblr-core`'s `terminal/config.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The root check passes on a shared verdict when the store already has Projects or Workspaces. Otherwise it warns `root_shared`.
- **Why:** the plan didn't cover a root that is already in use.
- **How to undo:** `ensemblr-daemon`'s `setup/checks.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The Keyring check exists on Linux only. Shell, Keyring and Linear stay Pending until phase 9's capture and phase 14's services feed them.
- **Why:** nothing feeds those checks yet.
- **How to undo:** `ensemblr-daemon`'s `setup/checks.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Claude Code's sign-in fix is `claude auth login`. The Codex and Pi install commands are the ones on their vendors' pages, checked in October 2026.
- **Why:** the plan didn't give the commands.
- **How to undo:** `ensemblr-daemon`'s `setup/fixes.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Open in passes a terminal target the folder through `-e`. Every launch goes through `setsid --fork` with only the display and session variables (`DISPLAY`, `WAYLAND_DISPLAY`, `XDG_*` and the like), never `ENSEMBLR_*`. On Wayland a launched app may not take focus.
- **Why:** GPUI gives no activation token.
- **How to undo:** `ensemblr-daemon`'s `open_in/linux.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The diagnostics bundle has no daemon uptime, and it writes problems as their wire codes.
- **Why:** nothing on the wire carries the uptime.
- **How to undo:** `ensemblr-daemon`'s `diagnostics.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The daemon re-scores file hits with nucleo so the palette's groups compare. `FilesIndex::Ready { count }` carries the number of hits, with a `shortcut:` comment.
- **Why:** `IndexState::Ready` has no size.
- **How to undo:** `ensemblr-daemon`'s `palette.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Recent remembers a command by its debug name, so renaming a command drops it from Recent.
- **Why:** the plan didn't say how Recent names a command. It is kept in a field of phase 7's `SavedLayout`.
- **How to undo:** `ensemblr-app`'s `model/palette.rs` and `state/layout.rs` (`SavedLayout`).
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Open in shows only on a Workspace's view. Copy path needs the Workspace's model, so for a Workspace never opened it says "Open the workspace once…".
- **Why:** Copy path needs the Workspace's folder, which only the test-only `AppState::model` gave.
- **How to undo:** `ensemblr-app`'s `model/open_in.rs` and `state/open_in.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** A file picked in the palette selects its Workspace and shows All files.
- **Why:** phase 10's file view can't be opened by path from outside the Main window yet.
- **How to undo:** `ensemblr-app`'s `model/palette.rs`, once phase 10's view opens by path.
- **ADR:** none.
- **Undone (2026-12-28):** the pick now opens the file in a preview tab, and the palette lists no folders.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** A gh failure in a new Project reports `GhFailed { command: ApiUser }`. A failed `git init` or empty commit is `internal`, and the folder is removed.
- **Why:** `GhCommand` has no `RepoList`, `RepoCreate` or `ApiOrgs`, and `GitCommand` has no `Init` or `Commit`.
- **How to undo:** add the variants in `ensemblr-protocol`'s `failure.rs` and use them in `ensemblr-daemon`'s `quick_start.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Setup follows the hub until no Harness is unprobed, 20 s at most.
- **Why:** nothing public outside `sessions` waits for the start's Harness probe.
- **How to undo:** `ensemblr-daemon`'s `setup/`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** A refused change shows under its row with the failed mark and colour, and isn't announced to a screen reader.
- **Why:** GPUI has no live-region API.
- **How to undo:** `ensemblr-app`'s `ui/settings/row.rs`, once GPUI has one.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Offline (snapshots, tests) Appearance paints the palette, contrast and code theme only. The mode and reduced motion stay as the runner set them.
- **Why:** the plan didn't cover Appearance without a daemon.
- **How to undo:** `ensemblr-app`'s `model/appearance.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** A value that looks like a secret can't be added in Environment until phase 14's keyring. It never goes into `config.json`.
- **Why:** secrets wait for phase 14's keyring.
- **How to undo:** `ensemblr-app`'s `ui/settings/environment.rs` and `model/settings/panes.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Diagnostics shows the daemon's version, the settings file and the root, and the protocol in developer mode. The pid, uptime, socket and log are in part B's bundle.
- **Why:** the wire has no facts request.
- **How to undo:** `ensemblr-app`'s `ui/settings/diagnostics.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The Models catalogue is asked for once per run, when Models first opens.
- **Why:** the plan didn't say when to ask.
- **How to undo:** the Models pane in `ensemblr-app`'s `ui/settings/`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The code theme picker writes the family's dark id, unless the stored id is already that family.
- **Why:** the plan didn't say which id a family stores.
- **How to undo:** `ensemblr-app`'s `model/appearance.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Integrations shows dictation and a slot for phase 14's accounts. The dictation key waits for the keyring.
- **Why:** phase 14 brings the accounts and the keyring.
- **How to undo:** the Integrations pane in `ensemblr-app`'s `ui/settings/`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** `ConfigModel` keeps the client it subscribed with. After a reconnect the subscription reopens by itself, and requests go through that client.
- **Why:** the plan didn't say which client the model uses.
- **How to undo:** `ensemblr-app`'s `state/config.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The bench's `open_settings` leaves Settings between two opens, so each open builds its pane cold.
- **Why:** the plan didn't say whether the measured opens are cold.
- **How to undo:** `ensemblr-app`'s `app/bench/settings.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Plan §3.6 #12's field diagnostic renders on Appearance.
- **Why:** the plan puts it on General with `theme: "blue"`, but the theme row is on Appearance (plan §1.2).
- **How to undo:** the scene in `ensemblr-app`'s `ui/snapshots/`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The chat tabs' preferences and Terminal agents come from the config model's snapshot into `AppState`, confirmed values only.
- **Why:** the chat tabs and `TerminalCtx::of` read `AppState`, not entities (phase 8's step 0, phase 9 C's merge step 5).
- **How to undo:** read them from `Prefs` in each view.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** `app.general.desktopNotifications` and `notificationSound` leave `INERT`.
- **Why:** phase 8's notifier reads them now.
- **How to undo:** put them back in `INERT`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The diff's and the terminals' colour-blind sets follow `ensemblr_ui::theme::palette`. Phase 10's `DiffSet` global is gone.
- **Why:** one source for the palette Appearance applied.
- **How to undo:** set a global beside `theme::apply` and read it in `ui::review::palette`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The personal layer takes effect. A personal Permission mode sits under the Workspace's own and over `config.json`'s rules. A personal variable map sits between `config.json`'s rules and the committed map. Personal git switches sit under the committed value. The action prompts take `layers::prompts::resolved`: yours, then the committed text, then `config.json`'s `actionPreferences`.
- **Why:** the order part A's Repository panes show. Phase 10 read the committed `[prompts]` only, waiting for this.
- **How to undo:** drop the personal layer in `sessions::mode_of`, `sessions::launch::settings` and `review::settings`, and pass `committed.prompts` to `BriefContext` again.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** There is one `config.json` diagnostic sentence, part C's (`strings::settings_rows::diagnostic`, which names choices as the rows do). Part A's `config_diag::text` is gone; its `problem` and `toml_text` stay for the Repository panes.
- **Why:** the two said the same thing in two ways, and part A's was used nowhere.
- **How to undo:** restore part A's `text` and use it in `ui::settings::row`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The settings merge preview diffs with phase 10's histogram line diff (`stats::side::hunks`) and wears review's diff colours.
- **Why:** part A's own LCS indexed past rust-doctor's rules, and the preview now follows the colour-blind palette.
- **How to undo:** none needed; the default palette's colours are the ones part A hard-coded.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The wizard runs every check again when it opens, not on each step.
- **Why:** a re-run from Help should show what changed since the last one, and on a first run the checks are fresh from the daemon's start.
- **How to undo:** call `Setup::recheck` in `Onboarding::proceed` too.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** When the app runs, the bench's first repo gets 10,000 more files (`notes/n000/` to `notes/n099/`), so every Workspace of that Project has them, and `palette_typing` types over the visible one.
- **Why:** plan §3.7's 10,000-file Workspace.
- **How to undo:** drop `setup::many_files` and give `palette_typing` another Workspace.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The Repository scenes open the Main window on `View::Settings(Route { pane, project })` with the usual config snapshot, as part A's merge step 2 asked.
- **Why:** they show part C's shell and badges, as the app does.
- **How to undo:** restore part A's stand-in frame in `ui/snapshots/repo_settings.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** Each Repository pane has a line under its name saying what it is for, as the You panes do. Diagnostics shows a Harness that another one stands in for as Optional, dimmed, with a grey mark.
- **Why:** the taste pass. The Repository panes had a blank band where the line goes. Diagnostics showed Codex and Pi as red "Needs fixing" while it said Ensemblr was ready, and the setup model's `Role::Optional` already said they weren't needed.
- **How to undo:** set the Repository arms of `strings::settings_rows::pane_line` back to `""`, and pass `false` to `check_row` in `ui/settings/diagnostics.rs`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** The bench driver blurs the window after `open_settings` and `palette_typing`, as it does after the other typing steps.
- **Why:** a text field those steps left focused blinked its caret through the idle window, and the app measured 2.3 to 2.4 % idle CPU against the 1 % budget. A focused field's caret is the app working as meant, not a leak.
- **How to undo:** drop the blur at the end of `app/bench/settings.rs`'s `play`.
- **ADR:** none.

### 2026-10-26 07:00 · Phase 15 (TSC-327)
- **Decision:** `ENSEMBLR_SCENES=prefix,…` makes `just ui-snapshots` render only the Ensemblr scenes whose names start with one of the prefixes. Unset, it renders them all.
- **Why:** a full run takes about an hour at five sizes, two themes and two chromes; a phase's own scenes take minutes.
- **How to undo:** remove the filter in `render_the_ensemblr_app` and its sentence in AGENTS.md.
- **ADR:** none.

### 2026-10-26 06:00 · Phase 9 (TSC-321)
- **Decision:** When the daemon starts, a Session's unread count is 1 if anything after its read marker isn't the user's own prompt, else 0. Entries that arrive after the start add to it as before. Where each timeline ends is read from its last row, one row per Session.
- **Why:** the start counted every unread entry of every Session and grouped the whole `timeline` table. On the soak's 236 MB store that took 65 ms with the store in the page cache and 2 s without, and it grew with the store, against the 200 ms `daemon_ready` budget. The app only shows whether a Session has something unread.
- **How to undo:** `ensemblr-daemon`'s `sessions::unread` back to a `COUNT(*)`, a few lines. An exact count that doesn't grow with the store needs the count kept in the store.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A shown text stops at 20,000 lines or 1 MiB, whichever comes first, cut at the byte (lossy UTF-8).
- **Why:** the plan didn't fix where a shown text stops.
- **How to undo:** `ensemblr-daemon`'s `stats/side.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Text that isn't UTF-8 is shown lossily. Hunks and line numbers come from the bytes.
- **Why:** the plan didn't cover other encodings.
- **How to undo:** `ensemblr-daemon`'s `stats/side.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Textconv drivers don't run (mode `ToGit`). The `binary`, `-diff` and eol attributes apply.
- **Why:** the plan didn't say which attributes apply.
- **How to undo:** `ensemblr-daemon`'s `stats/side.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A worktree file over 8 MiB is hashed raw, without the eol conversion. A `shortcut:` comment says when to change that.
- **Why:** the plan didn't cover large worktree files.
- **How to undo:** `ensemblr-daemon`'s `stats/side.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Renames in All changes and Uncommitted are exact only: a deleted file paired with a staged added file of identical content. Commits use gix's rewrite tracking. An unstaged move shows as deleted plus untracked.
- **Why:** that is how `git status` shows an unstaged move.
- **How to undo:** `ensemblr-daemon`'s `review/changes/lists.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A path that isn't a `RepoPath` (a component starting with `-`, or not UTF-8) is left out of review's lists. Phase 4's counts still include it.
- **Why:** the plan didn't cover paths that `RepoPath` refuses.
- **How to undo:** `ensemblr-daemon`'s `review/changes/lists.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A deleted file is marked viewed by its old content.
- **Why:** the plan didn't cover deleted files.
- **How to undo:** `ensemblr-core`'s `review/viewed.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `ListCommits` lists nothing without a Base branch.
- **Why:** the plan didn't cover a Workspace without a Base branch.
- **How to undo:** `ensemblr-daemon`'s `review/changes.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `patch` leaves out the first file that doesn't fit and every file after it.
- **Why:** the plan didn't say what a patch over its limit keeps.
- **How to undo:** `ensemblr-core`'s `review/patch.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `ReadWords` answers only hunks with lines on both sides inside the shown texts.
- **Why:** the plan didn't say which hunks get word diffs.
- **How to undo:** `ensemblr-daemon`'s `review/changes.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `sessions_running` counts the Workspace's Sessions that are Starting, Running, or waiting on an approval or an answer.
- **Why:** the plan didn't say which states count.
- **How to undo:** `ensemblr-daemon`'s `review/changes/requests.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `ReadText` of `~` reads `$HOME`. A file outside the worktree is read as it is on disk.
- **Why:** the plan didn't cover paths outside the worktree.
- **How to undo:** `ensemblr-daemon`'s `review/changes/files.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Each blocking read opens its repository on its own thread, as phase 4's stats do.
- **Why:** gix's `ThreadSafeRepository` is `Send` only with its `parallel` feature, which stays off: it shows no measured win and makes status threaded.
- **How to undo:** turn on gix's `parallel` feature and share one repository, in `ensemblr-daemon`'s `review/changes.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The core benches for `rows` and `relocate` are groups in the daemon's `diff_engine` Criterion bench.
- **Why:** it keeps core's `Cargo.toml` untouched. The Histogram and word groups make the same gix calls as the engine, which is private to the daemon crate.
- **How to undo:** move the groups to a bench in `ensemblr-core`, from `ensemblr-daemon`'s `benches/diff_engine.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Ready (Needs you) means `mergeable: MERGEABLE` and `mergeStateStatus` CLEAN or HAS_HOOKS. Any failed or cancelled check shows Failing first.
- **Why:** the plan didn't map GitHub's states.
- **How to undo:** `ensemblr-core`'s `review/pr.rs` and `ensemblr-daemon`'s `review/github/parse.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A check that `--required` doesn't list blocks nothing; one whose status is unknown counts. `--admin` is passed only when the override is asked for and checks do block.
- **Why:** the plan didn't say which checks block a merge.
- **How to undo:** `ensemblr-daemon`'s `review/github/fetch.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A merge of a PR already merged answers its close-out, so it is idempotent. A PR still open after `gh pr merge` succeeds is read again a second later, then answers Queued.
- **Why:** the plan didn't cover a repeated merge or a merge queue.
- **How to undo:** `ensemblr-daemon`'s `review/merge.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The close-out runs as whoever is merging when a refresh sees the merge first.
- **Why:** so an agent's merge never archives.
- **How to undo:** `ensemblr-daemon`'s `review/merge/close_out.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A GitHub issue counts as AlreadyDone when `gh issue view <n> --repo <owner/name> --json state` says CLOSED. It is closed by number, with `--repo` from its link.
- **Why:** the plan didn't say how an issue's state is read.
- **How to undo:** `ensemblr-daemon`'s `review/merge.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The remote counts as off GitHub when `gh repo view` says no remote points at a GitHub host, and that is cached for the daemon's run. `repo_github` is read once and never refetched.
- **Why:** the plan didn't say how often to ask.
- **How to undo:** `ensemblr-daemon`'s `review/github/store.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Review threads are read on the first refresh, while Checks shows, or when the PR's comment count moved. The deployment is read only while Checks shows.
- **Why:** the plan didn't say when to read them.
- **How to undo:** `ensemblr-daemon`'s `review/github/refresh.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A tool call counts when any string in its input holds `gh pr create|merge|ready|edit|close`. A command seen refreshes now and again at +10 s and +30 s, and a sent Create or Update PR action schedules the same two.
- **Why:** the plan didn't fix what an agent's PR command looks like.
- **How to undo:** `ensemblr-daemon`'s `review/github/monitor.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `RefreshPullRequest` waits for the refresh and fails with its code. `AppFocused` only pokes.
- **Why:** the plan didn't say whether a refresh request waits.
- **How to undo:** `ensemblr-daemon`'s `review/github.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Document names are `review-<file>-L<line>-<8 hex>.md`, `github-<file>-L<line>-<id>.md` and `diff-<file>.md`.
- **Why:** the plan didn't fix the names.
- **How to undo:** `ensemblr-core`'s `review/comment.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The merge preview works out the base plan without fetching: level with or behind its remote means FastForward.
- **Why:** the plan didn't say whether the preview fetches.
- **How to undo:** `ensemblr-daemon`'s `review/merge/preview.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The deadline queue is a `BTreeSet<(Instant, WorkspaceId)>` with each Workspace's deadline beside it, not the contract's `BTreeMap<Instant, WorkspaceId>`.
- **Why:** the map would drop a Workspace when two round to the same 5 s boundary.
- **How to undo:** `ensemblr-daemon`'s `review/github/queue.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The Review Session is named with `RenameSession` after `StartSession`.
- **Why:** `NewSession` has no name.
- **How to undo:** add a name to `NewSession` in `ensemblr-protocol`, and use it in `ensemblr-daemon`'s `review/github/actions.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `config/agents.rs` parses `reviewModel` and `reviewThinkingLevel`; they left its pass-through list.
- **Why:** `app.models` is parsed there.
- **How to undo:** `ensemblr-core`'s `config/agents.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A gap's key is its start line in the diff with no gap open.
- **Why:** so a partly opened gap can still be found.
- **How to undo:** `ensemblr-app`'s `model/review/diff_rows.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A GitHub thread is drawn at its line on the new side.
- **Why:** the plan didn't say which side.
- **How to undo:** `ensemblr-app`'s `ui/review/code_surface/thread.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The panel's tab and folder state are kept per Workspace in memory, not across restarts.
- **Why:** the plan didn't say whether they persist.
- **How to undo:** `ensemblr-app`'s `state/review.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The code surface's toggles (split, wrap, hidden characters, whole file, Markdown source) are app-wide and in memory. They're live whenever the Main window is open.
- **Why:** the plan didn't say whether they are per file or kept.
- **How to undo:** `ensemblr-app`'s `state/review.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `Facts` reads only the target Workspace's summary: its PR pill and file count. Row and thread commands act on the document in front, else the Changes row under the cursor. Thread commands act on the thread last pointed at.
- **Why:** the plan didn't say what the review commands act on.
- **How to undo:** `ensemblr-app`'s `command/review.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Under 900 px the split toggle is disabled, its tooltip says why, and the surface stays unified. The toggle shows Unified chosen instead of keeping Split lit while it is disabled.
- **Why:** Unified is what the surface shows at that width.
- **How to undo:** `ensemblr-app`'s `ui/review/code_surface/header.rs` and `state/review/code_doc.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Highlighting skips files over the display cap. The text cache holds 32 MiB and the colours 32 MiB, counted in bytes, not the plan's 128 MiB and 32 texts.
- **Why:** the app's memory work counts both caches in bytes (ADR 0120).
- **How to undo:** `ensemblr-app`'s `state/review/text_cache.rs` and `state/review/highlight.rs`.
- **ADR:** 0120.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Word diffs are asked for the hunks within a screen either side, 60 ms after scrolling stops.
- **Why:** the plan didn't say when to ask.
- **How to undo:** `ensemblr-app`'s `state/review/code_doc/interact.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A Markdown image inside the worktree is drawn from its absolute path, and one outside shows its alt text. The worktree root comes from reading the document as an `External` file.
- **Why:** the plan didn't cover images outside the worktree.
- **How to undo:** `ensemblr-app`'s `ui/review/markdown_preview.rs` and `model/review/markdown_doc.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Go to File waits 30 ms after the last key. Enter opens the file; Cmd+Enter attaches it.
- **Why:** the plan didn't fix the delay or the keys.
- **How to undo:** `ensemblr-app`'s `ui/review/file_search.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `ReviewState::new(app, cx)` stays as frozen, and `laid_out_by(layout, cx)` beside it gives the state the window's layout. A state made without it treats the panel as closed.
- **Why:** the state needs the window's `Layout`: Checks is followed only while the panel is open on its tab, and Show Changes opens the panel.
- **How to undo:** `ensemblr-app`'s `state/review.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `DisabledReason::Review(ReviewReason)` carries the review commands' reasons, as `Terminal(..)` does phase 9's.
- **Why:** phase 7's `DisabledReason` had no reasons for them, and one delegating variant keeps them in review's table.
- **How to undo:** `ensemblr-app`'s `command.rs` and `command/review.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** Unchecked Viewed boxes keep their low contrast in dark mode.
- **Why:** it is gpui-component's checkbox, the same everywhere in the app; phase 15's theme work is the place for it.
- **How to undo:** fix the checkbox's colours in the theme, in `ensemblr-ui`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A file, a diff or a conflict that review opens shows as a preview tab after the chat tabs, its code surface over the centre while it is in front. There is one file to a tab. The tab not kept is italic and takes the next file opened; a double click or Keep Preview Tab Open (⌘⇧O) keeps it. Close Tab closes the tab in front, a preview while one is. A chat tab brought to the front (a click, ⌘1 to ⌘9, next or previous) hides the preview without closing it. A preview for a Workspace that isn't shown is ignored. Preview tabs never go in "N more", and a `shortcut:` comment says when to change that.
- **Why:** plan §1.4. The previews live in `TabsModel` as plain data, and `ChatTabsView` makes the surface when its tab comes to the front and drops it when it goes, so a preview tab behind holds no rows.
- **How to undo:** `ensemblr-app`'s `model/chat.rs` (`model::chat::previews`) and `ChatTabsView`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The Changes rows and the check rows carry accessible names ("README.md, Modified", "bench: Failed"). Strings the app never showed (`MERGED_NEXT`, `WAITING`, `replies`, `OURS`, `THEIRS`, `MARKERS`, `IMAGE_OUTSIDE`) are deleted.
- **Why:** the status letter and mark were unlabelled.
- **How to undo:** `ensemblr-app`'s `ui/review/changes.rs` and `ui/review/checks/rows.rs`; the deleted strings are in git before this commit.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** A conflict shown unified, below 900 px, says "ours first, then theirs" instead of "on the left / on the right".
- **Why:** there is no left or right in the unified view.
- **How to undo:** `ensemblr-app`'s `strings/review/surface.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** When the app is measured, the bench seeds a diff fixture: `big.rs` and `big.ts` (12,000 lines each, 4,800 changed in 400 hunks, 14,002 rows unified) and 1,000 changed small files in the visible Workspace. The app opens the big files' diffs 30 times cold (each file's last line rewritten first, so neither cache has it) and 30 warm, then scrolls `big.rs` 30 s unified and 15 s split at 3,000 px/s with a page jump every second. `app_diff_open_first_paint` (worst open, 150 ms) and `app_diff_scroll_frame_p99`/`_max` (8.3/16.7 ms) gate them; the warm opens are reported, not gated.
- **Why:** the plan's 60 s and 30 s scrolls are shortened to keep the bench's length. `changes_update_latency` and `read_file_diff_daemon` aren't measured: they need daemon-side timestamps the protocol doesn't carry.
- **How to undo:** `ensemblr-bench`'s `diff.rs` and `app/run.rs`, and the app's bench driver in `app/bench/`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** `just bench-soak` soaks the app too. After the daemon's 30-minute load, the app plays about 45 s of use 48 times: stream, the dock, the composer, the long transcript, the big diffs, switches that end on the visible Workspace, the Board, then the Workspace again. `app_soak_rss_growth` gates the growth of its median RSS in the last minute against the minute before its fifth, at 5% (ADR 0108). The app's RSS once a second goes in `report.json` on every run. The app's bench driver turns GPUI's tracing off and on before each step.
- **Why:** with tracing on, every thread keeps up to 16 MiB of task timings the bench never reads. Over the soak they made the app's RSS floor rise from 213 to 340 MB (32.7% growth); with the reset the soak measured -1.3%.
- **How to undo:** `ensemblr-bench`'s `lib.rs` (`app_soak_rss_growth`) and the app's bench driver in `app/bench/`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The review scenes show their code surface in a real preview tab under the chat strip instead of laying it over the centre. The merge scenes count the checks the panel behind them lists.
- **Why:** the app now shows review's documents as preview tabs.
- **How to undo:** `ensemblr-app`'s `ui/snapshots/review.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 10 (TSC-322)
- **Decision:** The app's binary allocates with jemalloc in one arena, with its background thread on Linux, and hands tree-sitter jemalloc's functions before anything parses. The code surface colours one file at a time on one semaphore, and a document that goes before its turn parses nothing. heaptrack no longer sees the app's allocations.
- **Why:** with glibc the app's RSS reached 1,160 MB in the bench, against a live heap of 300 MB at its peak by heaptrack. GPUI's thread per core each got a glibc arena, and tree-sitter's C allocations, tens of MB a parse of a 12,000-line file, never went back. It now peaks at 331 to 334 MB.
- **How to undo:** `ensemblr-app`'s `main.rs` and the highlighter's semaphore in `state/review/highlight.rs`.
- **ADR:** 0120.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The login shell's `PATH` is asked for only when `Config::harnesses` is on. Otherwise terminals get `Config::path`.
- **Why:** so tests, and `ENSEMBLR_NEXT_HARNESSES=0`, never run the user's startup files.
- **How to undo:** `ensemblr-daemon`'s `terminals/login_path.rs` and `terminals/env.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The login shell is the passwd record's, else `SHELL`, else `/bin/sh`. Scripts run under the first of `/bin/sh`, `/bin/bash`, `/bin/zsh`. This reverses plan Q2's order (zsh first) and the 2026-10-24 entry that followed it.
- **Why:** the review asked for a POSIX shell first.
- **How to undo:** the shell list in `ensemblr-daemon`'s `terminals/mod.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** A setup started from the dock is a plain terminal. Only the setup runner writes the mark and the Workspace's `SetupState`, and it waits for a dock-started setup it finds running.
- **Why:** the plan didn't say what a setup started by hand records.
- **How to undo:** `ensemblr-daemon`'s `workspaces/setup.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The archive script's output goes nowhere now that the setup log is gone. It gets the terminals' variables and `PATH` with `spawn::QUIET` put back.
- **Why:** it has no pane, as in 0.2, so nothing could answer a prompt.
- **How to undo:** `ensemblr-daemon`'s `workspaces/archive.rs` and `terminals/env.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `history_ansi` takes a program off the alternate screen first. It's only called right before a terminal stops.
- **Why:** so a Shell saved with vim open restores the shell's history, not vim's screen.
- **How to undo:** `ensemblr-terminal`'s `serialize.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `stop` reaches a script that has exited but left a process holding the PTY. The program's process is waited for with `waitid(WEXITED | WNOWAIT)` and reaped only once nothing holds the PTY.
- **Why:** so its pid, and so its group's id, can't be reused while anything may be signalled. After the reap nothing is.
- **How to undo:** `ensemblr-terminal`'s `pty.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** An answered prompt stays answered while the cursor line is unchanged.
- **Why:** so a redraw can't offer it twice.
- **How to undo:** `ensemblr-daemon`'s `terminals/ops.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** Inverse cells with default colours go out as RGB from the client's palette. Before any client sends a palette, a plain dark one stands in.
- **Why:** the wire's `Default` can't mean "the default foreground, as background".
- **How to undo:** `ensemblr-terminal`'s `emulator.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The fold runs only after a change, and once when a watcher is added. A shell's frame after a command is a full one.
- **Why:** alacritty always counts the cursor's row as damaged. zsh's line editor leaves insert mode on each return, which alacritty treats as full damage. The bench should watch for it (plan risk 2).
- **How to undo:** `ensemblr-terminal`'s `frames.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The Terminal agents' flags were checked against `claude --help`, `codex --help` and `codex resume --help`. `vibe`'s constants stay as 0.2's harness doc gives them.
- **Why:** `vibe` isn't installed.
- **How to undo:** the agent constants in `ensemblr-core`'s `terminal.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** A restore that fails, such as a harness no longer installed or a spawn error, drops the row. The log stays in `.context/` until something overwrites it.
- **Why:** the plan didn't cover a failed restore.
- **How to undo:** `ensemblr-daemon`'s `terminals/persist.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `Admission::admit` is the queue's seam: it admits at once, and each entry holds its `Permit` until its process ends.
- **Why:** the compute queue is phase 11's.
- **How to undo:** `ensemblr-daemon`'s `terminals/mod.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `MouseInput.line` and `col` are 0-based screen cells; the encoders add 1.
- **Why:** the contract didn't say where cells count from.
- **How to undo:** `ensemblr-core`'s `terminal/input.rs` and `terminal/encode.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The UTF-8 mouse format caps cells at 2015. A wheel release sends nothing, and a release with no button is code 3.
- **Why:** the contract didn't cover these edges.
- **How to undo:** `ensemblr-core`'s `terminal/encode.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** In port detection, any byte above ASCII ends the digits. Digits that are the very last thing a script ever prints are never reported, because they wait for the next chunk.
- **Why:** the contract didn't say where a port ends.
- **How to undo:** `ensemblr-core`'s `terminal/listening.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** Links are lowercase `http://` and `https://` only. A link ends at whitespace, `"`, `'`, `` ` ``, `<` or `>`, and drops trailing `.,:;!?` and any closing bracket it didn't open.
- **Why:** the contract didn't fix what a link is.
- **How to undo:** `ensemblr-core`'s `terminal/links.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The returned prompt is trimmed at both ends. A Greek prompt in capitals without its accent isn't matched.
- **Why:** the contract didn't cover these cases.
- **How to undo:** `ensemblr-core`'s `terminal/prompt.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `script_label` splits on `-`, `_` and whitespace, drops empty words and capitalises the first letter only (`API--docs` is `API docs`).
- **Why:** the contract didn't fix the rule.
- **How to undo:** `ensemblr-core`'s `terminal.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `terminalFont` is trimmed, and a blank one means the default. The sizes take integers only.
- **Why:** the contract didn't say how to read them.
- **How to undo:** `ensemblr-core`'s `terminal/config.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** In the redactor, of two values that start at the same byte the longer wins, and a shorter match waits while a longer value could still finish in the next chunk. The echo mask covers an echo that ends before the chunk's first newline, and is forgotten once that newline goes out.
- **Why:** the contract didn't cover overlapping values or echoes split across chunks.
- **How to undo:** `ensemblr-core`'s `terminal/redact.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** CLI lines look like `<id>  run dev-server  running  :5173  waiting for a password  restored  <title>`. States read `exited 130`, `killed by signal 9`, `failed to start: no shell`.
- **Why:** the contract didn't fix the format.
- **How to undo:** `ensemblr-cli`'s `terminal.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `terminal start` needs exactly one of `--shell`, `--setup`, `--run [NAME]` and `--agent`, and `--restart` goes only with `--run`. A mistake is a usage error (exit 2) before the daemon is reached.
- **Why:** step 0's arguments had two holes: `--shell --restart` was accepted, and `start` with no flag had nothing to start.
- **How to undo:** `ensemblr-cli`'s `terminal.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The bench runs one printer per Workspace at 20 lines a second, with every 5th line stamped: 200 lines a second in the full run and 40 in the gate run. The stamp starts its line. After subscribing, the bench sends `Resize` to 120 × 30 as the dock would. The printer is the `ensemblr-bench` binary itself, and a path with a quote, a backslash or a control character is refused at setup. `daemon_rss_per_terminal` compares RSS just before the printers start with RSS 5 s after. The report's `schema` is 3.
- **Why:** the stamp starts its line so wrapping at 80 columns can't split it.
- **How to undo:** `ensemblr-bench`'s `printer.rs`, `terminals.rs` and `setup.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `terminal_frames_out` and `terminal_bytes_out` count what the bench's client received for the visible terminal: frames, and each frame's JSON without the envelope.
- **Why:** `DaemonMetrics` has no terminal counters, and a daemon-side count needs a protocol change.
- **How to undo:** add terminal counters to `DaemonMetrics` in `ensemblr-protocol`, and read them in `ensemblr-bench`'s `terminals.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `app_cpu_hidden_terminals` is the app's CPU in the bench's hidden window less its CPU in the idle window. The baseline is P5's idle window, not a separate one.
- **Why:** the conditions match: no terminals, Sessions idle.
- **How to undo:** `ensemblr-bench`'s `bench.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** A running Shell's, Terminal agent's or run script's tab shows the idle ring, not the working arc. Only Setup shows the working arc while it runs. The bench's measured run now ends on the Workspace view, so its hidden window measures the collapsed dock instead of the Board.
- **Why:** nothing on those tabs is the user's to read, and fifty spinning arcs would redraw the bar for nothing. The soak ends on the Workspace view, and there the Run tab's arc, turning as long as the printer ran, redrew the window eight times a second: 1.5% of a core with nothing else happening, against `app_cpu_hidden_terminals`'s 0.3%.
- **How to undo:** the marks in `ensemblr-app`'s `model/dock.rs`, and the measured run's last step in the bench.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The open dock's tab bar sits on top of its pane; collapsed, the bar is all of it.
- **Why:** the plan didn't place the bar.
- **How to undo:** `ensemblr-app`'s `ui/dock.rs` and `ui/dock/bar.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** With no tab kept, a setup that runs or waits shows first, else the first Shell, else the default Terminal tab, whose Shell starts once per Workspace when it shows. Clicking that tab starts one even after the last one closed.
- **Why:** the plan's Q3.
- **How to undo:** `ensemblr-app`'s `model/dock.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** New Terminal and Launch Terminal Agent give the new terminal the keyboard. Switching Workspace never moves it.
- **Why:** the plan didn't say where focus goes.
- **How to undo:** `ensemblr-app`'s `command/terminals.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The dock opens at `Regions::dock_open`, clamped to `dock_max`. It can't be dragged taller yet.
- **Why:** the plan didn't fix the dock's height.
- **How to undo:** `ensemblr-app`'s `model/layout.rs` and `ui/main_window.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The Run picker starts the picked script in place of the one running. Restart on an ended Shell starts a new Shell and closes the old tab.
- **Why:** the plan didn't say what these do to the tab already there.
- **How to undo:** `ensemblr-app`'s `command/terminals.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** A font changed in `config.json` applies the next time a terminal shows.
- **Why:** the plan didn't say when a font change applies.
- **How to undo:** `ensemblr-app`'s `ui/terminal.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** Focus reports go out only when the program asked for them, and their refusals stay quiet.
- **Why:** the plan didn't cover focus reports.
- **How to undo:** `ensemblr-app`'s `state/terminal.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The wheel's notches count positive upward, into the history. The daemon decides what they mean.
- **Why:** the plan didn't fix the sign.
- **How to undo:** `ensemblr-app`'s `ui/terminal/mouse.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** Every left edge in the dock is at 12 px: the marks, the headers, the sentences and the grid.
- **Why:** the plan didn't fix the dock's inset.
- **How to undo:** `ensemblr-app`'s `ui/dock/`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** `AppState` keeps the dock on screen as plain data (`DockFacts`), folded by `state::dock` from the Workspace's detail.
- **Why:** `TerminalCtx::of` gets no GPUI context, so it can't read the `WorkspaceModel` entity.
- **How to undo:** `ensemblr-app`'s `model/dock.rs` and `state/dock.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The terminal's context menu has no Clear selection; a click clears the selection.
- **Why:** Clear selection has no command id.
- **How to undo:** add a command for it in `ensemblr-app`'s `command/terminals.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The macOS menu bar's Run submenu belongs to the Workspace on screen. `set_run_scripts` rebuilds the bar when its run scripts change.
- **Why:** the menu bar is set once, but the run scripts change with the Workspace.
- **How to undo:** `ensemblr-app`'s `state/dock.rs` and `command/menus.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** A connection's outbox is bounded in update bytes as well as frames. Past 8 MiB of encoded updates waiting, `Subscriber::send` answers `Full`, and the writer gives each update's bytes back once written. An update always fits an empty queue, so none is too big to ever go. A terminal subscription that finds it `Full` resyncs and backs off, as it did on a full frame queue.
- **Why:** the queue was bounded in frames only (4096). A client that stops reading kept getting terminal frames until the queue was full, and on a huge grid a frame can be up to `FRAME_BUDGET` (2 MiB).
- **How to undo:** `ensemblr-daemon`'s `outbox.rs` and `terminals/subscribe.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** Attach Selection to Chat is live. It copies the terminal's selection (`TerminalOp::Copy`) and puts it in the open chat tab's composer tray as stored text of kind `TerminalSelection`, named "Terminal selection". An empty selection attaches nothing. It is available wherever Copy is. This replaces the 2026-10-24 entry that kept it disabled.
- **Why:** phase 8's attachment store works now.
- **How to undo:** `ensemblr-app`'s `ui/terminal.rs` and `strings/terminals.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The bench writes the printer run script only when it has a printer, `Options::printer`, which the command line sets to the bench's own binary. The daemon's gate test runs without terminals and without `terminal_latency_p99`.
- **Why:** the gate test has no such binary, and would otherwise fail on a missing measure.
- **How to undo:** `ensemblr-bench`'s `lib.rs` (`Options::printer`) and `setup.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The pty test of a script that leaves a background job makes the job ignore SIGHUP. On macOS the test kills that job itself; on Linux it still checks that `stop` ends it.
- **Why:** when the shell, the session leader, exits, the kernel may hang up its group, and under load the job sometimes died before the test looked at it. On macOS the kernel revokes a PTY when its session leader exits, so a job that keeps the PTY open doesn't keep `stop` waiting there.
- **How to undo:** `ensemblr-terminal`'s `tests/pty.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The app's code that phase 7's crate-level `dead_code` expectation used to cover is used, test only, or deleted. The terminal palette's colour-blind sets keep an expectation of their own until phase 15 picks one.
- **Why:** phase 8 removed the crate-level expectation.
- **How to undo:** nothing to undo; phase 15 removes the palette's expectation.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** rust-doctor's 84 blocking findings across phases 9 and 10 are fixed in code, with no rule turned off. Every index and slice in production code goes through `get`, `split_at_checked`, slice patterns or iterators, with the same results for every valid input. The CLI's `terminal` command and the bench's `drive` are split into smaller functions.
- **Why:** the findings block `just doctor`, and fixing the code keeps every rule on.
- **How to undo:** nothing to undo.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** The dock prewarms the Workspace's terminal font, with its bold, italic and bold italic, through GPUI's `prewarm_fonts` on the background executor as soon as it learns the font. A font changed in `config.json` is prewarmed the next time the dock refreshes with it.
- **Why:** matching a font cosmic-text hasn't seen opens every installed face, about 9 ms, and it made the frame that opened the dock 15 to 22 ms long (`docs/gpui.md` §Fonts).
- **How to undo:** `ensemblr-app`'s `ui/terminal.rs`.
- **ADR:** none.

### 2026-10-26 04:00 · Phase 9 (TSC-321)
- **Decision:** On macOS a terminal selection reaches the clipboard only through Copy. Filling the primary selection and pasting it with a middle click are Linux only.
- **Why:** GPUI has no primary selection on macOS.
- **How to undo:** nothing to undo until GPUI has one; the code is in `ensemblr-app`'s `ui/terminal/mouse.rs`.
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
- **Reversed 2026-11-17:** the user asked for each Workspace to keep its dock open or closed; see "Each Workspace keeps its own dock open or closed" at the end.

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
  Superseded on 2026-11-10: a picture file shows as its picture (see "Pictures in the code
  surface").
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
- **Decision:** Archive commits the snapshot through a temporary index (copied from the worktree's, so `git add` stays fast), with `--no-gpg-sign` and the author `Ensemblr <howdy@ensemblr.dev>` (Ensemblr's GitHub account; `ensemblr@localhost` through 0.3.2) unless `Config.git_env` names someone; `.context/` is taken out of that index because git refuses an exclude pathspec that names an ignored path. The base branch moves only with `update-ref` and its old value, never while a worktree has it checked out. A fetch that takes over 10 s counts as offline.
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

## Title-band mark and About QA (2026-11-12)

- “All screens” includes the welcome screen, onboarding and offline states; hero wordmarks stay as they are (ADR 0166).
- Concierge-style About means its layout and facts with Ensemblr’s identity and license. Its proprietary dependency and Quit fallback do not carry over; Ensemblr already has its own Quit command.
- About becomes the home of version details, replacing General’s version section.
- Linear is disconnected in this Workspace; the phase scope change could only be recorded here.
- The user asked to skip long heavy compilation and tests. Full gates, snapshots and signoff are deferred; final verification uses formatting, source review and the PR’s non-compiling CI.
- Composer clearance follows Concierge’s actual footer `.pt_1()` (4 px), replacing Ensemblr’s former 12 px reserve. Final source comparison corrected the initial assumption that the 12 px gap was shared.

## Create PR in a Workspace with no chats (2026-11-12)

- An agent action with no chat to go to, Create PR among them, opens its new Session in the draft tab in front. That tab becomes the Session's and stays in front. The app names the Session's id in `SendAction` (`new_id`), as a draft's first message names it in `StartSession`. The protocol is at 19.
- The chat an action goes to is kept per Workspace, and a closed one no longer counts. A window kept one for every Workspace, so after the user visited another Workspace's chat the daemon refused the action as an unknown Session; and a Workspace whose only chat was closed sent the action to that hidden chat.
- Reported by the user: Create PR in a Workspace with no chats started a second chat in the background while the empty New chat tab stayed in front.
- A draft tab already opening or branching a Session isn't taken; the action then opens a Session in a tab of its own, as before.

## Clone list, `#` references, shadows, scrollbars, Linear editor, Infisical (2026-11-12)

- The clone dialog lists every repository the user reaches through `gh api user/repos` (affiliation owner, collaborator and organization member), newest first, up to 1000. `gh repo list` with no owner returned only the user's own. The dialog's search still filters that list.
- `#` in the composer is the one trigger for Linear issues, GitHub issues and pull requests. The Workspace's own pull request and linked issue come first. Digits match numbers, a Linear key shape matches identifiers, and other text matches titles. A pick inserts a Markdown link the agent can follow. Attaching the whole issue as a document behind a chip, as 0.2 does, is left for later. The new `ListIssues` request runs `gh issue list`, and the protocol is at 20.
- Soft shadows banded because GPUI renders into 8-bit targets without dithering. Halving the blur only narrowed the bands. The fix dithers both GPUI shadow shaders in vendored copies of `gpui-fast-apple` and `gpui-fast-wgpu`, patched in through `[patch.crates-io]` (ADR 0167), and the shadow recipes stay as they were.
- Every scrolling list and page that had no scrollbar now gets `ensemblr_ui::scrollbars::pane_edge`, the Projects sidebar, Files, Changes and the clone dialog among them. Rows keep the bar's strip clear (`GUTTER`) only where text runs to the right edge.
- The Linear editor keeps its State, Assignee and Priority pickers. They were empty because Linear refused the metadata query, which scored about 18,980 points against its 10,000 limit. The query now asks for 100 teams of 30 states, and a test scores every query. The open issue also gets Open in Linear.
- Add Machine Identity stays open with what was typed when the daemon's Universal Auth login fails, and shows why above its buttons. It closes once the identity is kept.
- Send with reads ↩ and ⌘↩ on the Mac, as its menus and the Shortcuts list write keys, and Enter and Ctrl+Enter on Linux.
- The user asked to skip long compiles and tests. Verification is narrow tests, Clippy on the touched crates and the PR's non-compiling CI. Snapshots, `just check` and the shadows on screen are unchecked.

## Scrollbars only while in use (2026-11-12)

- Reported by the user: scrollbars stayed visible at rest. On a Mac set to Show scroll bars: Always, or Automatically with a mouse plugged in, `ensemblr_ui::scrollbars` kept every bar shown, as the system asked.
- Every bar in both apps now hides at rest on every system. It shows while its area scrolls and while the pointer is on its 16 px strip, and fades a second after, as Linux bars already did. The Mac's setting is no longer read. The change is in the shared crate, so Concierge's bars follow too.
- "Interacting with the surface" is read as scrolling it or pointing at the bar. Pointing anywhere else in the pane doesn't bring a bar back: gpui-base's `Hover` mode tracks only the bar's strip, and showing bars on any hover would mean tracking the pointer around each of the forty-odd panes.

## `#` picks as chips (2026-11-12)

- Reported by the user: a `#` pick put a Markdown link in the draft. It now attaches the issue or pull request as a chip, as `@` attaches a file. The chip reads `TSC-326`, `#42` or `PR #42` beside Linear's mark, GitHub's open issue mark or the pull request mark, and the sent prompt shows the same chip.
- A click on a Linear issue's chip opens it in the Linear view, through the account whose organization's `urlKey` its page names. With no such account on this Machine, it opens in the browser. A GitHub issue's or pull request's chip opens its page in the browser. Only `http` and `https` addresses open, since a message can come from another Machine.
- The agent still reads a Markdown link to the page, as before (`[PR #42](https://…)`). An `<attached_file>` block names a file to read, and a page isn't one. Attaching the issue's text as a document, as 0.2 does, is still left for later.
- A link is an attachment of three new kinds, `linear_issue`, `github_issue` and `pull_request`, with the page's URL in `path`. The composer's chip, the sent prompt's chip and their clicks all find an attachment by `path`, so a separate URL field would have needed a second route through each. The daemon refuses stored text of these kinds. The protocol is at 22.
- A pull request's chip shows the plain pull request mark, not its state, which changes after the message is sent.

## Chats as attachments (2026-11-12)

- Asked for by the user: a way to attach another chat, a sub-agent's included, in the composer, shown as a proper attachment, so the agent knows exactly which Session was meant. Ensemblr 0.2's docs don't describe this, so the behaviour is decided here.
- `@` lists the Workspace's other Sessions above its files: open tabs first, by their tabs' rank, then closed ones, newest first, at most five, matched by name (names that start with the query before names that hold it). The tab's own Session isn't listed. Each row shows its tab's icon (a chat's bubble, a Manager's bot, a Leaf's leaf), its name, and its kind in words, with "Closed" before it when its tab is closed. `@` was picked over a new sigil or an attach menu entry because it already means "mention" and needs no new key.
- A pick attaches the Session as a chip with a chat's bubble, named as its tab is. A click on the chip brings that Session's tab to the front while it is open; a closed Session's chip does nothing, since reopening a tab from a chip would need the Workspace's tab model, which the chip can't reach.
- The prompt gives the agent `<attached_session agentSessionId="…" name="…"/>`, the id the control layer's conversation tools take. The Workspace playbook tells the agent to read it with `get_last_message` or `read_conversation`. The daemon doesn't add the Session's Harness, model or role to the prompt: the id names it exactly, and `get_conversation_status` answers the rest.
- A Session is an attachment of a new kind, `session`, with the Session's id in `path`, as a link keeps its URL there. The daemon refuses stored text of this kind. The protocol is at 23.

## A Workspace's issue as a `#` chip, and the context meter's window (2026-11-12)

- Asked for by the user: a Workspace made from an issue attached `issue-AA-253.md` to its first message, while a `#` pick attaches the issue as a chip. The seed now attaches a Linear or GitHub issue as the same link a `#` pick makes, named `AA-253` or `#42`, with its page in `path`. The prompt is unchanged.
- The agent gets the Markdown link a `#` pick gives it and reads the issue with Linear's tools or `gh`, as it already does for a pick. The written-out body is gone, and with it the seed's calls to Linear and `gh`, so a Machine without the Linear account now seeds a Linear issue too. An issue from neither tracker has no chip of its own and is still written out, as `issue.md`.
- Reported by the user: the meter showed 1M for Opus with `autoCompactWindow` at 750,000, and 200k for Codex. ADR 0176 decides it: the meter reads against the window the Harness compacts at, and Codex and Pi say their window on every answer instead of only at the turn's end. 750,000 is what Claude Code compacts at, so 750,000 is what the meter shows.

## Attached issues reach the agent, and composer tips by their control (2026-11-12)

- Reported by the user: in a Workspace made from a Linear issue, the agent ignored the issues they attached with the composer's menu. Each one reached it as a bare Markdown link, `[TSC-2](https://…)`, which reads like any link the user pasted, while every turn's Linear directive names only the Workspace's own issue.
- An issue or a pull request now reaches the agent as `<attached_link url="…" kind="linear_issue" name="TSC-2"/>`, beside `<attached_file>` and `<attached_session>`; `kind` is the attachment's word, `linear_issue`, `github_issue` or `pull_request`. The Workspace playbook says each one is part of what the user asks, beside the Workspace's own issue, and to read every one first: a Linear issue with `linear_get_issue` by its name, a GitHub one with `gh issue view` or `gh pr view` on its URL. This replaces the Markdown link logged under `#` picks as chips.
- The Linear directive is unchanged: its steps (take the issue, comment, move it to In Review) stay for the Workspace's own issue alone. Moving every attached issue along with it isn't something the user asked for.
- Reported by the user: every tip of the composer opened above the composer, far from the control under the pointer. `Tip::rising` and the composer's edge probe are gone, so a composer tip goes where every other tip goes: below the pointer, or just above it when the window has no room below, where it may cover the draft's last lines.

## The rail's ticks for every prompt (2026-11-12)

- Reported by the user: the timeline's rail ticked only the prompts in the window a tab holds, so in a long Session the earlier ones had no tick until the user scrolled up to load them. The rail now ticks every prompt of the Session. A jump to one the window doesn't hold, by a click or by Previous and Next Prompt, opens the window there and scrolls that prompt to the top.
- The daemon answers the list: `ReadPrompts { session }`, answered with `Prompts`, each prompt with its `seq`, the start of its text (300 characters) and the start of the agent's first answer to it (600 characters of Markdown). It finds the prompts from each row's `seq` and `kind`, then reads only the bodies it needs, by key. The protocol is at 24.
- The app reads the list when the feed opens or catches up, and again whenever a new top-level prompt is recorded. It doesn't build the list from the feed itself, so the daemon stays the one place that decides what a prompt is. The newest prompt's answer in the list stays empty until the next read; while the window holds its rows, the preview reads the answer from them.
- The shared rail knows where a prompt is as a `Place`: its row, or above or below the rows by a key of the app's own, Ensemblr's `seq`. Concierge's history holds every prompt, so its ticks are all rows.
- A jump to a prompt outside the window reads the page that starts at it (`ReadTimeline { after }` the entry before it) and starts the window over from that page, as Jump to latest does from the newest one. The page above follows by the usual paging. The page starts at the prompt instead of around it because the prompt goes to the top, and nothing above it shows until the reader scrolls. The window's cap and paging are otherwise unchanged.
- Hovering the tick of a prompt outside the window previews what the list carries and loads nothing.

## Sub-agents and the Dock (2026-11-13)

- Asked by the user: agents should reach the Dock, start terminals, run scripts and the setup script, know which ones run so two sub-agents don't start the same dev server, and prefer a run script to their own shell for a dev server. When another run script holds the slot, they may use a shell, their own included. ADR 0177 records the decision.
- Sub-agents get `stop_terminal` and `write_terminal` along with `start_terminal` and `list_run_scripts`, so a Leaf can close the shells it opens and restart a server its change needs. Only the playbook and the `conflict` answer keep it from stopping a script someone else relies on.
- The preference is written into the playbook and the tool descriptions. No gate rule refuses a server started in an agent's own shell.
- The playbook asks agents to close a Dock shell they opened when they're done, and says nothing about stopping a run script they started: it stays running for the user and the other agents.

## New chats on the configured model, the picker's levels hold still, ignored files leave the diff summary (2026-11-14)

- Asked by the user: new chats ignored the model and thinking level picked in Settings and started on the Harness's own defaults. The daemon already opened a Session that picked nothing on config.json's `defaultModel` and `defaultThinkingLevel`, but a draft tab's composer showed the catalogue's default model at its own default level, Claude Code's Opus at Medium say, and a model picked there reset the level to that model's default.
- A draft tab that picked nothing now shows `defaultModel` when the catalogue lists it, else the catalogue's default, at the level closest to `defaultThinkingLevel` that the model takes, as the daemon opens it. The draft still sends no model and no level, so the daemon resolves them, and a default whose Harness doesn't run still falls back quietly.
- A model picked without a level takes the level it offers closest to `defaultThinkingLevel`, else its own default.
- The composer redraws when config.json changes, so an open draft tab shows a new default at once.
- The Agents tab leaves `space::TIGHT` after each guide line. Every level takes it, so a guide still runs under its parent's icon.
- Asked by the user: moving from Opus to its High level, the pointer crossed Fable's row on the way, and the levels column switched to Fable's. The model picker in `ensemblr-ui` now treats the levels column the way macOS treats a submenu. A move that heads for the column, inside the triangle between the pointer's last place and the column's left edge, highlights the row under it only once the pointer has rested there for 200 ms. Any other move highlights at once, as before. Reaching the column drops the wait. Where the picker is narrow and the levels sit under the list, nothing changes. Concierge's picker gets the same behaviour, since both apps share the picker.
- Asked by the user: the diff summary under a turn listed files in `.context/` and other directories git ignores. The daemon answers a new request, `IgnoredPaths { workspace, paths }`, with the paths git leaves out: ignored, or under an ignored directory, and not tracked. It uses the matcher All files already uses and takes at most 500 paths. The protocol is at 25.
- The timeline asks once for each file its calls edit or write, and the summary leaves out those the daemon names. A summary whose every file is ignored doesn't show. Until the answer comes, and when it never does, a file shows, so a lost answer hides nothing. A file outside the worktree is never asked about and always shows.

## `!` in the composer runs in the Dock (2026-11-14)

- Asked for by the user: `!` and a command in the composer, as in Claude Code, but sent to the Dock with the agent pointed at it to watch, on every Harness. Ensemblr 0.2's docs don't describe it. ADR 0188 decides it.
- A draft is a shell command when its text starts with `!` and it carries no attachment. A leading space, or a `!` later in the text, makes it a message. A `!` with nothing after it isn't sent, and the strip says to type a command.
- Each `!` opens a new Dock Shell and types the line into the user's login shell, rather than running it under `sh -c` in a terminal of its own. The user can stop it, run it again or keep working there, and it gets their aliases and environment.
- The line is the user's, so the heavy-command refusal, Plan Mode and Read only don't apply to it, as they don't to anything the user types in the Dock. A Plan waiting for review still locks Send, as it does for any message.
- The message is the command as one `terminal` chip. While a turn runs, config.json's follow-up behaviour steers or queues it like any message. The terminal starts at once either way.
- `read_terminal_output` and `list_terminals` now answer `command`, the program a Shell runs in its foreground. A blocking wait was left out because the tools' arguments are held to 0.2's contract.
- The placeholder now ends "! for a shell".
- The protocol is at 26.

## Phase 19 part B0: the contract for several Environments (2026-11-14)

Decided without the user while the protocol went to 28. ADR 0193 holds the decisions the user can read; these are the smaller ones.

- An Environment is identified by an id its daemon mints and keeps in `<data>/environment-id`. A copied disk gives two Machines one id, which the app says and nothing regenerates.
- `DaemonStatus.addresses` is filled in part B with the Machine's interface addresses. If `cargo deny` refuses the crate that lists them, the field ships empty and the Fleet part fills it.
- Existing answers keep their paths. The app passes each back in a `BlobPlace`, so no answer's shape changes for bytes.
- "Same git remote" means the same normalised `origin`, lowercased whole: GitHub, GitLab and Bitbucket ignore case in names, so `Owner/Repo` and `owner/repo` are one Project. GitHub's `owner/repo` stays in `ProjectInfo.remote` for GitHub features, and `origin_url` carries the raw URL another Environment clones.
- The own Environment's daemon binds Linear's callback for a sign-in another Environment runs, so the client and the app gain no web server.
- Folders on the app's disk can't be attached to a Workspace on another Environment. The app offers that Environment's folder browser instead.
- Each Workspace row and Board card shows its Environment's mark once the app's list holds more than one Environment.
- A Board drop sends a `before` from the card's own Environment, and the display sorts by `(rank, id)` across Environments.
- Bytes from another Environment are cached under `<data>/app-cache/blobs/<sha256>`, swept after 7 days unused. The own Environment's files are used where they are.
- The picker is disabled while the draft has attachments. A terminal the user opened doesn't make a Workspace touched.
- "Copy settings to…" copies the `copyable` values of `config.json` only. A setting is left out when it belongs to one Machine: the app's look, dictation, notifications and updates, the compute queue's size, the wizard's mark, the built-in Concierge, and the Harnesses' executables. Repository settings travel with git and personal layers stay per Environment.
- The picker's switch, Copy settings and sign-in copies live in `ensemblr-client`'s `across` module, the one place that holds two daemons' clients, so two real daemons test them.
- Uploads are used for another Environment only. The own Environment keeps `AttachmentSource::External`.
- A folder that can't be listed has its own failure, `Failure::Folder` with `not_found`, `not_a_folder` or `denied`, so the folder browser needs no second protocol change.
- The protocol is at 28.

## Phase 19 part C0: the contract for the Move (2026-11-15)

Decided without the user while the protocol went to 29. ADR 0194 holds the plan's own assumptions (C1 to C16: the commit point, the hold's expiry, one package file, the size limits, the branch kept, restoring a moved-away copy and the rest); these are the smaller ones C0 added.

- `MoveResponse` is tagged `answer`, and `State` and `Pending` carry their payload in a field (`state`, `arrivals`). serde can't put an internal tag on a newtype variant that holds a bare enum or a list, so the plan's `State(MoveState)` and `Pending(Vec<_>)` would not have serialized.
- `Homes` moved from `workspace_bundle::transcripts` to `config`, public and re-exported from the daemon's root, so `Config.harness_homes` can be set from a test in `tests/`. `transcripts` re-exports it, and `Homes::here` keeps its `shortcut:` comment.
- `MovedState.events` is a `Vec<MovedEvent>` of `{ machine, sequence, at, payload }`, with the machine as its id's text and `at` the packed clock, because the log's `Recorded` has no serde form. `LocalRows` holds one array of JSON rows per table that travels. C2 may tighten the row types; the table names are fixed.
- The pack's reader names and streams a record and leaves placing it to the caller, who goes through the bundle code's `place_inside`. A name is a duplicate per kind, so `a` in `.context/` and `a` in a transcript are two files. Names that differ only by case are the caller's, through `Placed`.
- A pack's names are refused when they hold a NUL, and a record whose body is shorter than its length is `Truncated`, never partly taken.
- `MoveError::Refused` prints the refusal's own English, not its debug form.
- The app words a Move refusal with the code's English until C4 writes `strings/moving.rs`. A held Workspace maps to a new `Busy::Moving` in `model::work_state`, with its three lines in `strings::work_state`, so the tree compiles; C4 may reword them.
- The client's driver is reached as `ensemblr_client::move_workspace::{move_workspace, finish_pending}`, as `across` is, with no re-export at the crate root.
- `tests/handshake_frozen.rs` gets no version 29 line: no version after 27 has changed the handshake.
- `MOVE_MOST` and `HOLD_EXPIRES` are constants of the daemon's `moves` module; `MoveCheck.limit` carries the first to the app.
- The protocol is at 29.

## The Environments popover replaces the sidebar section (2026-11-15)

- The "Environments" section at the foot of the Workspace list is gone. A globe in the footer, beside the health mark, opens a popover of **every** Environment, This Machine first. A Ready one has the finished mark and "Connected"; a down one has its mark and the words the section used (Connecting, Can't be reached, Needs an update, Same Environment as X). An unreachable row keeps click-to-retry.
- The globe shows only while the app has more than one Environment, as the section did. Its tooltip says "Environments" and the worst state.
- The badge marks only a real error: an Environment that **needs an update** (Incompatible). Can't be reached never badges it, because Machines sleep and the user doesn't want a permanent reminder of that; Connecting and Duplicate don't either. The tooltip still names an unreachable one, and the trigger looks calm when that is the only problem.
- A down row's details sit inline under it, small, muted and mono, at most three lines, instead of a nested (i) popover: the update's words for Incompatible, `ssh`'s own for Unreachable. Nothing is shown when nothing came back, so a sleeping Machine adds no noise.
- The popover ends with a hairline and "Open settings", which opens Settings at the Environments pane (buttons are sentence case, and only "Environment" is a glossary term). The health and Environments popovers are exclusive: opening one closes the other, and either hides the rows beneath it.
- `Sidebar` gets `environments_open` in place of `details_open`; `struct_excessive_bools` is expected on it.

## Fixes after phase 19's first use across Machines (2026-11-15)

- A Workspace's own requests (column, pin, Base branch, rename, archive, restore, continue, delete, Permission mode) go to the daemon of the Environment that holds it, through `request_on`. Before, they went to the own daemon, which answered that a remote Workspace "is no longer there".
- The app keeps dialing an Environment whose daemon speaks another protocol version, with the same 2 s to 30 s backoff as an unreachable one, and starts over when a subscription ends. A Machine updated while the app runs is seen within 30 s; before, "Needs an update" stayed until the user reconnected by hand.
- "Needs an update" means the versions differ, the daemon's protocol or the Fleet's. A daemon that refuses a hello on the same version (`not_a_client`, a garbled hello) reads as Can't be reached, with the error in the details.
- `close_tab` closes the target's own sub-agents with it, every level down, through closed ones too, and lists them in `alsoClosed`, even when the target's tab was closed already (the user's × closes one tab alone). A Leaf whose Manager closed has nobody left to report to. It never leaves the Workspace with no open chat: when the target and its sub-agents hold the last open ones, nothing closes. Closing a tab in the app's tab strip is unchanged.
- A sub-agent's tab never shows the AFK glyph or tint: a sub-agent always runs AFK, so its tab keeps its bot or leaf icon.
- "Add to My Fleet" names the Machine whose keyring refused, found by joining the own Machine first, and says how to accept the encrypted file store there (ADR 0191): Integrations' "Use encrypted file" for this computer, and `ensemblr secrets use-file-store` on another, since Settings doesn't edit another Environment's panes. Any other failure keeps the plain headline with the failure's words.
- The Workspace menu's Board-column submenu is "Change Status"; "Move to…" stays the Move to another Environment. The palette's column commands still read "Move to In review".
- Open in for a Workspace on a Fleet member the app has no `ssh` login for (learned from the Fleet's list) uses the member's first hostname, else its first IPv4 address, with `ssh`'s own user, port and key. The editor's own `ssh` and the user's `~/.ssh/config` decide the rest.
- The sidebar's compute-queue panel follows the queue of every Ready Environment, its jobs together, and each row names its Machine beside its Workspace while the app has several. Start now and Cancel go to the Machine of the job's Workspace. A Machine's queue feed that ends drops its jobs at once and is followed again 30 s later.
- The Settings panes of environment variables, You's and the Repository's, are named "Variables" in the nav and the palette, so they don't read as the Environments pane of Machines. `SettingsPane::Environment` and `RepoEnvironment` keep their names in code and in `config.json`.
- While the Environment that holds a Workspace isn't Ready (Connecting or Can't be reached, as after either Machine slept), its Sessions are missing from the merged Store, and the Workspace's chat tabs keep their order and their open tab instead of opening a New chat. They catch up when it is Ready again.

## Design pass on the Earlier chats chips and the Environments pane (2026-11-16)

- An empty chat's Earlier chats suggestions stay on one line. Each is an outlined chip in the composer's chip family (22 px, round, a hairline) that shrinks and cuts its title rather than wrap; the tooltip has the whole title and its age. The keyboard reaches the same summaries through the attach menu.
- An Environment's card shows its name, route and status, Reconnect as an icon that turns while the Environment connects, and a ⋯ menu with Show Log, Edit… and Remove…. Its version, addresses and what `ssh` said sit behind a Details disclosure whose closed label names them, such as "Version 0.3.0 · 4 addresses". A problem's sentence stays in view. Add to My Fleet stays a visible button while it is offered, and on a Mac its tooltip carries the note about the system's prompt for incoming connections.
- The Fleet's Listening choice uses the Settings segmented control, with each choice's line as its tooltip. The port, where this Machine listens now and the hostnames sit behind a "Port and hostnames" disclosure; a listening problem stays in view. A member's addresses sit behind an "N addresses" disclosure, and Remove from Fleet… is in its ⋯ menu.
- The shared address chips (`settings_parts::chips`) have a fill and no edge and sit 4 px apart, in both apps.
- Enter in the Add Environment dialog does what its main button says: Connect or Try again, then Add once the computer answered, and nothing while it dials. In `ssh`'s questions, Enter sends the password, passphrase or answer typed. A host key is trusted only by a click on Connect, so a stray Enter neither trusts nor refuses it. Before, Enter closed both dialogs, and closing a question refused `ssh`.
- A question `ssh` asked about a saved Environment and the user refused (Cancel, a closed dialog, "no" to a host key) silences that Environment's questions: the app's own redials, every 2 s to 30 s, are told no without a dialog. Reconnect, Edit or adding it again lets `ssh` ask once more. Only Environment ids are kept, in memory. Before, a refused password came back every 30 s or so for good.
- "Remember in the keychain" starts ticked, as `ui/environments/askpass.rs` always said it did. The user typed Whopper's password every time and was still asked again and again: an unremembered password is asked at every new `ssh` login, after a sleep, a dropped link, ten idle minutes, or a redial that falls back from the Fleet route to `ssh`. Enter in that dialog also closed it without sending the password, which `ssh` took as a refusal.

## Settings edits another Environment's settings (2026-11-16)

- Settings now edits another Environment's own `config.json` from this app, in place of the card that said to copy this computer's settings there. The panes that show one Environment's settings take it: General, Models, Harnesses, Variables, Git and Experimental. Each Environment Settings names gets a config model of its own that follows that Environment's daemon and hands nothing to this app, which keeps reading its own.
- The picker sits at the right of the pane's title, named for the Environment's Machine, with the composer's Environment picker's look (the server mark, a caret, ghost). Copy settings to… is a Copy icon beside it. The separate "Settings · Name" row is gone. A pane that isn't one Environment's (Appearance, Integrations, Environments, Diagnostics, Shortcuts, About) shows this computer's and no picker; the Repository panes keep reading the Environment that holds the Project's clone.
- On another Environment a setting only the app reads is greyed, its tooltip saying so (`ensemblr_core::config::copy::app_only`): the look, dictation, the wizard's mark, the composer's send key, long-text attachments, context use, tool-call expansion, notifications and updates. The follow-up behaviour, models, Git, the compute queue, power and the Harnesses' programs stay live, as their daemon reads them.
- This computer's things leave another Environment's panes: Open at login is hidden, a Harness's setup fixes are hidden and its status comes from that Environment's daemon, and the file and folder pickers (the root's Change…, a Harness's Choose…) are off with a tooltip, as they browse this computer only.
- Until another Environment's config arrives its pane is one muted line: "Reading studio's settings…", or "studio can't be reached. Its settings show here once it connects."
- Integrations' sign-ins and Diagnostics stay this computer's for now: reading another Environment's accounts and checks needs its own state in the app. The B5 line above that says Settings doesn't edit another Environment's panes now holds only for those. Appearance's two settings the daemon reads, loading pictures from the web and terminal scrollback, stay on that pane too, so another Environment's are set with Copy settings to… or on that computer.
- Another Environment's broken `config.json` shows the banner over its panes without Open config.json and Check again, which act on this computer's file; a refused change there has no Open config.json either. Copy settings to… copies from what the page shows, and from this computer once Settings closes.
- Another Environment's config model follows that Environment's client and follows a new one after a redial. A daemon that refuses to be followed isn't asked again until the next connection, and its pane says it can't be reached.
- A prompt is drawn the same way in both apps: Concierge's user messages lose the code face for pasted logs too, since `markdown::verbatim` is shared and the same shape test flipped their face.


## Linear screen: Refresh, search, team filter; Create from… refresh (2026-11-16)

- The Linear screen's team filter lists every team of the chosen organization, not the teams in the rows on screen. The daemon answers a team's pick with that team's rows alone, so building the menu from the rows made the other teams vanish. The app now keeps each team it has seen in a list answer and in an organization's metadata, and reads each connected organization's metadata once when the list loads (the editor reads the same metadata, so it costs no more than opening an issue did). A team of an organization signed out since leaves the menu.
- Refresh next to Reset filters reloads the list from Linear, not from the cache: `LinearIssues` takes `force`, as `RefreshTrackers` does, since a plain read syncs only a scope more than five minutes old and a click inside that time would change nothing. This raised `PROTOCOL_VERSION` to 34. Its icon turns from the click until that list answers or fails, whichever request is the latest.
- Search is both local and remote. The loaded rows match at once, by every typed word in the issue's number or title (case ignored; `#` before a number is skipped, so `TSC-123`, `123` and `#123` all find TSC-123, and `123` also finds TSC-1230). Once typing pauses for 250 ms the app also asks the daemon's existing `LinearSearch` (Linear's `searchIssues`, every organization or the chosen one, the chosen team), so issues outside the loaded window are found. Linear's hits show only while the box still holds the query they answered, and join the rows the other filters (state, assignee) then narrow. The scope filter doesn't narrow a search's remote hits. Whether Linear's own search matches an identifier typed alone, or a bare number, is unchecked here (no live account); the local match covers the loaded window either way.
- The search box sits above the issue list, not in the toolbar: five filters, Reset filters and Refresh already fill the toolbar at the minimum window, and a box there pushed the two buttons out of sight. At narrow windows Reset filters shows as an icon with its words in the tooltip, for the same reason. Escape in the box clears it (and, empty, goes on to whatever else Escape closes); the empty result offers Clear search. The search isn't saved with the filters and Reset filters leaves it alone.
- ⌘F (Ctrl+F) is bound in the Linear view's key context (`Linear`), through the command table as `FindIssues`: a binding with no menu entry. The view takes the key context by taking focus when clicked, as the Board does, so the chord works once something in the view was clicked.
- Create from… reads every issue source again each time it opens (`refresh_trackers(true)`, as the Board's Refresh), whichever tab it opens on, and what is cached shows meanwhile. The Issues tab's bar has a Refresh whose icon turns for as long as the Backlog is refreshing, and an empty list says "Loading…" rather than "nothing" until that ends.
## A Workspace another Machine asked for doesn't pull the host's app (2026-11-16)
- Bug: an app on Machine A that started a Workspace on Machine B's Environment (over the Fleet) moved B's own app to it, because `AppState::arrived` selects every new Workspace on its own Environment's feed (`5519c9af`). The asker selects on the daemon's answer already; only the other apps were pulled. Only the Workspaces another Machine asked for stop pulling: one made by the host's own CLI or an agent still selects, as `5519c9af` meant.
- The mark is `WorkspaceSummary.asked_from_another_machine` (`#[serde(default)]`, so a daemon older than it reads as `false`), and `PROTOCOL_VERSION` went to 35 (still unreleased, in the same PR as 34). The daemon takes it from a fact it already has: `connection::Peer::Fleet(key)` marks a connection that came in through the Fleet's Noise handshake (ADR 0192), where the app's socket, the CLI and an agent are `Peer::Local`. The app's own Machine id isn't needed, since a Fleet peer is by definition another Machine than the Environment's own. A bool, not a `MachineKey`, because the app never holds a Machine's key (ADR 0195) and so couldn't compare one.
- The daemon notes the Workspace as the request comes in, before it makes it (`connection::note_asker`): `CreateWorkspace` from a Fleet peer gets its id picked there when the asker didn't pick one, so the note has an id to hold, and a Move's `Receive` is noted under the manifest's Workspace. Every summary of that id then carries the mark (`workspaces::summary_of`), so the announcement every client hears before the asker's answer says so. The set lives in memory for the run: it is read only to tell a client of a new Workspace, and a restart's first list moves nothing anyway.
- The app's `arrived` still selects, under `5519c9af`'s guards (the user isn't writing; the view is the Workspace, the Board or History), unless the arriving summary says another Machine asked. It still unfolds the Project either way.
- Not covered: the SSH route. `ensemblr daemon pipe` splices the app's bytes to the host's own Unix socket, so the host's daemon sees `Peer::Local` and can't tell it from the host's own app. Marking it would need the client to say so in its `Hello`; left until someone asks. A third Machine's app that watches the host's feed through the Fleet never selects on arrival (it only follows its own Environment's), so it needs nothing.

## New-Project dialogs, a remote file's Open in, the cloning line, remote confirmations (2026-11-17)

- Create Project and Open GitHub Project pick their Environment with Settings' picker (`ui/environments/picker.rs`): the server mark, the Machine's name and a caret, its menu listing every Environment with the unconnected ones greyed. It shows, as the segments did, only while more than one Environment is Ready. The folder browser keeps its segments.
- Create Project waits for `gh`'s owners: Create stays off, and the owner select's place holds a select-sized row with a spinner ("Asking GitHub for your accounts…"), so the dialog doesn't grow when the picker arrives. A user without organizations still sees that row shrink away once `gh` answers, as the spec hides the picker for them. Owners aren't prefetched. A daemon that warmed them at start would run `gh` on every start, its tests' included, and an app-side cache would need hooks on every Environment's connection. Typing the name usually covers the wait.
- A Changes or All files row's Open in ▸ offers what the title band's Open in offers for that Workspace (`OpenIn::targets_for`). On another Environment that is the editors with an SSH mode, with the SSH note, and nothing when none has one. They open the Workspace's folder there, not the file, because the VS Code family's `--folder-uri` takes folders only. The submenu used to list this computer's apps, and its index then picked from the shorter remote list, which could start a different editor than the one clicked.
- Moving an untouched Workspace to an Environment without the Project shows one line in the composer, a spinner and "Cloning the Project to <Machine>…" with Cancel, in place of git's last lines. The app no longer keeps those lines (`Switching.log` is gone). A failure says why above the toolbar, as before.
- The confirmations agents wait on (a peer, a frontier model, a control write under Approval required) now reach an app that watches the Workspace from another computer. `state::control::Confirmations` followed only this computer's daemon, so a remote Workspace showed Needs you with no card to answer. It now also follows every other Ready Environment's control feed, joins their confirmations and answers each through the daemon that holds it. An Environment that stops being Ready takes its feed and its cards with it, and its next connection starts a new feed. Focus requests on those feeds bring their Workspace forward as this computer's do.

## Each Workspace keeps its own dock open or closed (2026-11-17)

- The user asked for it: a dock opened in one Workspace opened in every other. `SavedLayout::docks_open` holds the Workspaces whose dock is open, beside `dock_tabs`, and `Open` keeps only the sidebar and the right panel. This reverses the Phase 9 decision of 2026-10-24 that kept one dock state for the window.
- The dock's height stays one value for the window.
- Whatever opens the dock opens the dock of the Workspace it acts on. Toggle Dock and the bar's chevron act on the selected Workspace; a terminal started with Show, an agent's focus request and a terminal chip open their own Workspace's dock; dragging the edge opens or collapses the selected Workspace's dock. Losing the last Shell closes only that Workspace's dock.
- A layout file from before still reads, but its `open.dock` is dropped: nothing says which Workspace it meant, so every dock starts closed once after the update.
- An older build reading a layout file this one wrote finds no `open.dock` and falls back to the default layout. Releases only move forward; a Dev channel build from an older branch resets the Dev layout once.
- Like `dock_tabs`, the set isn't pruned when a Workspace is archived, so an archived Workspace's id stays in the file.

## AFK resolves conflicts, and Claude Code saves memories without asking (2026-11-17)

- The user asked for both, while AFK was on, so the details below were decided without them. ADR 0197 and ADR 0198 hold the decisions.
- Under AFK, `git rebase`, `git pull` and `git merge` all pass, not only the rebase the user named: merging the base in resolves a conflict too and rewrites nothing, so refusing it while allowing a rebase made no sense.
- The only forced push that passes is `--force-with-lease`. It isn't required to come with `--force-if-includes`, because the app's Resolve conflicts and Update PR prompts push with the lease alone.
- `git commit --amend` stays refused under AFK. The user didn't ask for it, and the delivery loop fixes a failed check with a new commit.
- A memory write passes in Workspace trusted and Approval required. Plan Mode and Read only still refuse it: they promise nothing is written, and they refuse without prompting, so the user's complaint about prompts doesn't reach them.
- Any project's `memory/` folder under `~/.claude/projects` counts, since Claude Code's rule for naming a worktree's folder isn't documented.
- `CLAUDE_CONFIG_DIR` and Claude Code's `autoMemoryDirectory` aren't read; the folder comes from the daemon's `HOME`, as Moves find it.

## Phase 20's plan: Install and Sign-in (2026-11-16)

The user settled the plan's main choices in a question round (ADR 0199, ADR 0200). These smaller ones were made without them:

- A `gh` installed from GitHub's archive is checked against GitHub's Developer ID signature too (team `VEKTX9H2N7`, read from the 2.104.0 binary). The user approved the check against the release's checksums file; the signature is added because that file comes from the same release as the archive.
- One Install or Sign-in runs at a time for a program, with Stop, and a Sign-in gives up after 15 minutes, as Concierge's does (ADR 0050).
- The app hides Install and Sign-in for an Environment on another Machine. The daemon can't: over the SSH route it sees a local peer.
- `ensemblr setup` in the CLI prints an Install or a Sign-in as the command to run, and runs neither.
- The wizard's GitHub step now asks for git as well as `gh` and its sign-in.
- Git's `user.name` falls back to the GitHub login when the account has no name.
- The plan tables give phase 20 the milestone M5 and Concierge's phase 22 M4. Linear has no milestone on either issue.
- TSC-282, the older issue for installing and updating Claude Code in Concierge, was left as it is. TSC-410 takes over its install part with two choices changed and says so.
- Install and Sign-in are entries of Ensemblr's glossary only. The root glossary changes just its Setup screen entry, because "sign in" there also means a Machine signing in to an Account.
- Not checked: whether `claude install` writes to shell startup files, and the exact lines `gh` prints. Both are the phase's first checks.

## Phase 20 and Concierge's phase 22, built (2026-11-16)

Built with the user away (AFK). Decided without them:

- First checks, by reading only. Whether `claude install` writes to shell startup files stays open: `install.sh` runs it for "launcher and shell integration", its `--help` says nothing more, and the binary is closed. Nothing depends on the answer, since the daemon adds `~/.local/bin` to `PATH` itself. The pass on a real Mac compares `~/.zshrc`, `~/.zprofile` and `~/.bash_profile` before and after. Without a TTY, `gh auth login --web` prints `! First copy your one-time code: XXXX-XXXX` and `Open this URL to continue in your web browser: <url>` on stderr, then `✓ Authentication complete.` and `✓ Logged in as <login>` (cli/cli trunk, `internal/authflow/flow.go`). The fake `gh` prints exactly these lines.
- What an Install or a Sign-in is doing is a `FixRun` in `SetupReport.runs`. The glossary lists Action under Avoid, so the name isn't Action. A Fix's `ways` is a list with the vendor's way first, so Homebrew on an Install and the Console on Claude Code's Sign-in have one shape.
- An Install gives up after 15 minutes, like a Sign-in. The plan set a limit only for Sign-ins.
- The script installs run as `/bin/bash -c 'set -o pipefail; curl … | /bin/bash'` (`/bin/sh` for Codex's script). A failed download then fails the Install, where without `pipefail` the shell would run an empty script and succeed.
- An Install runs in its own process group, so Stop ends `curl`, the shell and whatever the script started. A Sign-in doesn't, so Stop can't close the browser it opened.
- `codex login` gets a closed standard input, since its browser flow asks nothing. Claude Code's sign-in keeps the open, empty one it had (ADR 0050).
- The shared runner strips colour codes and carriage returns from what a program prints, cuts a line at 2000 characters, and keeps the last 200 lines of an Install for "Show details". A failure still tells the last 20.
- Concierge: `Task::new` still starts a Task on Claude Code until `.with_harness`. An Automation Run and a Task that names no Harness set the Harness explicitly: the default from Settings when it is ready, else the first ready one. Changing `Task::new` itself would move the same choice through about fifty callers.
- Concierge: "ready" in the daemon means installed and signed in (`claude auth status`, `codex login status`, Pi lists a model). It is probed only for a Task that names no Harness. When nothing is ready the old fallback stays: the default when installed, else the first installed, else Claude Code.
- Concierge: Pi installed with no model counts as a check that couldn't say, so it gives a notice and doesn't bring up the Setup screen.
- Concierge: on a Machine without Claude Code, its own MCP servers as Connectors show as one line with the reason in the Connectors lists. No Claude Code server is listed there, so there is no row to disable. The Browser control Grant already said "Claude Code isn't installed."
- Concierge: on a Machine without Claude Code, the daemon reads the login shell's `PATH` by locating `codex`, then `pi`, once at start.
- Concierge: one request, `FixHarness`, carries Install, Stop install, Sign in and Stop sign-in for a Harness, and replaces `SignInClaude` and `CancelSignIn`. `request.rs` is at its 1000-line limit, and the daemon and the client ship together.
- Concierge: the daemon's check says which ways an Install can take (the vendor's first, Homebrew when it finds `brew`). An empty list means no Install here, on Linux and for Pi, so the app never tests the platform itself.
- Concierge: an Install has succeeded when the program is found afterwards. One that exits 0 and leaves nothing shows the Harness as missing again, with no failure text. After an Install the daemon looks in its usual places, then `~/.local/bin` and Homebrew's `bin`, and restarts when idle, as for any program found late.
- Concierge: Claude Code's and Codex's Installs can run at the same time; a second Install of the same program is refused. Install shows only while the program is missing.
- Concierge: a Sign-in keeps the lines it printed for "Show details", like an Install. Codex's shows its localhost address there.
- Concierge: the Setup screen has one primary button, Claude Code's, and Codex's are outlined. Settings → Diagnostics uses outlined buttons only, and reads the fix from the Setup check, which the app asks again every 2 seconds while an Install or a Sign-in runs (every 5 seconds otherwise, while the Setup screen shows).
- Concierge: no CLI command installs or signs in. The plan names only the screens.
- Ensemblr: a `gh` Install offers Homebrew first when `brew` is found, since the plan says "brew install gh when Homebrew is found". For Claude Code and Codex the vendor's script stays first and Homebrew second. Without Homebrew the command to copy is `open https://cli.github.com/`.
- Ensemblr: `gh`'s Sign-in opens no browser by itself (without a TTY it only prints the code), so the row shows the code with Copy code and an Open page button. Claude Code and Codex open their own browser.
- Ensemblr: Codex has no account to show in Settings → Harnesses, because `codex login status` names none. Claude Code shows its email and `gh` its login, each as a `Fact::Account` that the diagnostics bundle never prints.
- Ensemblr: a failed run stays on its row until the user dismisses it or starts it again. A failed `gh auth setup-git` after a good Sign-in fails the run with the command to copy, though `gh` itself is signed in.
- Ensemblr: on a Mac, `/usr/bin/git` is Apple's stub until the Command Line Tools are installed. The git check asks `xcode-select -p` instead of running the stub, so its poll never raises Apple's dialog. A git from Homebrew or Nix earlier on `PATH` is checked as before.
- Ensemblr: git's name and email are set only when the global config includes no other file. When it does (`include` or `includeIf`) and neither key can be read, the run fails with a note to set them by hand, since a conditional include may hold the user's identity for some folders.
- Ensemblr: the `gh` archive's signature is checked with `codesign --verify --strict -R=<requirement>`, Apple's Developer ID Application requirement with team `VEKTX9H2N7`. Checked by hand on this Mac against a Developer ID app: its own team passes, GitHub's fails.
- Ensemblr: Stop on an archive download waits up to 5 seconds for the download thread, which checks between 64 KiB chunks. A stalled connection holds the thread until its 300-second timeout, but nothing is placed.
- Both apps: an Install's environment drops every inherited `ENSEMBLR_*` variable, as `spawn::command` does. Concierge's Installs get the same.
- Concierge: a running Install or Sign-in holds the daemon's admission, so an automatic restart or a "restart when idle" waits until it ends; a watcher drops it when the program exits, even with no window open. A restart the user asks for at once doesn't wait.
- Concierge: the app's new Task follows the same rule as the daemon (the default when ready, else the first ready one), from the Setup check it already polls. The default-Harness row in Settings still shows the saved setting.

## Appearance settings reach every surface (2026-11-18)

The user asked for an audit of Appearance because the Code theme didn't seem to reach the timeline, and was away (AFK). Six read-only audits ran, then five Builders. Decided without the user:

- The Code theme's token colours did switch in answers. The block's background and base ink never did: they were the app's `muted` and text colour, so a code theme barely showed. In Ensemblr, highlighted code (the timeline's agent Markdown, Plan cards, Linear descriptions, review diffs and file views) now draws on the cut's own `editor.background` with `editor.foreground` as its base ink. Colours are still lifted to 4.5:1, on that surface and then on `muted`, so the same highlights read in tool details, which stay on `muted`. This takes back part of the 2026-11-06 decision (lift on `muted` only) and its "review code surface unchanged". Prompts, printed output, tool details and the terminal keep their surfaces, and Concierge is unchanged. The themed block keeps a 1 px edge in the app's border colour, because GitHub Light's white block vanished on the light panel without it.
- The review's highlight cache was keyed on the app theme's name ("Ensemblr Dark"), so a new code theme never reached a diff it had already coloured. It is keyed on the mode and the code theme now, an open doc colours itself again when that key changes, and its colours are lifted to 4.5:1 like answers'. Gap rows, comment threads and the header stay on the app's surfaces. The review's Markdown preview keeps `muted` code blocks.
- Tool details highlight JSON input as `json` and commands as `bash`. URLs and output stay plain, since their language is unknown.
- The surface, ligatures and density that Markdown styles read live in one process-wide value, `ensemblr_ui::theme::code_look`, because `TextViewPlugin::setup` gets no `App`. Ensemblr's Appearance and the highlight cache write it, `init_with` resets it, and Concierge never writes it.
- The mono font reaches everything set in mono (code, diffs, file views, paths, commands, chips), since all of them read the theme's mono family and nothing used to write it. Blank means the bundled default. A family that isn't installed (exact, case-sensitive name) keeps the bundled default and logs a warning; GPUI's fallback would have picked a proportional sans. The installed fonts are listed only when the setting changes.
- Code ligatures off sets `calt=0` and `liga=0` on code blocks, inline code and the review's rows, per 0.2's "file editors and diffs". Paths, commands and chips keep the font's own.
- Markdown style reaches the timeline's agent Markdown only (answers, streaming, reports, thinking, Plan cards), never Linear descriptions, panes or tool details. `default` is today's look exactly. `compact` sets BODY text, a 0.5 rem block gap, h1 and h2 at SECTION and the code box at `p_2` with its header's room kept. `prose` sets a 1.5 rem block gap and changes nothing else. 0.2's docs only name the three styles, so the numbers are new. A change measures the timeline's rows again once.
- Under the colour-blind palettes, gpui-component's `warning` takes the palette's attention text hue, so it no longer sits next to "failed" for the people the palette is for. The Default palette keeps the theme file's warning and its look. The tray's attention glyph stays yellow, and the Ensemblr e keeps following the palette.
- Increase contrast raises the content panel's edge (`sidebar.border`) to 3:1 like the other edges, and gives the segmented control's track an edge.
- Reduce motion holds the dictation ring's brightness and the recording dot's size at one value instead of following the input level. Every other animation already went through GPUI's, which honours the setting. The dictation parts are shared, so Concierge gets the same when the desktop asks for reduced motion, and its snapshots, which force reduced motion on, show the still ring.
- A Concierge tool call stays plain: the `json` and `bash` languages are picked only where Ensemblr's code surface is set, which needs Ensemblr's look and an applied code theme.
- Clearing a custom mono font when the bundled fonts failed to load keeps the custom one until a restart, because gpui-component leaves the family alone when the config's is empty. It happens only when the app couldn't load its own fonts.
- With Load images from the web, a picture asked before the switch changed can no longer land over the one asked after it, and a retry removes only its own waiting slot.
- A terminal on screen follows a new font family or size without being rebuilt, and a blank or uninstalled family draws in the bundled default, for metrics and shaping alike. Settings still warns about the raw value.

## The PR band: Closed, Uncommitted and Unpushed (2026-11-18)

- The user asked for Continue and Archive… on a closed PR, like a merged one. Continue forks from Base and the daemon refuses it unless the PR merged (ADR 0156), so it would drop a closed PR's commits. The user chose Archive… alone. Create PR, Create Draft PR… and Create PR on GitHub sit in the band's ⋮ menu.
- With an open or draft PR, uncommitted files offer Commit and push, which asks the agent as before, and commits that are only unpushed offer Push, which the daemon runs with no agent. Update PR moved to the ⋮ menu.
- With no PR the band still offers Create PR, uncommitted files or not.
- A closed PR keeps Archive… as its only button even when new work was made after it closed, though the band's words then say Uncommitted or Unpushed. Create PR is one click away in the ⋮ menu, and Archive… asks before it does anything.

## Open :PORT on another Environment (2026-11-18)

- The user asked that Open :PORT, for a Workspace on a remote Machine, open that Machine's address instead of `localhost`. It now opens the host Open in gives an editor for that Environment: the `ssh` login's host, or for a Fleet member with no login, its first hand-added hostname, else its first IPv4 address. An IPv6 host goes in brackets.
- When the app has no host for that Machine, the button still opens `localhost`, as before, so a user who forwards the port by hand keeps a working button.
- An `ssh` host that exists only as an alias in `~/.ssh/config` goes to the browser as typed and won't resolve there. Running `ssh -G` to find its real hostname can come later if anyone hits this.
- A dev server bound to its own loopback, as Vite is by default, can't be reached at the Machine's address. Forwarding the port over the Environment's connection is left for later.

## A moved Workspace's Sessions, and the Closed tabs list (2026-11-18)

- A closed chat tab kept coming back in a Workspace moved from another Machine. The Move's source keeps an archived copy of the Workspace and of its Sessions as they were, under the same ids, and the merged Store took Sessions from every Environment, so the source's stale summary overwrote the target's. Each Workspace and its Sessions now come from one Environment's Store: the first whose copy is live, else the first that lists it. That is the copy `Environments::holding` sends requests to. Two copies with the same lifecycle (both live, or both archived) now show the own Environment's, where before the later Environment's won.
- The user lost a chat that was closed and still in the daemon: it had fallen past the Closed tabs list's 20 places, which counted sub-agents (an earlier entry here), and Orchestrators close sub-agents by the dozen. Chats now claim the 20 places first and sub-agents take what is left. The newest closed tab keeps its place whatever it is, because Reopen Closed Tab takes it. The Agents tab lists the closed Sessions this list holds, so the same rule reaches it.
- On the user's word that the Closed tabs list looked untidy: the name takes the free room and is cut short, the time is a right-aligned column, and the restore icon shows only under the pointer, since a click on the row already restores. Rows have 4 px more padding above and below; the spacing scale has no 2 px step. A row highlighted from the keyboard doesn't show the icon, because the row can't see the menu's keyboard selection. The list is a fixed 360 px wide.

## Syntax highlighting for most languages, and Quick start's branch (2026-11-19)

- The user asked for proper highlighting in JSX, TSX, Nix, Rust, Go, Astro, Vue and Angular, and in most other popular languages. Code now colours in 63 languages, in both apps' code blocks and in Ensemblr's files and diffs: the 34 gpui-component bundles, all turned on now, and 29 that `ensemblr-ui`'s `highlight::grammars` registers itself (Ada, Common Lisp, Dart, Dockerfile, Elm, Erlang, GDScript, Gleam, GLSL, Groovy, Haskell, HCL and Terraform, INI, Luau, MATLAB, Nix, Objective-C, Pascal and Delphi, Perl, PowerShell, Prisma, Prolog, R, regular expressions, Scheme, Solidity, Starlark, Vue and XML).
- Several bundled grammars coloured little or nothing, and are mended: TSX had no strings, comments or JSX tags, JavaScript had no JSX tags, C++ had only its additions to C, Swift, C# and CMake had an empty query, and ERB injected JavaScript into `<% %>`. Some upstream queries capture comments as `@spell` or keywords as `@conditional`, which have no colour; a pattern in front of the query fixes each. A test highlights a sample of every language and checks the colour of a comment and a keyword or string.
- Eleven grammars ship no query their crate exports: Vue, GraphQL, Protobuf, HCL, Perl, Groovy, GDScript, MATLAB, Common Lisp, Pascal and Prisma. Their queries are our own, in `crates/ensemblr-ui/src/highlight/grammars/*.scm`.
- Angular has no grammar we can link: its crate depends on tree-sitter 0.25, and the workspace links 0.26, which Cargo can't hold twice. Angular's templates are `.html` files and colour as HTML, its components are TypeScript, and a ```` ```angular ```` block colours as HTML. Clojure's crate has the same problem and stays plain. LaTeX's crate ships without its external scanner and doesn't link, so it stays plain too. Julia's crate exports no query and its parser is 55 MB of C, so it was left out.
- F#, OCaml and Fortran were built and then dropped: their parse tables are 34 MB together, a third of what all the grammars would add to each app binary, for languages about 1% of developers use. Each is three lines to add back.
- The grammars add about 66 MB of parse tables to `ensemblr-app` and to `concierge-app`, which turns `code-grammars` on too (82 MB and 64 MB today on macOS). They are read-only data, paged in only for a language in use, and compress well in the DMG.
- Code blocks find a language by many more names (`jsx`, `golang`, `shell`, `tf`, `hs`, `ps1`, `objective-c`), and in lower case, so ```` ```Dockerfile ```` colours. Ensemblr's file table knows about 140 extensions and whole names such as `Dockerfile`, `Dockerfile.dev`, `Makefile`, `CMakeLists.txt`, `Gemfile`, `Jenkinsfile` and `BUILD.bazel`.
- A `.m` file opens as Objective-C, not MATLAB. Both use the extension, and nothing in a name tells them apart.
- Quick start now makes a new Project's repository on `master`, on the user's word, where it used `main`.
- **How to undo:** the `code-grammars` feature's list in `crates/ensemblr-ui/Cargo.toml`, `crates/ensemblr-ui/src/highlight/grammars*`, and the tables in `apps/ensemblr/crates/ensemblr-app/src/model/review/language.rs`. Quick start's branch is one argument in `apps/ensemblr/crates/ensemblr-daemon/src/quick_start.rs`.

## The diff's rows run to the pane's edge (2026-11-19)

- Reported by the user: a bare strip showed on the right of the diff viewer. The rows' list stood 16 px (`scrollbars::GUTTER`) clear of the pane's right edge so the scrollbar never covered text, and the line tints, the "Show hidden lines" band and the split filler all stopped there.
- The list now spans the pane. Each row keeps its text clear of the bar with padding inside its own tint: a unified line on its frame, a split row on its right half, and a thread or the composer with a 16 px strip that takes the filler's tint when the filler is on the right. The surface still measures itself 16 px short of the edge, so columns, wrap, the split threshold and sideways scrolling don't change.
- Text could have run under the bar, as it does in most editors. It stays clear because the 2026-11-12 entry keeps text off the bar's strip wherever text reaches the right edge.
- **How to undo:** `rows`, `Under::frame` and `Under::halves` in `apps/ensemblr/crates/ensemblr-app/src/ui/review/code_surface.rs`, and `split` and `line_frame` in `code_surface/row.rs`.

## `#` lists issues and pull requests in every state (2026-11-20)

- Reported by the user: `#247` in the composer said "No issues or pull requests match", because `#` listed only open pull requests, open GitHub issues and Linear issues that weren't completed or canceled. The user asked for every state, ordered from Backlog to Completed, then draft, open and closed pull requests.
- `#` now also asks for the Linear view's list (`IssueScope::Window`, the 250 most recently updated issues of each account in every state) beside the started and unstarted lists, and keeps completed and canceled issues. Linear's search already found every state; the app dropped those rows.
- `ListIssues` lists every state, since only `#` sends it. `ListPullRequests` takes `every_state` and `search`, both `#[serde(default)]`, so an older client still gets every open pull request. `#` asks for every state. Create from… keeps the open ones: a Workspace can't be made from a merged pull request. `PullRequestInfo` carries `state` (open, merged, closed) and `IssueInfo` carries `closed`, both `#[serde(default)]`. `PROTOCOL_VERSION` went to 40.
- `gh` lists at most 200 pull requests and 100 issues. With every state and nothing typed, the daemon lists the open ones on their own as well and merges the two lists, so a run of newer merged pull requests can't push an older open one out. A pull request both lists hold keeps the copy updated last, and when `gh` can read only one of the two lists, that one is still the answer. Once the typing pauses, `#` also searches the Project's pull requests in every state, as it already searched its issues. GitHub's search finds a number, so `#247` finds pull request 247 however old it is.
- Rows are ordered first by how well they match what was typed. The Workspace's own pull request and issue still lead. Then come Triage, Backlog, Unstarted, Started, Completed and Canceled issues, then draft, open, merged and closed pull requests. The user named Backlog first and Completed last among issues; Triage and Canceled go where Linear's own workflow puts them. An open GitHub issue stands with the unstarted ones and a closed one with the completed ones; a closed draft counts as closed. Within a state, this Project's rows come before another Project's Linear issues, as before.
- An issue can be listed twice, by the Backlog and by a list `#` asked for, and the two copies can disagree on its state. It shows once, where its best copy would sort, with the details of the copy updated last. The Workspace's own issue takes its state from a listed copy the same way. A search's answer and the lists can also arrive in either order; whichever comes last, a row keeps its copy updated last.
- Each Linear row's tag now adds its state as its team names it ("Acme · In Progress"), and a closed GitHub issue's tag reads "Closed GitHub issue", as a closed pull request's reads "Closed pull request", so done work can be told apart from open work. A closed issue keeps GitHub's open-issue mark.
- The popup still shows at most 50 rows (`POPUP_MAX`), so with nothing typed a long Backlog can fill it before the pull requests. Typing narrows the list to what matches. The popup draws every row it holds, not only the visible ones, so a higher cap would cost frame time while typing.
- **How to undo:** `references`, `each_once` and `standing` in `apps/ensemblr/crates/ensemblr-app/src/model/chat/composer/references.rs`, `listed` and `searched` in `apps/ensemblr/crates/ensemblr-app/src/state/chat/composer/issues.rs`, `pull_requests` and `issues` in `apps/ensemblr/crates/ensemblr-daemon/src/workspaces/sources.rs`, and `pr_list` and `issue_list` in `apps/ensemblr/crates/ensemblr-daemon/src/gh.rs`.

## Phase 21: child worktrees inside a Workspace (2026-11-23)

The user asked for "software factories": a Workspace whose agents each work in a child worktree and merge back into the Workspace's own branch, never into `master`, with marks that show which agent works where. They chose merge commits, removing a child once it has merged, cutting and merging by Orchestrators and the user only, and an Agents panel grouped by worktree. The rest was decided without them:

- A child is cut from the root's committed HEAD. Uncommitted files in the root stay out, and the cut's answer counts them, so the Orchestrator can commit first.
- AFK may merge a child back. The delivery loop's "never merges" is about pull requests into the Base branch, which merging back never touches.
- Plan Mode refuses cutting, merging and discarding, because each one writes. Approval required asks first. Read only refuses.
- A child's merge target is the root's branch as it is when the merge runs. It isn't stored, so a renamed root branch or a successor branch (ADR 0156) needs nothing more.
- A Workspace with live children can't Move. Archiving one discards its children first, each with a snapshot ref, and restoring brings back the root only.
- The pull request's merge preview warns when children haven't merged back. It never blocks the merge.
- Children live in `<root>/worktrees/<repo-slug>/<workspace-slug>/<child-slug>`, outside the root's folder, so the root's watcher, file index and builds don't see them. A child's branch is `<root branch>--<child slug>`, because git can't hold both `a/b` and `a/b/c`.
- A worktree has no colour of its own. It is the `git-fork` glyph and its name, and delegation trees keep their hues.
- The three new tools stay available to roots that delegate through their Harness's own sub-agents, because ADR 0206 withholds them only from sub-agents.
- **How to undo:** the decisions are ADR 0205 and 0206. The rules are in `apps/ensemblr/crates/ensemblr-core/src/worktree.rs`, the daemon's side in `apps/ensemblr/crates/ensemblr-daemon/src/workspaces/children/`, and the tools' rows in `apps/ensemblr/crates/ensemblr-control/src/table.rs`.

## A Keychain call gives up after 20 seconds (2026-11-23)

- Reported by the user: Ensemblr's Linear tools timed out. The daemon's macOS Keychain read had no time limit. While the display was off, a Keychain prompt held each token refresh until someone answered, so every Linear call outlasted the control layer's 120 second deadline.
- A Keychain call now answers `StoreError::Locked` after 20 seconds. The blocking thread can't be cancelled. It ends when the prompt is answered, and its result is dropped. Two Linear accounts cost at most 40 seconds, inside the deadline.
- The agent still reads "Linear couldn't be reached" for a locked Keychain, because the token path maps every store error to `Problem::Unreachable`. That was left for later.
- **How to undo:** `KEYCHAIN_WAIT` and `within` in `crates/ensemblr-secrets/src/macos.rs`.

## A child worktree's agent is refused the root, and the Agents panel marks rows (2026-11-24)

- Reported by the user: a probe Session in a child worktree asked to write into the root's `.context/`. The user chose that a child writes its own worktree and the root's `.context/` without asking, and is refused the rest of the root and every sibling child (ADR 0207).
- Decided while AFK: the gate reads only the paths file tools name, as it does for linked directories, so a shell redirection, or Codex's patch deletion, which it reports as `Bash`, still reaches the root from a child. Only a sandbox rule would close that, and it was left for later.
- Decided while AFK: at the user's request the Agents panel drops its worktree headers (ADR 0208). The mark sits at the right end of a row's last line, because on the meta line it squeezed the model's name. The header's actions moved to the row's right-click menu and to the command palette, which also reaches a child with no Sessions.
- Found on the way and not fixed: `EnterWorktree` passes under Workspace trusted, since the gate refuses it only while classifying, though ADR 0206 says the gate refuses it. Opening a Session in a child just after another Session's turn ends can answer `WorkspaceBusy` while the child's refresh holds the Workspace's lock. The permission path resolves a write's target but not a move's source (`moved_from`), which only the gate checks, by spelling; linked directories share that gap.
- **How to undo:** ADR 0207 and 0208. `in_other_worktree` in `apps/ensemblr/crates/ensemblr-policy/src/gate.rs`; `root_worktree` and `other_worktree_write` in `apps/ensemblr/crates/ensemblr-daemon/src/sessions/approvals.rs`; the panel in `apps/ensemblr/crates/ensemblr-app/src/ui/review/agents.rs` and `ui/review/agents/worktree_mark.rs`.

## A Workspace with nothing to push still moves (2026-11-24)

- Reported by the user: a Move from a Mac to Whopper of a Workspace that held only a conversation, on a branch never pushed, failed with "Whopper can't fetch a commit this Workspace builds on. Push it first". Whopper's clone was behind origin's Base branch, and the package carried no bundle record, so the target fetched only the Workspace's branch, which origin didn't have.
- The source's Prepare now puts the bundle record in `state.json`, as `MovedState.bundle` always said it did, so the target fetches the branch, the Base branch and then each missing commit by its id. The target does the same for a package without a record, from an older source, with the Workspace's Base branch.
- Decided while AFK: the refusal now says the target couldn't fetch the commit, and asks the user to check that it can reach the Project's remote and that the remote still has the commit. The commit was on the remote when the source last fetched, so "push it first" was wrong advice.
- The target now fetches through the Project's remote setting on both arrival paths; one of them had `origin` written in. The record's head is the WIP commit's own parent, so a commit made in an open shell during Prepare can't arrive as uncommitted changes.
- A target still on an older version fetches only the Workspace's branch when its clone already holds that branch, as after a Move there and back, so that case needs the target updated.
- Decided by the agent, at the user's request: when the target can't reach origin at all, a Workspace with no changes still doesn't move. Landing it on the target's own Base branch would put the conversation on code it never saw and drop its checkpoints, and the Workspace would no longer arrive whole (ADR 0194). The refusal loses nothing: the Workspace stays live on the source, and the Move goes through once the target can fetch, which is also the first moment the target could pull the code anyway.
- **How to undo:** `pack_up` in `apps/ensemblr/crates/ensemblr-daemon/src/moves/depart.rs`; `objects` and `derive` in `apps/ensemblr/crates/ensemblr-daemon/src/moves/arrive/branch.rs`; `now` and `fetch_needed` in `apps/ensemblr/crates/ensemblr-daemon/src/workspace_bundle/bundle.rs`; `apply_for_move` in `apps/ensemblr/crates/ensemblr-daemon/src/workspace_bundle.rs`; the text in `apps/ensemblr/crates/ensemblr-app/src/strings/moving.rs`.

## Chat tabs move among siblings (2026-11-27)

- The owner chose to let Managers and Leaves drag among their displayed siblings, bringing their descendants along. A root still moves with its group. Drafts stay in opening order after Sessions, and previews drag among previews.
- The owner chose the nearest gap between sibling blocks and one 2 px line where the move will land. Past the last visible sibling means after any siblings in "N more". A gap that leaves the dragged block in place has no line and sends no move.
- A new Session now opens after its siblings even when the user has ranked open Sessions in the Workspace. A Workspace with only empty ranks still opens Sessions in ID order.
- When only the open root fits in the strip, dragging cannot put it before the roots hidden in "N more". A follow-up will reveal "N more" during a drag.
- **How to undo:** ADR 0209, the drag modules in `apps/ensemblr/crates/ensemblr-app/src/model/chat/tabs/drag.rs` and `apps/ensemblr/crates/ensemblr-app/src/ui/chat/tabs/drag.rs`, and the opening rank in `apps/ensemblr/crates/ensemblr-daemon/src/sessions/tabs.rs`.

## Harness activity: background work and the goal (2026-11-27)

- The user asked for a way to display, monitor and cancel Claude Code's and Codex's background work and `/goal`. Everything below was decided without them.
- **Scope cuts.** Out of the phase, each a follow-up: API retry, status and warning notices; Codex plans and Claude's `TaskCreate`/`TaskUpdate`; `/loop`, `ScheduleWakeup` and Cron; hook events; MCP reconnect, sign-in and elicitation; Stop all; move to background; the `ProposeGoal` card; a confirmation when closing a tab with work running; Codex's client-launched processes.
- **Stop ends the turn only.** Background work keeps running until the user stops that task. Where a CLI can't spare it, the capability and the Stop tooltip say Stop ends it too. Claude's `perTaskStopAffordance` is declared only on a CLI version known to honour it.
- **The strip above the composer.** The activity strip is one 28 px line above the composer, drawn like the queue strip, with popovers for the tasks and the goal, rather than a Dock tab or the Agents panel. It shows above a sub-agent's read-only strip too.
- **Claude's Clear interrupts the turn.** Claude has no goal API, so Clear while a turn runs interrupts it, then sends `/goal clear` ahead of the queue, because the goal's Stop hook would keep the turn going.
- **Codex `/goal` interception.** Codex has no slash commands, so the daemon turns a composer message that starts with `/goal` into the native call, and a bare `/goal` answers with the current goal as a command output entry.
- **The mode rules.** Stopping a task and pausing or clearing a goal are user actions, allowed in every mode, AFK included. Setting or resuming a goal goes through the check a sent message goes through, so Plan Mode refuses it. None of the operations is on the agent control table.
- **Live state, not logged.** The registry and the goal aren't written to the event log, so a daemon restart starts them empty and a recorded goal never shows as current until the Harness confirms it. Timeline entries stay as history.
- **No Stop all.** A user with many tasks stops them one at a time in this phase.
- **No Claude goal shown (Revision 1).** Claude Code 2.1.332 reports `active_goal` only over Remote Control, so Ensemblr shows no Claude goal, sends Set and Clear as `/goal` messages and shows the command's output as a timeline entry. Clear Goal stays enabled on Claude because the app can't know whether a goal is set.
- **Rows and requests carry their run.** A task id repeats when Claude Code resumes a task, so `StopBackground` and `ReadBackgroundOutput` name the run, and the daemon and the Claude driver both answer "gone" for a run that isn't current. The council first declined this, then reversed.
- **A stop for a missing task is Done.** An output read for a missing run is a typed failure, so a stale reply can't replace the last good tail with an empty one.
- **Foreground tasks stay out.** A task that started with `is_backgrounded: false` gets no registry row and no Started or Ended entry until it moves to the background.
- **A snapshot replaces membership only.** A surviving task keeps its details; foreground metadata is kept for at most 64 entries.
- **A timed-out stop can be retried.** After 10 s the row says the outcome is unknown and Stop is enabled again. Nothing retries on its own.
- **A deferred Claude Clear waits 30 s** for the interrupted turn's Result, then fails with its typed failure. Clear goes ahead of the follow-up queue; a queued Set Goal can still run later.
- **Output reads never block the actor.** They run detached with a 5 s deadline and one read in flight per task.
- **The CLI version is read once**, with the flags on the binary's identity, not per Session.
- **Entries carry the task's description**, so rows keep their names after an app restart.
- **Two `master` failures fixed at the user's request:** the bench's JSON fixture now writes `environments`, and `vendor/gpui-fast-apple.patch` makes the unused `stage` in the vendored shader compile only where used.
- **Tab strip room.** The strip reserves the sum of every tab's activity marks next to the overflow control, a conservative upper bound on the hidden tabs' marks.
- **No "Open chat" from a background Subagent row.** A Subagent's entries live in the parent's timeline, so there is no chat to open. The popover keeps its current sentence until the app can reveal a call in the timeline.
- **Set Goal needs a running Harness.** Setting a goal on a Session whose Harness isn't running isn't built; typing `/goal …` works.
- **How to undo:** ADR 0210 and `docs/plan/ensemblr/phase-22-harness-activity.md`; the code parts are listed in that file's Parts table.

## Harness errors: native screens with a way out (2026-11-28)

- The user asked for an audit of every error state Claude Code, Codex and Pi produce, a plan for native screens with action items, and the build: Codex models on the non-UI parts, Claude models on the UI. They chose: New Session after a lost conversation starts with the failed prompt only; Not responding after 3 minutes of silence; Continue at reset both by AFK and by a switch on the rate-limit row; one Harness warning notice per source and name per turn. Everything below was decided without them.
- **Notifications.** A failed turn notifies with one body per code, and Not responding notifies once. Start problems, live status and Continue at reset don't.
- **One taxonomy.** `TurnFailure` grows to fifteen codes, merged where the recovery is the same. A start or resume problem is live state on the Session's summary, never a timeline entry.
- **The Harness's words travel, bounded.** A failure keeps up to 4 KiB of the Harness's or provider's text, sanitized and redacted, shown only under Details. The code still picks the sentence (ADR 0115).
- **Scope cuts.** Out of the phase, each a follow-up: compacting on request, provider billing links, Claude's `startup_failure_reason`, model fallback and reroute notices, sub-agent failure reasons, Connector reconnect and sign-in, a counter of malformed Harness frames, the Setup fix run's raw message, Codex's misalignment workflows.
- **Review rules.** The council loops' changes are listed in the phase file's "What review added": one primary per Session, one disclosure style, the rate-limit line, in-place sign-in whatever Setup says, Turn off that never toggles, "Not sent yet" under a start block, no Copy path, a refused Permission mode change staying a toast, Models unreadable without detail, one sanitizer, the wall-clock check for Continue at reset, the send lock, and the driver fixes.
- **Disk.** With about 40 GB free, every build of the phase shared one `CARGO_TARGET_DIR` under the Workspace's `.context/`.
- **How to undo:** ADR 0211 and `docs/plan/ensemblr/phase-23-harness-errors.md`; the code parts are listed in that file's Parts table.

## The UI in eleven languages (2026-11-29)

- The user asked for Russian and Greek beside English in both apps, then for German, Spanish, French, Italian, Japanese, Korean and both Chinese scripts, a default that follows the system, a pinned language in Settings, no language directive for agents, and a layout that holds in every language. They chose system-font fallback, English for prompts the app writes, live switching, Fluent catalogues, and Linux's desktop font with Inter behind it. The run went on in AFK mode; the rest was decided without them.
- **Which system language counts.** Only the first in the system's list. A Mac set to Portuguese, then Russian, shows English. Chinese goes by its script subtag, then by its region.
- **Where the choice lives.** Ensemblr: `app.general.language`, app-only, still carried by "Copy settings to…", since it is the user's preference. Concierge: `language.json` beside `shortcuts.json` in the UI's own config folder.
- **Register.** German "Sie", French "vous", Spanish "tú", Italian "tu", Russian "вы", Greek the polite plural, Japanese です/ます, Korean 해요체, Chinese "你". Simplified Chinese follows mainland usage, traditional Taiwan usage. Buttons take the form native apps of each language use. Sentence case everywhere but German nouns; English menus keep Title Case.
- **Terms.** Each language's fixed terms are in `docs/i18n/<code>.md`. German keeps several product terms in English (Workspace, Board, Harness, Connector, Orchestrator); Russian and Greek follow Ensemblr 0.2's glossary; git words follow what each language's developers say.
- **What stays English.** Prompts the app writes for an agent, commit messages, branch names, pull request bodies, what the app posts to Linear and GitHub, logs, both CLIs, the single-instance socket's reply, and the reports the user copies for support (Diagnostics, About, the cutover report). The Diagnostics pane's own statuses are translated.
- **GPUI's components** keep their own words in the languages gpui-component ships (Russian, Italian, both Chinese) and in English elsewhere, so an input's Copy and Paste stay English in German, Spanish, French, Greek, Japanese and Korean.
- **Translations and reviews.** Claude Sonnet 5.5 translated Russian, Greek, German, French and Japanese; GPT-6.2-Sol translated Spanish, Italian, Korean and both Chinese. Each language was then read against its English by the other provider (GPT-6.2-Astra or Claude Opus 5.5), which fixed in place. Japanese and Italian's second half had a second full pass. Only Russian has had a native reader (a sample by the lead); the others are machine translations a user report would correct.
- **The catalogue test is strict.** A new UI word needs its message in all eleven languages before `just check` passes.
- **The Linux font** comes from `kdeglobals` on KDE, `font-name` on GNOME-like desktops, else fontconfig's `sans-serif`, falling through when a family isn't installed. Inter ships as six static TTFs (about 1.6 MB). This code was never compiled on Linux: no Linux machine was reachable during the run.
- **Long text that can't flex.** gpui-component's inputs can't ellipsize a placeholder, so a placeholder too long for its field was shortened in that language instead (the composers in fr, el, es, ja and ru, a few fields in es and el). The permission-mode list keeps the picker's height and scrolls, since an option drawn outside the popover would close it on a click.
- **Greek keeps its Latin terms.** The second layout pass's reviewers read Harness, Fleet, Connector, Todo, Prompt and the git words in the Greek UI as untranslated. `docs/i18n/el.md` keeps them Latin on purpose, so they stay until a native reader says otherwise.

## A turn's changes as chips, with Restore on their head (2026-11-29)

- Asked by the user: the diff summary under a turn ran to a full-width row per file, and Restore sat apart on its own hairline line. They wanted a few files as chips with only their names, a way to show the whole list, and a quieter Restore inside the new block. A design council of Opus 5.5 and GPT-6.2-Sol proposed the layout; Codex models built the model and the app's wiring, Claude models the drawing.
- **Chips.** At most four, as many as fit the column, then "9 more". No "+" on that chip: next to the green "+629" it would read as an addition. Chips show no +/−; the rows have it.
- **Order.** The biggest change first (lines added and removed), then by path, so the few chips that show are the files that changed most. The rows keep that order, so showing them all only adds.
- **Same names.** Two files with the same name each get the shortest run of parent folders that tells them apart, muted before the name, as editor tabs do. A unique name stays bare.
- **Restore.** A quiet button with its icon at the right end of the summary's head, always visible, shown only when the turn started from a Checkpoint. It opens the same restore dialog. The Checkpoint entry kind is gone: nothing else drew it.
- **Folding.** Every turn starts folded. Shown whole, a turn stays so while the Session's timeline is open; a Show fewer line ends the list whenever the folded row hides files, and folding from it brings the head back to where the line was.
- **Chip widths.** The draw code measures names from the text system's per-character advances, without kerning. A name measured a little short can only drop one chip early.
- **Languages.** The two new words, "9 more" and Restore's tooltip, are in all eleven catalogues of `ensemblr-ui`. The Checkpoint line's message left the app's catalogues with the line. The translations reuse each catalogue's word for a turn.
- **Left out.** Marks for new, deleted or renamed files: the summary comes from the turn's Edit and Write calls, which don't say which. Grouping by folder, and a scroller inside the list.

## Tool calls, pictures and answer paths open in a tab (2026-11-29)

- Asked by the user: a click on an image read's picture should open it in a tab, a Read, Write or Edit line should offer a way to open its file in a tab as a diff or a preview, and a path the agent writes in an answer should show as a file chip that opens the same way. Councils of Opus 5.5 and GPT-6.2-Sol settled the interaction and reviewed the code and the screenshots.
- **The link.** The path on the line is the link, not an icon button: it looks the same at rest, takes an underline in its own colour while the pointer is on its line, and turns link ink on the path itself. Its hit band is the line's full height. Concierge's lines keep a plain path.
- **What opens.** The decision is made at click time. A finished Edit or Write opens its diff when the Changes panel's live list (All changes or Uncommitted, or All changes with no Base branch) has the file, with that list's source. Anything else opens the file preview: a Read, a call that hasn't finished, a file outside the worktree (read-only, badged) and a file of a Child worktree. The tooltip says "Open in a tab" either way, since it can't know which will open.
- **Paths.** A path is anchored on the Session's own worktree, and `.` and `..` collapse by their text, as the daemon's own anchoring does. A `~/` path goes to the daemon as written. An `LS` call names a folder, so it gets no link.
- **A ranged Read.** It opens its file at its first line. The line isn't part of the preview's identity, so another range of the same file reuses the tab and moves its cursor. Markdown shown formatted and pictures open at the top.
- **Menus.** A right click on a tool line offers Open in Tab, Open Diff in Tab (only while the list has the file), Copy Path and Show in Folder; on a picture, Open in Tab, Open in Image Viewer, Show in Folder and Copy Path. Show in Folder and the image viewer are left out for a Workspace on another Machine and for `~/` paths; the viewer is left out for SVG. Copy Path copies the path relative to the Session's worktree when the file is inside it. The rows are menu-local, not commands: their path may belong to a Workspace the panel doesn't show.
- **Answer chips.** Only inline code that the daemon confirms is a regular file inside the Session's worktree, or the Workspace root, becomes a chip; it asks once per path, and never about a streaming answer. The chip shows the file name and the line when one was written (`column.rs:40`), with the full path in its tooltip, and opens as the tool-line link does, at that line. Copying gives back the text as written. Absolute paths elsewhere and `~/` paths stay inline code.
- **Left out.** Opening a Child worktree's own diff from the timeline, a keyboard key for the timeline's menus, and moving tooltips off the pointer.

### 2026-11-30 · Reuse an existing checkout (TSC-417)

- **Decision:** A clone request opens an existing checkout in place when the destination is a directory and its normalised `origin` matches the requested repository. The destination itself cannot be a symlink. Symlinks in its parent path are allowed. This applies to the clone dialog, the Environment switch in the composer and a full Workspace move.
- **Why:** The destination Environment may already have the repository on disk without a registered Project. Registering it keeps its files, branches and configuration as they are.
- **How to undo:** Restore the occupied-destination check in `apps/ensemblr/crates/ensemblr-daemon/src/projects.rs`.
- **ADR:** none.

### 2026-11-30 · Refresh GitHub avatars (TSC-418)

- **Decision:** The daemon serves saved GitHub avatars immediately and refreshes files at least 24 hours old in the background. The app asks again hourly. This replaces the 2026-10-27 decision to keep each saved avatar indefinitely.
- **Why:** Owners can change their avatars. Serving the saved file while refreshing keeps avatars available offline.
- **How to undo:** Restore the previous cache behaviour in `apps/ensemblr/crates/ensemblr-daemon/src/avatars.rs` and remove the app's hourly refresh.
- **ADR:** none.

### 2026-12-01 · Removing an Environment the Fleet lists

- **Decision:** The ⋯ menu on an Environment's card offers Remove from Fleet… for a Fleet member, with the Fleet section's confirmation, and Remove… for every other entry. An entry shown as the same Environment as another, or one of several with the same Fleet key, has Remove…, which takes only that entry away. Remove from Fleet… can't be picked while another Fleet change runs or while the Fleet's list doesn't have the member.
- **Why:** A member's card had neither action, so a second entry for one Machine could not be removed. A duplicate can hold the key of the entry it repeats, so Remove from Fleet… there would take the real Machine out of the Fleet.
- **How to undo:** Offer Remove… only for entries with no member in `apps/ensemblr/crates/ensemblr-app/src/ui/settings/environments.rs`.
- **ADR:** 0225 covers how a listed member finds its entry.

### 2026-12-01 · Open :PORT and `ssh` aliases

- **Decision:** At each connection and reconnection to an Environment with an `ssh` login, the app runs `ssh -G` and keeps the host it names in memory. It doesn't log in. It does run the `Match exec` commands in the user's own config, as every `ssh` run does. The whole lookup has a time limit, which stops `ssh` but not a `Match exec` command it started. A saved host that isn't an alias goes to the browser as typed. An alias opens the real host's IP address, IPv4 first. Loopback, unspecified and IPv6 link-local addresses don't count, since an alias for a forwarded port would open this computer. An alias with no usable address opens the Fleet member's host if there is one, and otherwise the saved host. Until the first answer, and when `ssh -G` can't say whether the host is an alias, the button uses the saved host, so a host that works is never replaced on a guess. During a reconnection the last answer stays until the new one arrives. Open in keeps the alias. This replaces the alias rule of 2026-11-18.
- **Why:** The user's Linux Machine opened `http://bigmac:PORT`, and `bigmac` exists only in its `~/.ssh/config`. Machines without an `ssh` login for BigMac opened its IP address. Development servers often refuse hostnames they don't know, so an IP address works more often than `bigmac.local`. Editors read `~/.ssh/config` themselves.
- **How to undo:** Use `remote_of` for the button in `apps/ensemblr/crates/ensemblr-app/src/ui/dock/bar.rs`.
- **ADR:** none.

### 2026-12-01 · Addresses on bridge ports

- **Decision:** On Linux, the addresses a daemon reports leave out those on interfaces that are ports of a bridge, which it finds by `/sys/class/net/<name>/brport`. `Status` and the Fleet's list both use these addresses. The kind of address doesn't matter: a direct cable's `169.254.*` address stays.
- **Why:** On a Docker host whose `dhcpcd` gives each container's `veth` port a link-local address, 23 of its 30 Fleet addresses couldn't be reached from another Machine. They changed as containers restarted, and each change was passed on to every member. A dial starts one address every 250 ms for 10 s at most, so they could use up its time before the real address. ADR 0190 rejects guessing from the kind of address. Whether an interface is a bridge port is a fact the kernel reports.
- **How to undo:** Drop the bridge port check in `apps/ensemblr/crates/ensemblr-daemon/src/environment.rs`.
- **ADR:** none.

### 2026-12-01 · Readable Workspace names

- **Decision:** Use trimmed text to recognise explicit creation slugs and the original input to allocate the branch and folder. Keep a valid explicit name such as `---` when no words remain. Pull request titles supply the full label and branch-based names use the last segment. Exclude common branch words, including `issue`, from issue-key matching. Startup can repair a cut Workspace's slug-style name even when its branch differs. An adopted slug-style name must match the last segment exactly, using the original branch for direct branch adoption and the current branch for other sources. Only direct branch adoption can qualify through an exact match to the old whole-branch display, and only if the stored name contains a hyphen or underscore. User naming events with a name and existing placeholders are protected.
- **Why:** A continuation can change the branch without changing the saved name. Pull request titles and explicit names can also look like the old whole-branch display, even when both words belong in the name.
- **How to undo:** Remove the startup call to `repair_at_start` in `apps/ensemblr/crates/ensemblr-daemon/src/ops.rs` to stop future repairs. Names already written to the log can be restored with Rename Workspace.
- **ADR:** 0226.

### 2026-12-01 · A keyring that answers after the daemon starts

- **Decision:** On Linux, the daemon watches the session bus for `org.freedesktop.secrets` to get an owner. When it does, the daemon tries to open a keyring that isn't open, at most 5 times, 2 s apart. A locked keyring keeps its 60 s wait. Every wait between attempts now starts when the last attempt ends, so an unlock prompt dismissed after more than 60 s doesn't come straight back. When a keyring starts to answer, the Keyring and GitHub sign-in checks that haven't passed run again. The systemd unit still starts with `default.target`. This adds to the 2026-11-09 entry on Infisical and the keyring: calls still open the keyring as before.
- **Why:** The setup checks ran once as the daemon started, so a keyring that came up later left both checks failed until the user checked again. `gh` keeps its token in the same keyring. `After=graphical-session.target` can't delay the daemon, because that target starts after `default.target`. Starting the daemon with the graphical session would leave headless Machines without one, and the keyring can still come up later. The bus reports the change, so nothing polls (ADR 0108). The extra attempts cover a service that takes its name just before it answers.
- **How to undo:** Remove `late.rs` from `ensemblr-daemon`'s `integrations/keyring/` and its call in `ops.rs`, and `follow_keyring` from `setup.rs`. Half an hour.
- **ADR:** none. ADR 0108 and ADR 0125 still apply.

### 2026-12-02 · Linear's Work on issue: what Ensemblr decides alone

- **Decision:** A live Workspace already made from the issue is opened again instead of making a second one. A Project found by Linear's folder still has its `[linear] teams` applied, so a team it doesn't take is refused with `issue_not_taken`. The teams fallback counts only Projects that list `[linear] teams`. Linear's `LINEAR_PROMPT`, `LINEAR_ISSUE_BRANCH_NAME`, `LINEAR_PROJECT_NAME`, `LINEAR_PULL_REQUEST_COMMENT_ID` and `LINEAR_TOOL_COMMAND` are ignored. A refusal no app was there to see waits 60 s for the next app.
- **Why:** The Backlog already hides an issue that has a live Workspace, so a second one would surprise. The teams check is the rule every other way of making a Workspace from a Linear issue follows. A Project without `[linear] teams` takes every issue, so counting it would make every fallback ambiguous. The draft attaches the issue and its details go in the preamble, so Linear's prompt repeats them, and Ensemblr names branches with `git.branchPrefix`.
- **How to undo:** The reuse and the Project choice are steps 2 and 3 of `OpenLinearIssue` in `ensemblr-daemon` (phase 26's file says where). The hold's 60 s is one constant beside the control feed.
- **ADR:** 0229.

### 2026-12-02 · Linear's Work on issue: council review decisions

- **Decision:** Ensemblr writes `coding-tools.json.bak` only when it replaces another program's command, and writes nothing when the entry already matches. Replacing asks the user first: the daemon refuses unless the request says `replace` (`ensemblr linear setup-script --replace`). Work on issue reaches only this Machine's apps, never a Fleet app. An AppImage running unpacked points Linear at `/usr/bin/env APPIMAGE_EXTRACT_AND_RUN=1 NO_CLEANUP=1 <image> cli linear open`. A confirmation is not bound to the exact command the user saw: a command written by a third program between the question and the answer is replaced, and lands in the `.bak` copy.
- **Why:** The council (Claude Opus 5.5, GPT-6.2-Sol) found that repeated set-ups overwrote the only copy of the user's own command, that the palette replaced it without asking, that Fleet apps took updates meant for this Machine, and that the FUSE-free command could delete a running app's extracted files. Binding the confirmation to the command shown would need another protocol field for a race the backup already covers.
- **How to undo:** The backup and `replace` rules are in `apps/ensemblr/crates/ensemblr-daemon/src/integrations/linear/script.rs`; local-only delivery is the `local` flag on control followers in `apps/ensemblr/crates/ensemblr-daemon/src/control/feed.rs`.
- **ADR:** 0229.

### 2026-12-03 · Open :PORT reads the text a terminal shows, in more forms

- **Decision:** The run script's port detector reads what the terminal's parser prints, with line feeds, carriage returns and tabs, instead of the raw output. Styles, hyperlink targets, titles and every other escape sequence never reach it, and a style between digits doesn't split them. Besides a host then a colon, it now takes `on port N` and `at port N`, with `port(s)` and a `:` or `=` allowed (Express's "listening on port 3000", Spring Boot's "Tomcat started on port 8080"), and `on :N` or `at :N` (Gin's "on :8080"). A host after a scheme counts only after `http://` or `https://`, so `jdbc:postgresql://localhost:5432` and Node's `Debugger listening on ws://127.0.0.1:9229` name none, and a host after user info (`postgres:postgres@localhost:5432`) never counts. A port is passed over when a whole word earlier on its line says it is taken, failed or a helper's: `already`, `in use`, `error`, `fail`, `failed`, `failure`, `unable`, `cannot`, `could not`, `livereload` or `database`, in any case. The scanner keeps the line it last read, up to 512 bytes, so that check holds across chunks; a longer line can lose a word from its start. Cursor moves don't separate text, so a full-screen program that places parts of an address apart may still join them. Known gaps: a store named without a scheme (`Connected to Redis at localhost:6379`) printed before the app's line still wins; a passed-over word in an app's name in every log line (Spring Boot's `[database-api]`) hides its port; a port announced before a bind that then fails (Gin) isn't taken back. This adds to the 2026-10-26 entry on where a port ends.
- **Why:** Vite prints its port bold (`localhost:\x1b[1m41438\x1b[22m/`), so the detector met an escape byte where the digits start, and the dock never offered Open for Vite or anything built on it. A filter of its own would have to track the parser's states by hand, and the council found four places one drifted. Express, Spring Boot and Gin print no host, and Create React App and Next.js print a busy port before the one they move to. Spring Boot DevTools and Jekyll print LiveReload's port, and Flyway and Prisma a database's, before the app's own.
- **How to undo:** `ensemblr-terminal`'s `listen.rs` and the `listen` calls in `handler.rs` and `emulator.rs` restore feeding raw bytes; the forms and refusals are in `ensemblr-core`'s `terminal/listening.rs`. Half an hour.
- **ADR:** none.

### 2026-12-04 · Restart after a macOS update from Ensemblr 0.2

- **Decision:** The macOS bundle names its desktop executable `Ensemblr` and its CLI `ensemblr-cli`. It includes a relaunch script for ShipIt. Local macOS Concierge bundles use the Release update policy.
- **Why:** ShipIt takes the install name from the desktop executable and starts a helper at its old bundle path after the swap. On a case-insensitive volume the desktop and CLI need distinct names. Concierge's local bundle used the Developer policy even though its places and keyring service match the installed app.
- **How to undo:** Revert the macOS bundle names, relaunch resource and Concierge channel setting. Upgrades from 0.2 may rename the app and require the user to reopen it.
- **ADR:** 0231.

### 2026-12-04 · Where the update toast goes in each view

- **Decision:** In the centre, the toast floats below each view's fixed top: History's title and bar, the Board's toolbar, banners, picker and column headers, Linear's toolbar, banners and search box, and a diff tab's header and notices. Over Settings, setup and the cutover review it floats at the top right of the page, which has no fixed top, in both apps. There it can cover a control until the user closes it or scrolls past.
- **Why:** Settings used to hide the toast, but only General carries the update action and the reopen request showed nowhere else. The first attempt put a tray under those pages, which pushed the whole page up and drew the toast unlike every other view. The user asked for it to float.
- **How to undo:** The overlay branch of Ensemblr's `MainWindow::render`, Concierge's `MainWindow::placed_toast`, and each view's `top_height`.
- **ADR:** none.

### 2026-12-04 · Check for Updates

- **Decision:** The user can ask for an update check in both apps: from Check for Updates under About in each app's macOS menu bar, from Ensemblr's Linux title band menu and palette, from Concierge's tray menu (its only menu on Linux), and from a refresh button in the Automatic updates row. The daemon wakes its update worker and answers when the worker finishes a check, or after 30 seconds with the state it reached; a download carries on after that. Both controls are off while automatic updates are off, because the switch's own text says the app won't check, and while a check, download or install runs. A check that finds nothing newer, or fails, says so in the update toast for 6 seconds. One that finds a release shows the usual offer, even one the user closed earlier. Concierge's menu and tray items bring the Main window forward first, so the toast has a window to show in, and open Settings' General when no check can start, since they can't be greyed out.
- **Why:** ADR 0220's worker checked only at start and every four hours, and a check that found nothing changed nothing on screen. Checking with updates off would mean letting the worker check in its off state, which contradicts what the switch tells the user.
- **How to undo:** `UpdateRequest::Check` and `Updates::check_now` in `ensemblr-update`, `Updates::check` and the check fields of `Model` in `ensemblr-update-client`, the refresh button in `ensemblr_ui::updates::view`, `CheckForUpdates` in Ensemblr's `command/updates.rs`, and Concierge's `check_for_updates` in `app.rs` with its menu bar and tray items.
- **ADR:** none. ADR 0220's schedule stands, with this check added.

### 2026-12-04 · The palette's Lock acts on History's ticked rows

- **Decision:** Lock Against Bulk Delete is on only while History shows rows ticked, and locks each. A row's own lock button still locks and unlocks. It is off everywhere else.
- **Why:** The daemon locks archived Workspaces only, and every other Workspace command targets a live one, so the palette's command could never succeed. A ticked row is History's one visible selection. A locked row can't be ticked, so unlocking stays on the row.
- **How to undo:** `Ctx::ticked` and the Lock handler in `command/handlers.rs`.
- **ADR:** 0230.

### 2026-12-06 · The Workspace's remote selects its pull request repository

- **Decision:** The Workspace's configured remote selects the GitHub repository for pull request tracking and agent prompts. For a github.com remote, the daemon caches the requested owner and name without regard to case and uses GitHub's canonical repository in prompts. A stored repository with a different name can be fetched once per daemon run. This replaces the 2026-10-26 rule that `repo_github` is read once and never refetched. In a fork clone, Create PR opens the pull request inside the fork with `--repo <fork>`. To open a pull request upstream, set `remote_origin = "upstream"` or open it by hand. Ensemblr tracks pull requests whose head and base are in the same repository.
- **Why:** The GitHub CLI may default to the upstream repository in a fork checkout, where it cannot find pull requests opened on the fork.
- **Known limits:** Close-out records are keyed by PR number. If a fork PR reuses a number already closed out for an upstream PR in the same Workspace, Ensemblr reads the old close-out. A remote without a github.com URL keeps the checkout-default `gh repo view` lookup. This includes SSH aliases such as `git@github-work:…`, `ssh.github.com:443`, and GitHub Enterprise.
- **How to undo:** Restore the Project's cached default from bare `gh repo view` and remove the explicit repository from pull request prompts.
- **ADR:** none.

### 2026-12-07 · A plan's file belongs to the plan still open

- **Decision:** A revision rewrites the file of the Session's plan while it is Pending or Refining. A plan submitted after the last one was approved, handed off or dismissed gets a file of its own. Revisions keep counting across a Session's plans, so an answer that names a revision names one plan. This narrows the 2026-10-26 rule of one plan file per Session.
- **Why:** Hand off attaches the plan by its path, and the implementer reads the file live. Reusing the path let a later plan in the planning Session replace the plan another Session was implementing, and lost an approved plan's file.
- **How to undo:** pass the record's plan as `previous` whatever its state, in `ensemblr-daemon`'s `plans::submit`.
- **ADR:** none.

### 2026-12-07 · An approved plan waits for its turn across restarts and Moves

- **Decision:** Approve keeps its approval (the prompt its turn sends and the plan's path) in the daemon's `local_settings` until that turn reaches the Harness. After a restart, an approval whose prompt no longer waits in the queue goes with the Session's next prompt. A Move carries its Sessions' approvals, and the source drops its copies. Hand off's Same model, for a Session that recorded no model, opens on the planning Harness's own default, as the planner did.
- **Why:** An approval held only in memory was lost when the daemon restarted before its turn started, and the agent was never told to implement the plan. Naming a model from the catalogue instead could pick one the planner never ran on, or none while the catalogue was still loading.
- **How to undo:** keep approvals in memory only (`ensemblr-daemon`'s `plans::approval`), and name a catalogue model in `plans::open_implementer`.
- **ADR:** none.

### 2026-12-09 · The gate refuses Harness CLIs launched from a shell

- **Decision:** Phase: none; asked for directly. The gate refuses, in every mode and role, `codex exec`, `codex e` and `codex review` (the subcommand being the first word after Codex's valued global options `-c -m -p -C -s -a -i --enable --disable --add-dir --local-provider` and their long forms), `claude` with `-p`, `--print` or a short cluster holding `p` before any `--`, and `pi` with `-p`, `--print` or `--mode`. Programs match by basename, behind wrappers, `bash -c`, `sh -c` and `nix develop -c`. The classifier is `shell::harness_launch` returning `HarnessLaunch { label }`, the refusal code is `RefuseReason::HarnessLaunch`, and the step sits after the Plan Mode tools and before the classifying step, so Plan Mode's agent reads this reason. The same check runs on lines typed through `write_terminal`. A line too deeply nested to lex passes this check. `codex login status`, `--version`, `mcp list`, `claude doctor` and `pi --list-models` pass.
- **Why:** The user decided agents start other agents only through Ensemblr, so the user can see, steer and stop them and the gate, AFK and the queue reach them. The gate is the one enforcer.
- **Known limits:** A script that calls a CLI inside passes, as with AFK's deny list. A short cluster such as `-cp` counts as `-p`.
- **How to undo:** Remove the step in `ensemblr-policy`'s `gate.rs` and the check in `write_terminal`.
- **ADR:** 0235.

### 2026-12-09 · A Workspace's port starts a block of ten

- **Phase:** none; asked for directly, on phase 9's `ENSEMBLR_PORT`.
- **Decision:** the user asked for ten ports per Workspace so a second and third dev server take `ENSEMBLR_PORT + 1` and `+ 2`. Chosen without them: blocks start at the range's first port and step by ten; ports past the last whole block go unused, and a port range variable of fewer than ten ports stops the daemon at start; a port stored before blocks holds the ten from it, so no new block overlaps an older Workspace's `+ 1` to `+ 9`; with no block free, a new Workspace falls back to a single port inside no other Workspace's ten; one creation chooses and records a port at a time; existing Workspaces keep their ports. ADR 0236 has the reasons.
- **Why:** aligned blocks keep the arithmetic and the test cases obvious, and treating an old port as the start of its own block protects every Workspace without moving a port under a running dev server (ADR 0196).
- **How to undo:** `ensemblr-core`'s `port.rs` (`BLOCK`, `allocate`, `free`), the guide's `terminals.md`, the `ensemblr` skill's settings reference and the playbook's `workspace.md`. About fifteen minutes.
- **ADR:** 0236.

### 2026-12-09 · Processes an agent starts don't reach the daemon's socket

- **Phase:** none; asked for directly, after a review found that any process of the user's could export sign-ins and approve Infisical projects over the socket.
- **Decision:** the user chose refusing the whole connection, the log plus the client's refusal text (no app UI), marking every terminal and queue job a control call starts, and no app confirmation. Chosen without them: the variable `ENSEMBLR_AGENT` with the value `<who>@<socket>`, so a scratch daemon admits the installed one's agents; `fleet.sock` closes without an answer, since its wire has no refusal for this; a client whose environment can't be read is admitted with a warning; a shell restored after a restart comes back unmarked; `write_terminal` refuses a line whose program is `ensemblr`, because a Root may type into a shell the user opened; a Child worktree a Session cuts runs its setup with that Session's mark; the environment is read on a blocking thread in each connection's own task, never in an accept loop; an app an agent started shows `failures-agent-process` from its catalogue, in all eleven languages, and quits instead of retrying, so it lets go of the single instance; the CLI's refusal adds whose mark it carries, read from its own `ENSEMBLR_AGENT`, and that a terminal outside it is clean, never a way to shed the mark, since the agent reads the same stderr.
- **Why:** agents have no use for the socket (ADR 0111), and an inherited variable survives `setsid` and double forks on both platforms, where process ancestry doesn't. Failing open on an unreadable environment keeps the app usable if macOS ever refuses `KERN_PROCARGS2` for it. A refused app that kept retrying held the single instance, so the user's next launch forwarded to it and stuck.
- **Known limits:** a program started with the variable removed passes, and so does a script typed into a shell the user opened. A long-lived process an agent starts, such as a tmux server or an editor, passes the mark to the terminals the user opens inside it.
- **How to undo:** remove `ensemblr-daemon`'s `agent_mark` module and its callers (`connection::serve_local` and `refuse_agent`, `fleet::tunnel::admit`, `control::launch`, `terminals::start_as`'s `mark`, `children::cut`'s `setup_in`, `compute_queue::Submit::mark`), `ensemblr-policy`'s `runs_ensemblr` and its check in `write_terminal`, `ClientError::AgentProcess`, `ensemblr-cli`'s `marked` module, and the app's `fold::quits`. About an hour.
- **ADR:** 0237.


### 2026-12-10 · The Linear delta has a per-account request budget

- **Phase:** 14, Integrations.
- **Decision:** The user chose a refresh on activation and every 60 seconds while the main window is active and the Linear view or Board is visible. The daemon leaves at least 30 seconds between delta attempts on one account, overlaps the last Linear timestamp by up to 60 seconds, and resumes from the cursor on the next eligible read if four pages of 50 leave more results. A full sync prunes up to the later of its start time and the newest result. An Integrations follower queues at most 64 written issue ids per frame.
- **Why:** Several windows can ask the same Environment at once. The gap coalesces their requests, the overlap catches updates near the timestamp boundary, and the page and feed caps bound the work of one refresh.
- **Known limits:** A bulk edit can make the next read run a full sync. Once a follower's write list reaches its cap, further writes still invalidate the list, and the next visible refresh fetches the open detail.
- **How to undo:** Change the thresholds in `apps/ensemblr/crates/ensemblr-daemon/src/integrations/linear/sync.rs` and the feed cap in `apps/ensemblr/crates/ensemblr-daemon/src/integrations/feed.rs`.
- **ADR:** 0238.

### 2026-12-11 · GitLab at parity with GitHub, on gitlab.com and self-managed hosts

- **Phase:** 28, GitLab.
- **Decision:** the user chose full parity with GitHub, for gitlab.com and for self-managed GitLab hosts, through `glab`.
- **Why:** they work in GitLab projects too, and a partial port would leave the Board, Checks or merge missing for them.
- **How to undo:** set `git.forge = "none"` on a Project; removing GitLab takes out phase 28's `gitlab` modules and the `Glab*` variants.
- **ADR:** 0242.

### 2026-12-11 · Pull request latency is fixed in the seam phase

- **Phase:** 27.
- **Decision:** the user chose to fix the status delays inside the forge seam's phase, so both forges inherit them. They named four: checks and merge state lagging on an idle pull request, a stale status after an app or daemon restart, conflicts showing late when the base moves, and a push after failed CI taking a while to show checks running.
- **Why:** the monitor is rewritten for the seam anyway, and GitLab's tighter rate limits need the same probes.
- **How to undo:** the probes, signals and lanes are in `ensemblr-daemon`'s `review/forge/monitor.rs`; setting the probe intervals to the tier intervals turns them off.
- **ADR:** 0241.

### 2026-12-11 · The probe and lane values

- **Phase:** 27.
- **Decision:** chosen without the user:
  - the repository probe every 15 s, the checks probe every 10 s, and the shown Workspace every 5 s;
  - budgets of 300 GitHub probes a minute and 120 requests a minute per GitLab host, with a pause under 10% of the remaining limit;
  - a 400 ms stagger at start, and a refresh on reconnect of snapshots older than 60 s;
  - extras at 3, 8, 15 and 30 s after a push to an open pull request, at 5, 15 and 30 s after a base move, and at 2, 10 and 30 s after a pull request command ends;
  - four background and two interactive lanes per host, and 45 s for a read call;
  - ETags kept in memory only.
- **Why:** they meet ADR 0241's target table while a GitHub user with fifty Workspaces stays inside the hourly limit, because unchanged conditional answers are free. GitLab's budget is a guess at a safe share of gitlab.com's limits.
- **Known limits:** the first probes after a restart count against the limit. GitHub's secondary limits count 304s.
- **How to undo:** the constants in `review/forge/monitor.rs` and `review/run.rs`. Minutes.
- **ADR:** 0241.

### 2026-12-11 · The forge CLIs get the login shell's forge variables

- **Phase:** 27.
- **Decision:** the user's `glab` is signed in to gitlab.com through `GITLAB_TOKEN` in their shell, and they asked that the daemon see the same environment and count an environment token as signed in. Chosen without them:
  - the list of variables;
  - the shell's value wins over the daemon's inherited one;
  - a re-read on Check again and after a sign-in, at most every 10 s;
  - names only in diagnostics.
- **Why:** a daemon started by launchd or the desktop session never sees a shell profile's exports, which is why an earlier explorer's `glab` got a 401.
- **Known limits:** a variable set only in an interactive shell's startup file that the `-l -i` read doesn't run is missed.
- **How to undo:** `ensemblr-daemon`'s `spawn::adopt_login_environment` back to `adopt_login_agent`.
- **ADR:** 0240.

### 2026-12-11 · glab signs in through a terminal, for each host

- **Phase:** 28.
- **Decision:** the user chose `glab auth login --hostname <host>` run in a Dock terminal or copied, per host. Ensemblr never handles a GitLab token apart from the Fleet copy. The daemon does not run `glab`'s browser sign-in itself, unlike `gh`'s.
- **Why:** `glab`'s browser sign-in waits for a localhost callback and needs an OAuth application on a self-managed host, and its device flow needs GitLab 17.9. The terminal works for every host and method.
- **How to undo:** add a `SignIn` job for `Program::Glab` in `setup/fix_jobs.rs`.
- **ADR:** 0242.

### 2026-12-11 · A host is GitLab when glab is signed in to it, or a setting says so

- **Phase:** 27.
- **Decision:** the user chose classification from `glab`'s signed-in hosts with a per-Project override, and no network probe. The setting is `git.forge` (`auto`, `github`, `gitlab`, `none`), in settings.toml with a personal-layer override; the name was chosen without them. `github.com` stays GitHub's only host, so GitHub Enterprise Server is unchanged.
- **Why:** a probe would send requests to hosts the user never named.
- **How to undo:** core's `forge::classify`.
- **ADR:** 0239.

### 2026-12-11 · GitLab's words through a Fluent forge select

- **Phase:** 28.
- **Decision:** the user chose a `$forge` select in each message, so GitLab Projects show "merge request" and "MR". Code and docs keep "pull request" as the generic term (glossary).
- **Why:** a sentence glued from parts breaks in other languages (ADR 0212).
- **How to undo:** the catalogues' selects.
- **ADR:** 0239.

### 2026-12-11 · Additions on the wire, cheap renames in local tables

- **Phase:** 27.
- **Decision:** the user chose additive changes to synced events and the wire, and table renames only where a migration is cheap. Chosen without them:
  - `repo_github` becomes `forge_repo`;
  - `github_issues` gains a `forge` column instead of a new name;
  - `github_threads` and `pr_snapshots` keep their names because Moves carry them;
  - the Rust types `GithubThread` and `GithubComment` become `ForgeThread` and `ForgeComment` without changing their serialized form;
  - links gain two kinds of their own, `gitlab_issue` and `merge_request`.
- **Why:** Fleet peers and Move targets may run an older daemon.
- **Known limits:** the migration still moves the store's version, so the daemon can't roll back past phase 27.
- **How to undo:** a reverse migration.
- **ADR:** 0239.

### 2026-12-11 · GitLab merges use the project's method plus a squash toggle

- **Phase:** 28.
- **Decision:** the user chose the project's merge method, named in the dialog, plus a squash toggle that follows the project's `squash_option`. Chosen without them: `MergeMethod::Rebase` is refused on GitLab, and the override for failing checks is hidden because GitLab has no administrator bypass.
- **Why:** GitLab fixes the method per project, so offering three methods would offer ones that fail.
- **How to undo:** the GitLab arm of the merge preview.
- **ADR:** 0242.

### 2026-12-11 · GitLab merges never auto-merge

- **Phase:** 28.
- **Decision:** the user chose to always send `auto_merge=false` (`merge_when_pipeline_succeeds=false` on older servers), the same as GitHub today, where Ensemblr never passes `--auto`.
- **Why:** `glab mr merge` turns auto-merge on by default when a pipeline runs, so a Merge button would schedule a merge instead.
- **How to undo:** a second button that sends `auto_merge=true`.
- **ADR:** 0242.

### 2026-12-11 · glab installs through Homebrew first

- **Phase:** 28.
- **Decision:** the user chose Homebrew first. GitLab's release archive is offered on macOS only with a signing Team ID the builder verified from a real downloaded release and pinned, as `gh`'s is. Otherwise the row offers a link. Explorers saw `W6RC2CZR58` on glab v1.138.0, which needs checking again.
- **Why:** `checksums.txt` is unsigned and comes from the same place as the archive, so the code signature is the only independent check.
- **How to undo:** `setup/glab_archive.rs` and its fix.
- **ADR:** 0242.

### 2026-12-11 · Copy sign-in includes glab

- **Phase:** 28.
- **Decision:** the user chose to include `glab` in the Fleet's Copy sign-in, with the token in memory only and never logged or stored, and the environment-token case handled. Chosen without them:
  - export tries the adopted variable, then `glab config get token`, then the token line of `glab auth status --show-token`;
  - the dialog warns that a browser sign-in's token expires on the target, and that a `GITLAB_TOKEN` on the target takes precedence.
- **Why:** parity with `gh`'s copy (ADR 0191).
- **Known limits:** if the real `glab` gives no way to read a keyring-stored token, only environment and plaintext tokens copy; the builder records what it found here.
- **How to undo:** remove `SignInRef::Glab` handling in `integrations/export.rs`.
- **ADR:** 0242.

### 2026-12-11 · The Backlog's rule for GitLab

- **Phase:** 28.
- **Decision:** the user chose GitHub's rule: each Project's 100 most recently updated open, unassigned issues.
- **Why:** one rule across forges.
- **How to undo:** the query in `integrations/trackers/gitlab.rs`.
- **ADR:** 0242.

### 2026-12-11 · GitLab capabilities can be unknown

- **Phase:** 27 (types), 28 (detection).
- **Decision:** the user chose capability detection with an explicit unknown state for what a self-managed tier or version lacks. Chosen without them: `GET /version` once a day per host, and an endpoint answering 403 or 404 marks its capability unsupported.
- **Why:** free tiers lack approval rules and merge trains, and older servers lack `detailed_merge_status` and `auto_merge`.
- **How to undo:** core's `Capability` and the daemon's detection.
- **ADR:** 0239, 0242.

### 2026-12-11 · The live GitLab test

- **Phase:** 28.
- **Decision:** the user asked for `just ensemblr-test-live-glab`, mirroring `just ensemblr-test-live-gh`, against a scratch project named by `ENSEMBLR_LIVE_GLAB_REPO`. Chosen without them: the variable takes `host/path`, gitlab.com when no host is given.
- **Why:** self-managed hosts need the same test.
- **How to undo:** the recipe and `tests/review_live_glab.rs`.
- **ADR:** 0242.

### 2026-12-11 · How the daemon reads GitLab

- **Phase:** 28.
- **Decision:** chosen without the user:
  - the daemon uses `glab api` REST for every read and write;
  - the glab Setup rows show only when `glab` is installed or a Project is on GitLab;
  - review threads are resolvable discussions only, and a diff note is outdated when its position's head isn't the merge request's;
  - avatars are fetched without credentials;
  - the GitLab logo is Simple Icons' (CC0 1.0) with a trademark note.
- **Why:** REST objects are GitLab's documented contract, while `glab`'s JSON per subcommand changes between its frequent releases. GitHub-only users shouldn't see GitLab rows. Discussions that can't be resolved are general comments, which GitHub's threads leave out too.
- **Known limits:** the outdated rule can call a note outdated whose line didn't change.
- **How to undo:** the `gitlab` fetch and parse modules; the icon file and its licence note.
- **ADR:** 0242.

### 2026-12-11 · The forge setting is a personal setting, and the committed one wins

- **Phase:** 27.
- **Decision:** chosen without the user: `git.forge` is read as `PersonalSetting::Forge(Option<ForgeSetting>)` (not a `RepoSetting::Forge`), `RepoKey` has no Forge key yet, and the committed `.ensemblr/settings.toml` layer wins over the personal one, as for every other repository setting. `ForgeSetting::Github` accepts github.com only; `Gitlab` accepts any host.
- **Why:** one layering rule for every repository setting; ADR 0239's "personal overrides" wording would make this the only exception. A GitHub Enterprise host isn't supported, so `github` on another host would only hide a mistake.
- **Known limits:** a user can't override a committed `git.forge` from their own machine. ADR 0239 now says the committed layer wins (ADR 0244).
- **How to undo:** `layers::forge` in core and the `PersonalSetting::Forge` arm.
- **ADR:** 0239.

### 2026-12-11 · Failure variants that carry no host

- **Phase:** 27.
- **Decision:** chosen without the user: `RefreshProblem::GlabNotAuthenticated` has no host (it stays `Copy`), while `ReviewFailure::GlabNotAuthenticated { host }` has one. `ReviewFailure::GlabFailed { command: ReviewGlab, status }` and `Failure::GlabUnavailable` sit beside the `gh` ones. `GitlabMergePolicy` lives in core's `review::merge` and protocol re-exports it. `SettingsResponse::ForgeOwners` carries `last`; `ForgeAvatar` answers `GhAvatar { path }`; `PublishProblem::GlabMissing` exists; `SignInExport::Gh` and `Glab` carry `from_environment`, skipped on the wire when false.
- **Why:** the least change to wire types that older clients already read: additions only.
- **How to undo:** the variants, one by one; none is read by an old client.
- **ADR:** 0239, 0240.

### 2026-12-11 · The `gh repo view` fallback stays (superseded by ADR 0272)

- **Phase:** 27.
- **Decision:** chosen without the user: a checkout whose `origin` gives no forge URL, with `git.forge = auto`, still asks `gh repo view`, as before.
- **Superseded:** ADR 0272 accepts an unclassified remote only when `gh repo view` reports the same repository path, ignoring ASCII case. Every later call names that answer with its host. A missing or mismatched answer refuses forge actions. Local-path test origins now use classified URLs with local transport.
- **Known limits:** it asks `gh` about a host the classifier didn't recognise; only for a checkout with no usable remote address.
- **How to undo:** `refresh::view_repo`.
- **ADR:** 0239.

### 2026-12-11 · The probes cover GitHub only, and how they decide to poke

- **Phase:** 27 (GitHub), 28 (GitLab).
- **Decision:** chosen without the user: `probe::call` answers `None` for GitLab (a `shortcut:` marker). The repository probe compares each listed pull request with the stored snapshot (no `seen` map) and remembers what it poked for, so the same answer doesn't poke twice; the first checks probe pokes only when the snapshot says pending and the probe says done. `AFTER_COMMAND` fires at +2, +10 and +30 s after a pull request command's tool result (for terminals, after the line is sent). Reads give up after `READ_PATIENCE`, 45 s; writes keep `GH_PATIENCE`, 2 minutes.
- **Why:** the stored snapshot is already the truth to compare with; a second map would drift from it. A stuck read must not hold a lane for 2 minutes now that probes run every few seconds.
- **Known limits:** a probe that sees the same difference after a failed refresh doesn't poke again until something else changes.
- **How to undo:** `review/forge/probe.rs` and `signals.rs`; the constant in `review/run.rs`.
- **ADR:** 0241.

### 2026-12-11 · Unused forge scaffolding was dropped, and the stubs are marked

- **Phase:** 27.
- **Decision:** chosen without the user: the `ForgeCli` dispatch enum, `ApiAnswer::not_modified` and `retry_after`, and `Hosts::accounts` were deleted (nothing reads them; the lanes read the headers themselves). `glab::api` stays, marked `expect(dead_code)` outside tests until phase 28 calls it. The `Tracker::Gitlab`, `TrackerKey::Gitlab` and `Program::Glab` arms in the daemon are minimal placeholders marked `shortcut:` for phases 28 and 29's work.
- **Why:** clippy runs with `-D warnings`; a type no code reads is a lie about the design.
- **How to undo:** restore `forge/cli.rs` from the phase 27 commits if phase 28 wants a dispatch table.
- **ADR:** 0239.

### 2026-12-11 · Project info reads the forge on each call

- **Phase:** 27.
- **Decision:** chosen without the user: `ProjectInfo.forge` is classified each time a Project's info is built, from its `origin` and `git.forge`, and the capabilities come from the stored `forge_repo` row. The daemon republishes every Project when the signed-in `glab` hosts change.
- **Why:** the answer depends on the signed-in hosts and the setting, which change without a Project changing.
- **Known limits:** each `ListProjects` reads the committed settings file of every Project; cheap for dozens of Projects, worth caching at hundreds.
- **How to undo:** `projects::info`.
- **ADR:** 0239.

### 2026-12-11 · `glab auth status --all --output json` is parsed defensively

- **Phase:** 27, 28.
- **Decision:** chosen without the user: the daemon accepts a hosts map of entry lists, a list of entries with `host` or `hostname`, and entries under a host-named key, reading stdout first and stderr as a fallback; `GITLAB_HOST` of the login shell counts too.
- **Why:** the JSON's shape isn't documented in the planning notes.
- **Known limits:** unverified against a real `glab`; phase 28's live test should pin the shape.
- **How to undo:** `glab::parse_auth_status`.
- **ADR:** 0240.


### 2026-12-11 · Phase 28 review stays within the phase 27 contract

- **Phase:** 28, package P2.
- **Decision:** preserve the existing core and protocol types. `Repo` cannot cache `issues_enabled` or `only_allow_merge_if_pipeline_succeeds`; the former belongs to the Backlog path and the latter is read when determining required pipeline checks.
- **Why:** phase 28 freezes those types. Adding a cache field would change the agreed package boundary.
- **Known limits:** repository metadata may need an additional read for required checks. REST pagination stops with a typed failure after 100 pages or a repeated page; it never returns a truncated passing result. The existing refresh lane wrapper spans a fetch operation, which can include several sequential GitLab REST calls; P2 adds no nested semaphore acquisition.
- **How to undo:** extend the repository contract in a later phase and adjust `review/forge/gitlab/fetch.rs`.
- **ADR:** 0239, 0242.


### 2026-12-11 · Phase 28 review fixture provenance

- **Phase:** 28, package P2.
- **Decision:** retain allowlisted public GitLab REST captures with synthetic identifiers and text. Use synthetic responses for merge-status transitions, positional resolvable discussions and nonempty bridges that the captured request did not contain.
- **Why:** read-only calls can capture existing states without changing a real project. The public request supplied draft status, pipeline jobs, empty bridges, non-resolvable discussions, approvals, deployments and an environment.
- **Known limits:** P2 initially tested the closer directly, including failed reads and already-closed issues, while issue-source creation awaited P3. P3's dispatch has now landed: `SourceRequest::Issue` produces `Tracker::Gitlab`, which the existing close-out selector routes to the GitLab closer. No additional Rust wiring is needed; the integrated scenario remains for integration testing.
- **How to undo:** replace the synthetic responses with new sanitized captures when representative requests exist. The fixture module is local to the two review test binaries to reuse their existing review helper without duplicate module loading.
- **ADR:** 0242.

### 2026-12-11 · GitLab outside review (phase 28, P3)

- **Decision:** require glab 1.122.0, whose release notes name `b479524a: feat(auth): add JSON output to auth status` (https://gitlab.com/gitlab-org/cli/-/releases/v1.122.0). The installed 1.133.0 returns a `hosts` array; only successful accounts with usernames count as signed in.
- **Decision:** macOS installs through Homebrew when available, otherwise offers GitLab’s installation page. No release binary’s Developer ID was independently verified, so no archive installer or Team ID is pinned.
- **Decision:** Fleet export prefers the effective environment token, then `config get token --host`, then the case-insensitive token field from `auth status --show-token`. Both real read-only lookups succeeded and matched, with output captured only in memory. Status prints on stderr. `auth login --help` confirms stdin import; live import was not run because the brief forbids sign-ins.
- **Decision:** explicit Check again may fill a wholly absent global git identity from a successful GitLab account. Passive startup never writes git config. Existing identity and include directives are preserved; use commit_email, then public_email, otherwise report that identity cannot be filled.
- **Known limits:** GitLab avatar fetching reuses the bounded image downloader and stale cache, without GitHub’s single-flight and retry backoff. Add these when repeated avatar requests become material. Repository and namespace lists cap at 1000, matching the existing dialog.
- **How to undo:** daemon setup, integrations/export, workspaces, quick_start and avatars modules. No core, protocol or event contract changed.
- **ADRs:** 0239, 0240, 0242.

### 2026-12-11 · Policy and agent text for glab (phase 28, P4)

- **Decision:** chosen without the user: read-only `glab` reads are `mr view|show|list|ls|diff|approvers`, `issue view|show|list|ls`, `ci|pipe|pipeline list|status|get|trace`, `repo view`, `release view|show|list|ls`, `auth status` and `version`, checked against glab 1.133 (`show` and `ls` are aliases, `pipe` and `pipeline` are deprecated names of `ci`). Everything else is refused by default, including `mr note list`.
- **Decision:** `glab api` reads with GET. Fields are allowed only with an explicit `--method GET` (they become query parameters) and never on `graphql`; `--input` and `--form` are always refused. glab has no `-p`, `-q` or `-t`, so its value-taking flags are exactly `-F -H -X -f` and their long names, `--form`, `--hostname`, `--input`, `--output` and `--placeholder`.
- **Decision:** beyond the plan, `glab api` on a path with a `variables`, `access_tokens`, `personal_access_tokens`, `impersonation_tokens`, `deploy_tokens`, `triggers` or `secure_files` segment is refused in Read only, Plan Mode and AFK, and `glab ci get --with-variables` is refused in all three: both print secrets the way `glab variable list` does.
- **Decision:** AFK also refuses `glab variable *`, `glab config get token` and `glab auth status -t|--show-token`, so the Done-when test (`glab variable list` refused in Read only, Plan Mode and AFK) holds. `mr unapprove` and `mr delete` are refused with the plan's list. `mr update --auto-merge` doesn't exist in glab 1.133; the rule stays for a later release. `mr rebase` and `mr note list` pass.
- **Decision:** `merge_named` now reads `merge`/`accept` beside `pull`, `pr`, `mr` or a `merge request` pair, and ignores the pair when it is only the noun (`list_merge_requests`, `get_merge_request`).
- **Decision:** the delivery loop's GitLab step 6 says `glab ci status --live` or `--wait`, `glab ci get --with-job-details`, `glab ci trace <job-id>`, `glab mr view --comments` and `glab ci retry <job-id>`. It states no exit-code behaviour, which glab 1.133's help doesn't document. A Workspace on no forge keeps GitHub's text; AFK's directive says "pull request or merge request" for it.
- **Known limits:** the GraphQL approve mutation's name (`mergeRequestApprove`) is unverified; the deny list holds it as a guess. The GitLab MCP server's tool names are matched by words, best effort.
- **How to undo:** `ensemblr-policy`'s `shell/read_only/glab.rs`, `shell/glab_words.rs`, and the `glab` arms of `shell/afk.rs`.
- **ADR:** 0242.

### 2026-12-11 · Agents are told when a Workspace continues and when the worktree leaves its branch (phase 28, P4)

- **Decision:** chosen without the user: the Continue note is kept in memory (`Agent.continued`), told once to each root Session of the Workspace, and dropped when the Owned branch no longer matches. Nothing is persisted. The mismatch note reads `<git_dir>/HEAD` every turn, says nothing for a detached `HEAD`, and skips Sessions in a Child worktree.
- **Why:** the incident (a user's "fresh branch" request made the agent cut a branch Ensemblr didn't follow) needed both facts in the agent's context. An event for it would break Machines on older builds, and the mismatch note covers a restart.
- **Known limits:** a restarted daemon forgets the Continue note. A detached `HEAD` isn't reported. The GLOSSARY's Owned branch entry now says "the branch the record names, normally the one checked out".
- **How to undo:** `continued.rs`, `workspaces/head.rs`, `brief/branch.rs`, and the two fields of `BriefFacts`.
- **ADR:** 0243.

### 2026-12-11 · The `$forge` select has three keys, and static labels stay neutral

- **Phase:** 28.
- **Decision:** chosen without the user: Words that depend on a forge take `$forge` (`github`, `gitlab`, `other`, `other` the default). Menu and palette labels, the command-table reasons, control-call lines, failure codes that carry no forge and every message read through a `const Msg` (which takes no variables) say "pull or merge request" instead of selecting.
- **Why:** A static menu bar and `Msg` consts can't read the Project's forge, and the control call and `Failure` codes carry none.
- **Known limits:** Menus show the combined wording on both forges; a forge field on the control call (protocol) would let them select.
- **How to undo:** the `strings` modules; the English ftl files.
- **ADR:** 0242.

### 2026-12-11 · The Open GitLab project dialog clones through `https://host/path`

- **Phase:** 28.
- **Decision:** chosen without the user: The dialog passes `https://<host>/<path>` to the existing clone call, and lists repositories through `list_forge_repositories`.
- **Why:** The daemon's clone routes by address (phase 28's daemon package), and the wire has no forge field on `CloneProject`.
- **Known limits:** Confirmed against P3's `projects::clone_target`: a `https://host/path` address on a host `glab` is signed in to goes to `glab repo clone`; an address on an unknown host is refused.
- **How to undo:** `ui/projects/gitlab.rs`.
- **ADR:** 0242.

### 2026-12-11 · GitLab owners show GitLab's mark, not an avatar

- **Phase:** 28.
- **Decision:** chosen without the user: Quick start and the Open dialog draw GitLab's mark for GitLab owners.
- **Why:** The avatar call is GitHub's (`ForgeAvatar` fetches by path without credentials, but the owner picker shows no GitLab picture yet).
- **Known limits:** No picture for a group; the name carries it.
- **How to undo:** `ui/projects/owners.rs`.
- **ADR:** 0242.

### 2026-12-11 · The `git.forge` row is built and hidden

- **Phase:** 28.
- **Decision:** chosen without the user: The repository settings' Git forge row exists, writes `PersonalSetting::Forge` and shows committed over personal, but is hidden in production.
- **Why:** `RepoKey` (protocol) has no `Forge`, so the repository settings view never carries the setting's value, and phase 28 adds no protocol type.
- **Known limits:** Users can't change the setting from the app until `RepoKey::Forge` and the daemon's key view exist; `.ensemblr/settings.toml` works.
- **How to undo:** `ui/settings/repo/git.rs`, `model/settings/forge_row.rs`.
- **Superseded** by the 2026-12-11 entry "Either forge CLI is enough, and Open Project is one flow": the row is always shown and reads both layers from the repository settings answer.
- **ADR:** 0242.

### 2026-12-11 · The merge dialog's squash toggle sends `Squash` or `Merge`

- **Phase:** 28.
- **Decision:** chosen without the user: On GitLab the toggle chooses `MergeMethod::Squash` or `MergeMethod::Merge`; the project's own method comes from the daemon.
- **Why:** The wire's `MergeMethod` has no separate squash flag.
- **Known limits:** The daemon maps the pair to GitLab's `squash` parameter.
- **How to undo:** `model/review/merge.rs`.
- **ADR:** 0242.

### 2026-12-11 · A Backlog with issues off shows no banner

- **Phase:** 28.
- **Decision:** chosen without the user: A GitLab project with issues turned off shows an empty Backlog and nothing else.
- **Why:** The protocol has no `SourceProblem` for it, and phase 28 says it isn't a failure.
- **Known limits:** A distinct note needs a protocol field.
- **How to undo:** `state/trackers.rs`.
- **ADR:** 0242.

### 2026-12-11 · Both forges at onboarding use the neutral words

- **Phase:** 28.
- **Decision:** chosen without the user: When the user picks GitHub and GitLab together, the onboarding words use `other`, and the welcome card reads "Open a hosted Project".
- **Why:** `$forge` has one value per message.
- **Known limits:** None.
- **How to undo:** `ui/onboarding/**`.
- **Superseded** by the 2026-12-11 entry "Either forge CLI is enough, and Open Project is one flow": onboarding has one forge step and no choice between forges.
- **ADR:** 0242.

### 2026-12-11 · The GitLab sign-in terminal rechecks by polling

- **Phase:** 28.
- **Decision:** chosen without the user: After "Run in a terminal" for `glab auth login`, the app polls `list_terminals` every 2 s (10 minutes at most) and asks Setup to check again when that terminal ended or closed.
- **Why:** The protocol has no terminal-finished callback with the host (the orchestrator relayed this); gh's flow rechecks on window activation.
- **Known limits:** Up to 2 s of polling per open sign-in terminal. Confirmed against P3: any explicit `recheck_setup` probes, so the recheck also fills a missing global git identity (`setup::run` with `probe`).
- **How to undo:** `state/setup.rs`.
- **ADR:** 0242.

### 2026-12-11 · Either forge CLI is enough, and Open Project is one flow (phase 28, council round 1)

- **Phase:** 28.
- **Requirements (the user's):** either `gh` or `glab` alone is enough to use Ensemblr, and a forge CLI counts only when a Project uses that forge or neither is set up. There is one "Open Project" flow that detects the forge, with no per-forge split in onboarding, Quick start or Create from.
- **Decision:** chosen without the user: the daemon decides which forge rows matter. `Check.relevant` and `SetupReport.forge_ready` are additive fields in `ensemblr-core` that `report_of` fills from the forges the Projects resolve to. A forge's pair is relevant when a Project resolves to it, when its pair passes and no Project resolves to the other forge, or when no pair passes. `ready` keeps meaning the Harness only.
- **Why:** the CLI renders the same report, and a rule both UIs need goes in Rust.
- **Decision:** chosen without the user: an address on a host no forge claims, or whose forge CLI is missing or signed out, clones with plain `git clone`, and the user sets `git.forge` afterwards in the repository Forge row. `CloneProject` stays as it is, so the protocol gains no request.
- **Decision:** chosen without the user: forge classification keeps `host:port` for `https://` origins only (`project_key::authority_and_path`). An `scp` or `ssh://` port is an SSH port. The Project key keeps dropping the port.
- **Decision:** chosen without the user: with no GitLab Project, the GitLab sign-in check passes when any account on any host is signed in. It no longer assumes gitlab.com.
- **Known limits:** a Project whose host is unknown has no pull requests, Checks or Backlog until `git.forge` is set. The old `ListGhOwners`, `ListGhRepositories` and `GhAvatar` requests stay until the app stops calling them.
- **How to undo:** `ensemblr-core`'s `setup.rs`, the daemon's `setup.rs`, `setup/checks.rs`, `projects.rs` and `forge/mod.rs`, and the app's onboarding and projects views.
- **ADR:** 0244.

### 2026-12-11 · Policy gate fixes from council round 1 (phase 28)

- **Decision:** chosen without the user: `glab api` on a `pipeline_schedules` segment is refused in Read only, Plan Mode and AFK, because its GET returns variable values. A `runners_token` field in `projects/<id>` or `groups/<id>` is an accepted exposure: refusing those GETs would break ordinary reads of a project.
- **Decision:** chosen without the user: AFK refuses a merge request write (`projects/<id>/merge_requests/<iid>`) whose body or fields come from a file (`--input`, `--form`, `-F name=@file`), since the line can't be checked for `state_event`. It refuses a `glab api graphql` call with a file body or query, and `mergeRequestUpdate`, which can close a merge request. The `gh api` twin refuses a write to `pulls/<n>` with a `state=` field, a file body or a file field. It passes with an explicit `GET`, and `--jq .state` is a read.
- **Decision:** chosen without the user: AFK refuses `alias set` and `alias import` for both CLIs: an alias can hide a denied command from the line-based gate. `alias list` passes.
- **Decision:** chosen without the user: `glab ci status` stays allowed in Read only, Plan Mode and AFK. Checked on glab 1.133.0 against a local fake server with no TTY and standard input closed: it prints the pipeline's jobs and exits, with no action prompt. The prompt needs a terminal, and an agent's shell has none. A test of glab's own TTY behaviour needs a PTY and a real glab, so the policy table pins only the allow rows.
- **Known limits:** the AFK guard is still a guard against the model's habits, not a boundary (`python -c` can run `gh`). GraphQL's approve mutation name is still a guess (phase 28, P4 entry).
- **How to undo:** `ensemblr-policy`'s `shell/afk.rs` and `shell/glab_words.rs`, and the rows added to `tests/fixtures/afk-bash.tsv` and `plan-bash.tsv`.
- **ADR:** 0242.

### 2026-12-11 · Login-shell forge variables stay out of scripts and queued jobs (phase 28, council round 1)

- **Decision:** chosen without the user: `spawn::command` keeps adding the login shell's forge variables for the daemon's own tools. `spawn::base_command` is the same command without them, and `spawn::script` and the compute queue's runner start from it. A repository's archive script and a queued job get what the daemon inherited, as before ADR 0240.
- **Why:** both run repository code. A token from the login shell in their environment can be printed to a log or sent away. ADR 0240 had listed the archive script among the children that get them.
- **Known limits:** the other tools started through `spawn::command` (the editor opener, for one) still get the variables. Only the daemon's own git, `gh` and `glab` need them.
- **How to undo:** `spawn.rs` and `compute_queue/runner.rs`.
- **ADR:** 0240, 0244.

### 2026-12-11 · A Workspace's forge comes from its review remote, and the Continue note waits for the send (phase 28, council round 1)

- **Decision:** chosen without the user: the forge that the per-turn brief and the delivery loop speak for a Session's Workspace is the one its review remote's address names under the Workspace's `git.forge` layers, as review reads it. It used to be the Project's `origin`. A Workspace pushing to another remote on another forge gets that forge's words.
- **Decision:** chosen without the user: a Session is marked told of the Continue note once its turn reaches the Harness (`Continued::told`), not when the preamble is composed. `Continued::peek` marks nothing, so a turn that fails to send tells the note again on the next one.
- **Known limits:** the note is still in memory only. A Session that sends a turn and fails after the Harness took it is told twice at worst.
- **How to undo:** `sessions/modes.rs`, `continued.rs` and `sessions/actor/prompts.rs`.
- **ADR:** 0243.

### 2026-12-11 · Two documented claims corrected (phase 27)

- **Decision:** ADR 0239 now says the committed `git.forge` wins over the personal one, which is what `layers::forge` does and what phase 27 decided.
- **Decision:** phase 27's plan said `just ensemblr-test-live-gh` asserts that a check finishing shows within 15 seconds. `tests/review_live_gh.rs` has no such assertion, and the plan lines now say so. A live deadline test is open work. The Linear issue's own claim is the orchestrator's to correct.
- **How to undo:** `docs/adr/0239-*.md` and `docs/plan/ensemblr/phase-27-forge-seam-and-pr-latency.md`.
- **ADR:** 0239.

- Council round 3: explicit clone addresses keep the exact transport and port through git; HTTPS uses a signed-in forge CLI only as a per-command credential helper, while path forms use the host-selected CLI. All clones allow HTTPS and SSH only. Environment tokens are scoped to their login host (GitLab/GitHub defaults when unset); unknown checkout authorities use stored credentials. Workspace settings and remote govern review suppression and cached snapshot relevance (ADR 0244).

### 2026-12-11 · Host/path clone contract and credential authority (phase 28, council round 4)

- **Decision:** chosen without the user: listed repositories and typed paths use additive `CloneHostedProject { host, repository, destination }`; explicit URLs and scp addresses keep `CloneProject`. Each command resolves forge credentials from one environment snapshot. GitLab tokens require a matching effective API authority; gh retains its own public and Enterprise token rules. HTTPS clone helpers are URL-scoped. Review snapshots, deployments and checking state share one accepted repository/PR identity; watcher changes invalidate cached resolution (ADR 0244).


### 2026-12-11 · Forge parity follow-up

- **Decision:** ADR 0245 makes a ready forge relevant even when Projects use the other forge. Diagnostics and Settings → Git always show both; an unused, unready forge is quiet. Onboarding folds only unready forges.
- **Decision:** `Fact::GitProtocol(String)` is a tagged enum addition. Protocol 75 rejects older local and Fleet peers before Setup reports cross the connection, following ADR 0174. Fleet's encrypted transport still carries the protocol Hello. Setup reports live in memory (`setup::Inner`), not stored events; old `Account` facts remain readable and no event format changes.
- **Decision:** GitHub reports its active github.com account, as requested by the existing `--active` probe, with the environment variable name only when status names `GH_TOKEN` or `GITHUB_TOKEN`. GitLab retains its per-host accounts.
- **How to undo:** revert ADR 0245's core relevance, Setup fact producers and presentation changes together; retain protocol compatibility discipline.

### 2026-12-15 · GitLab avatars come through glab, and Projects carry a forge badge

- **Decision:** chosen without the user: a GitLab Project shows its own avatar, else its namespace's (group or user), else the tinted initial. A Project's or group's `avatar_url` is fetched without credentials first, then read with `glab api` (`projects/:id/avatar`, `groups/:id/avatar`) when that yields no image; a user's picture is only ever fetched without credentials. New `ForgeProjectAvatar { forge, host, path }` answers `GhAvatar`; protocol 76. GitLab owners show their avatar in Quick start and Open project, whose GitLab rows show the repository's avatar. A cached file is served for 24 hours without a `glab` call. A Project's own file holds only its own picture; when it has none or can't be read the answer is its namespace's owner file (the namespace the Project's answer names, else the path minus its last segment), cached on its own and never copied into the Project's. "None" deletes that subject's stale file, a failure keeps it. Cache files are named by the hash of kind, host and path, so earlier owner files are orphaned.
- **Decision:** the user asked for a badge: `project_avatar` draws the forge's icon on a round theme-colored plate in the bottom-right corner, 58% of the avatar's side, inside the avatar's own box, whenever the Project's forge is decided. Owner and repository pickers have none.
- **Why:** most GitLab Projects are private, and GitLab serves their pictures to a signed-in reader only. ADR 0242's unauthenticated fetch could not show them.
- **Known limits:** the signed-in path runs whenever the credential-free fetch yields no image (a private picture, or a timeout or oversize answer for a public one). On a server with object-storage direct download, `glab`'s redirect sends a personal access token's `Private-Token` to any host, while an OAuth `Authorization` header stays only on the same host or its subdomains (ADR 0246). No single-flight, retry backoff or negative cache for GitLab (the `shortcut:` marker stays). A GitLab avatar on a remote Environment has no blob place, as `ForgeAvatar` had none. A Project that `GET projects/:id` can't read keeps its old picture. A Project without a fresh file of its own asks GitLab for the Project on every recheck (one with no own picture never gets one; one whose advertised picture can't be read retries it each time), and a namespace with no picture is fetched again each time, usually from the Project's answer with no second request.
- **How to undo:** `ensemblr-daemon/src/avatars/gitlab.rs`, `ForgeProjectAvatar` in the protocol and client, `ui/avatar.rs` and the two owner callers; the badge is `badged` in `ui/avatar.rs`.
- **ADR:** 0246.

### 2026-12-17 · One Stop stops the agent
- **Decision:** chosen without the user: a user's Stop holds until the next message. A run the Harness starts by itself after it (a report of background work, a Steer taken late) is interrupted and dropped, and its tool calls are refused by the gate. One Stop interrupts three such runs at most. Background processes keep running. A message sent, or a queued one sent now, while a stopped run is still ending waits in the queue and goes when that run ends.
- **Why:** the Stop button needed two presses. Killing the CLI would have ended background work, and a timed window would have been a guess. The cap keeps a Harness that restarts on its own from spending quota where nobody can see it.
- **Known limits:** no deadline on a CLI that never ends the stopped turn. Dropped runs leave nothing in the history. No new UI text. If a message that waited for a stopped run can't be sent when the run ends (an update closing admission, a failed write), the whole queue stays held in its saved order, and Resume sends what the Stop held first.
- **How to undo:** `ensemblr-harness/src/stop_hold.rs`, `sessions/actor/stop.rs`, `stop_turn` in `sessions/edit.rs` and `Moment::stopped` in `ensemblr-policy`; Concierge's `task/actor/stop.rs`.
- **ADR:** 0247.

### 2026-12-20 · Project automations and the `automation` Origin
- **Decision:** chosen without the user, nine things:
  - the automation checkout is one detached git worktree per Project of the Project's own clone, at `<places>/automations/<project id>/checkout`, fetched only between runs;
  - an interval-only engine in `ensemblr-daemon`, with the interval type and due rule pure in `ensemblr-core`, re-deciding ADR 0021 for `every`;
  - on/off state, the command's SHA-256 fingerprint, run history and the last fired time live in the machine-local store beside `infisical_approved`, keyed by (Project id, automation name);
  - the compute queue's owner becomes `JobOwner::{Workspace, Automation { project, automation }}`, one round-robin lane per owner (an automation's lane is its Project), logs under `<places>/automations/<project id>/runs/`, and a Project-level redactor;
  - the last 50 runs per automation are kept, records and logs;
  - a failed fetch records a failed run naming the error, runs nothing, counts as fired and leaves the state `failing` until a run succeeds;
  - an automation name is 1 to 64 ASCII letters, digits and hyphens; the 64 cap is ours;
  - the `automation` Origin answers `denied-permission` for every op outside its five (the Bridge and the withheld sets answer `denied-scope`), and the policy treats its calls as AFK;
  - a catch-up is a run started when at least two intervals have passed since the last fired time; a skipped tick (a due tick while one of the Project's runs is queued or running) counts as consumed, so the last fired time moves to now and the skip is logged once; `createWorkspace` from this Origin does not focus the Workspace in the app.
- **Why:** the spec left the first six to the builder, and recommended the first three. A shared clock crate would move Concierge onto new code for a trigger kind Ensemblr has one of. `denied-scope` is for an id that reaches another Project, and an op the Origin has no place for is a permission problem. Nobody is there to confirm a call, so AFK's rules fit. One catch-up at two intervals keeps a single late tick from reading as a gap, and consuming a skipped tick stops one long run from logging a skip on every pass.
- **Known limits:** the two-interval threshold and the 64-character cap are guesses. A skipped tick delays the next run by a full interval from the skip. Retention drops logs with their runs.
- **How to undo:** `ensemblr-core`'s automation module, the daemon's automation engine, checkout and store migration, `compute_queue.rs`'s owner, and `ensemblr-control`'s Origin, policy and registry; a day or two for each of the engine and the Origin.
- **ADR:** 0250, 0251.

### 2026-12-20 · Undelivered Concierge messages remain in Ensemblr (phase 31, PS-424)

- **Decision:** chosen without the user: ADR 0252 replaces the no-listener refusal with a machine-local persisted unread notification, also used for negative or missing acknowledgements. Successful Bridge delivery stays on its existing path; a full mailbox stays refused.
- **Decision:** a notification is acknowledged by opening it, across all connected apps. Opening the Workspace alone does not clear it. Its needs-you mark remains while any notification there is unread.
- **Why:** a headless Environment must retain an agent's request until a user can open an app. App memory alone cannot provide that.
- **Known limits:** notifications do not sync between Environments. A late Concierge acknowledgement after the wait expires does not retract the fallback.
- **How to undo:** revert the notification protocol, daemon persistence and fallback, and app presentation together; restore ADR 0124's early refusal.
- **ADR:** 0252.

### 2026-12-20 · Project automations, as built (phase 31, PS-424)

- **Decision:** chosen without the user, when the engine, queue owner, CLI and app were built:
  - the automation checkout and run logs live under the daemon's data directory, `<data dir>/automations/<project id>/{checkout,runs}`, not under the user's root folder: `Places` has no managed directory for them and the root is the user's own;
  - the engine ticks every 30 seconds, one task per Project, so a stuck fetch of one Project doesn't delay another's tick; the declaration used to decide "due" is the checkout's last fetched one, and the checkout is fetched, and the declaration read again, only once a tick says an automation is due and none of the Project's runs is queued or running;
  - "last fired" is when the run is recorded (queued), in the same transaction as the run record, so a failed fetch counts as fired;
  - `refresh` (and `enable`) fetch an idle Project's checkout so Settings shows the merged declaration; a Project with a run going is listed from its last fetch;
  - `enable` carries the command the user was shown and is refused with `command_changed` when the checkout declares another now; enabling resets the interval, so the first run comes one `every` after;
  - Run now is refused (`off`, `changed`, `busy`) before any fetch and verified again after it; a failed fetch on Run now answers `no_checkout` and, as for an interval firing, records a `fetch_failed` run that counts as fired (ADR 0250 decision 6; the review changed this);
  - a run's `timeout` cancels its job as the queue cancels any job and the run is recorded `timed_out`; runs a stopped daemon left `queued` or `running` are marked `cancelled` ("daemon stopped") at start;
  - a daemon with no control server listening, or that can't mint a token, fails the run before it starts, with the reason on the run's record: a run without a control URL and token can't do what an automation is for (the review changed this);
  - removing a Project deletes its automation rows, checkout and logs;
  - `ensemblr automation` needs `--project` (no current-directory default), and a root an automation started shows "Started by automation <name>" in its chat tab's tooltip, fed by `SessionSummary.started_by_automation`;
  - the Settings section sits under Scripts in the Repository settings, not in a pane of its own (a new `SettingsPane` variant lives in `ensemblr-core`'s `setup.rs`).
- **Why:** the contract left them open, and each keeps the daemon's behaviour with no app attached.
- **Known limits:** Secret rows under four bytes aren't redacted in a Project's logs (the redactor's floor, as for Workspace jobs); a fetch's error is redacted of Secret rows, not of Infisical's values; a run's outcome shows `queued` until the daemon sees its job hold a slot (polled every 100 ms); the values of an automation's secrets are not in the diagnostics redaction set, only in its own log's; a merged change of `command` shows as `changed` once a fetch has seen it, not the moment it merges; `createWorkspace` keeps `name` required for every `source`.
- **How to undo:** `ensemblr-daemon/src/automation/`, the store migrations (schema 25), `compute_queue/launch.rs`, the `Request::Automation` family in the protocol and its client and CLI, and the app's automations section.
- **ADR:** 0250, 0251.

### 2026-12-20 · Project automations, daemon review fixes (phase 31, PS-424)

- **Decision:** chosen without the user, when the daemon findings of the review were fixed:
  - the settings the daemon trusts for an automation Project are the blob at the checkout's pinned revision, read through `git ls-tree` and `git cat-file` and kept in a new store table, `automation_checkout`, so a cold daemon knows the declarations without a working tree; the same migration adds `automation_enabled.invalidated` and `automation_state.failing`;
  - disable, enable, a fetch, a run's admission, a skipped tick's write and a Project's removal all take the Project's gate, so a disable can wait behind a slow fetch (at most its 60-second timeout);
  - a Project's removal cancels the running job and waits for it as long as the queue's cancel wait (six seconds) before it deletes rows and files;
  - the automation's `PATH` probe keeps the login shell and carries the run's agent mark, instead of using the daemon's fallback `PATH`;
  - a symbolic link or other non-regular settings file at the pinned revision counts as a failed fetch, not as empty settings;
  - a Project that is enabled but has nothing verified (a store from before the table) fetches on its next tick and records no run when that fails.
- **Why:** the review's findings 1 to 5, 8, 10 to 22 needed a choice the judgments left to the builder.
- **How to undo:** `automation/fetch.rs`, `automation/checkout.rs`'s `adopt` and the `LOCAL` migration `MIGRATION_PINNED` in `automation/store.rs` (schema 25).
- **ADR:** 0250.

### 2026-12-20 · Project automations, second review round, daemon (phase 31, PS-424)

- **Decision:** chosen without the user, when the second round's daemon findings were fixed by simplifying instead of patching each race:
  - a Project's removal tears the automation down between its two checks: it takes the Project's gate, cancels the run that holds the Project, waits for the job's end and refuses the removal with `busy` when the end isn't confirmed within the cancel wait. The first check refuses before anything is cancelled; a removal the second check then refuses (a Workspace created meanwhile) has already cancelled that run, which the next tick doesn't start again until it is due;
  - the automation's rows, folder and gate are removed only after the Project is out of the records; a refresh, an enable or a run that waited behind the removal finds the Project gone;
  - a run builds its environment outside the Project's gate, racing its cancellation; under the gate it re-checks the approval and the fingerprint and spawns, together. A disable cancels a job that has no process yet;
  - the verified settings and the approvals they invalidate are committed in one transaction, and cached only after it; a store failure is a failed fetch;
  - a failed fetch's error is the git operation, the branch and the exit status, never git's output: nothing is redacted or cut, so the Secret rows are no longer read for it;
  - the `symbolic-ref` and `rev-parse` lookups have the 30-second git deadline; expiry is a fetch failure;
  - schemas 24 and 25 were never released and are one migration, schema 24; a Project with automations on and no verified settings retries its fetch at most every five minutes (the third round's entry below: it records nothing when that fails);
  - enabling again keeps `failing`; a run's completion sets it even when its state row was reset;
  - the settings blob is decoded as strict UTF-8 and kept untrimmed; git's metadata is trimmed;
  - a skipped tick's or a clock-back's write is decided again against the clock read under the gate, so a tick that only waited doesn't move a newer firing back;
  - the engine's enabled-Projects query leaves out an invalidated approval.
- **Supersedes:** the entry above on removal, a fetch's error, the migration (schema 25) and a Project with nothing verified.
- **Why:** two rounds of patching the gate races each added interleavings; removing a code path (stderr redaction, the second migration, the removal's own gate hand-off) leaves fewer to get wrong.
- **How to undo:** `automation/mod.rs`'s `removing`, `automation/job.rs`'s `prepare`, `automation/fetch.rs`'s `keep` and `automation/store.rs`'s `MIGRATION`.
- **ADR:** 0250.

### 2026-12-20 · Project automations, third review round (phase 31, PS-424)

- **Decision:** chosen without the user, when the third round's findings were fixed:
  - a Project's removal checks, tears the automation down and checks again: the first check refuses a removal already known to fail before anything is cancelled, so only a refusal there guarantees that no run was cancelled; the second, made under the Project's lock after the teardown, is the only one that can refuse once a run was cancelled;
  - a Workspace's creation records itself under the same Project lock and, if the removal won, is refused with `unknown_project` and rolled back through the existing path;
  - a Project with automations on and no verified settings writes nothing to the store when its fetch fails: no run and no state row. The fetch error stays in memory and the list shows it; the retry waits five minutes by the daemon's monotonic clock, and re-checks under the gate that the Project exists, still has an approval and has no run going. This supersedes the second round's "records each failure as a failed run";
  - no fetch error carries the remote: operation, branch and exit status only, the fallback ref lookups included;
  - `failing` survives turning an automation off and on: the store keeps its state row, a disabled automation shows no last-fired time, and turning it on moves the schedule, not the flag;
  - `ensemblr automation enable <name>` reports the refresh's fetch error whenever `<name>` isn't in the list, whatever else the cache holds.
- **Supersedes:** the entry above on removal order and on a Project with nothing verified.
- **Why:** the round's findings sat at the edges of the second round's changes; the "approved but nothing verified" recovery wrote rows for a Project that could be gone, and writing nothing leaves it no rows to get wrong.
- **How to undo:** `automation/engine.rs`'s `recover`, `automation/store.rs`'s `disable`, `projects.rs`'s `remove` and `workspaces/create.rs`'s `finish`.
- **ADR:** 0250.

### 2026-12-20 · One worktree picker for All files and Changes, one `.context/` per Workspace
- **Decision:** the user's: All files and Changes share the panel's one worktree pick, and a child's `.context` is a link to the root's `.context/`. Chosen without the user: the picker is always an outlined, labelled button while a child is live; changing the pick resets the open folders; a child's file tree refreshes when a turn in the child ends or the root's `HEAD` moves, as its Changes does, and not on a hand edit; Go to File still searches the root, because its index covers the root's folder only; the link's target is absolute, because a Workspace with live children can't Move; `/.context` goes in the repository's `info/exclude`, shared by every worktree, and stays there after the last child ends; the daemon follows only the `.context` links it made itself, remembered at the cut and found again at start.
- **Why:** the user could see neither a child's files nor, without finding the icon-only picker, its changes. A child's scratch files sat in its own folder until it ended, so the Orchestrator couldn't read them at the path it named.
- **Known limits:** two children writing the same file name in `.context/` overwrite each other. Children cut before this change keep a real `.context/`, which still moves to the root's `.context/worktrees/<slug>/` when they end.
- **How to undo:** the app's `ui/review/worktree_picker.rs`, the `worktree` field on `ListDirectory`, `SubscribeFiles` and `ReadText` with the daemon's `Topic::ChildFiles`; the daemon's `workspaces/children/context_link.rs`, the trusted links in `context_files.rs`, and the child block in `ensemblr-policy`'s `brief.rs`.
- **ADR:** 0248, 0249.

### 2026-12-21 · Kaneo at parity with Linear: what the build decided (phases 29 and 30)
- **Decision:** chosen without the user, by the run's managers and builders. The seam is `TrackerAccounts` with `TrackerRegistry`; `IssueTracker` is a glossary _Avoid_ word. `TrackerIssue` keeps `project_name` (a Linear project is not the team that numbers issues), `container` replaces `team` and `owner` replaces `organization_name`, and the wire stays byte-identical. Control reads need the raw workflow state id and `truncated`, so the seam's read results carry them as daemon-internal wrappers (`ReadDepth::{Lookup,Detail}`) and the 17 contract methods stay.
- **Decision:** the user asked for neutral names when Linear and Kaneo share a type. Step 0 of phase 30 renamed `LinearScope`, `LinearProblem`, `LinearFilter` and `LinearAccountState` to `IssueScope`, `TrackerProblem`, `TrackerFilter` and `TrackerAccountState`. Kaneo's problems are variants of `TrackerProblem` (`SpecRefused` among them); there is no `KaneoProblem`, and `IntegrationsFailure::Tracker` carries `TrackerProblem`. `IssueMetadata` is neutral in Rust (`containers`, `StateChoice`, `NamedChoice`) and keeps Linear's wire bytes through serde renames, two of them no-ops kept so the protocol fingerprint doesn't move a second time. `IssueAccountId` aliases `TrackerAccountRef` and `ContainerId` is an opaque string.
- **Decision:** ADR 0255 amends ADR 0253: the shared account fields carry either tracker's id, Linear's scalar wire form stays frozen, and Kaneo selectors are tagged. The pre-extension wire is pinned by fixtures in `ensemblr-daemon/tests/fixtures/kaneo-wire/`, committed before the change. `EVENT_FORMAT` is 4 (an older daemon fails on a Kaneo Workspace event and cannot reopen the store), the store has migration 25 (after master's 24), and `PROTOCOL_VERSION` is 79 (master's 78 plus one: the Kaneo contracts, the extended `TrackerProblem`, `IssueDetail.labels`, the Setup problems `KaneoReconnect` and `KaneoSpecRefused` and `IssueDetail.due_date` are one step; the branch had climbed to 84 before the merge). Every addition defaults and is omitted when empty, so frozen Linear bytes hold.
- **Decision:** `KaneoConnect` carries a defaulted `kind` and `expires_at`, so importing a copied browser sign-in can't turn it into a non-expiring API key. A sign-in's cancel, timeout and denial keep the `PermissionDenied` failure code, each with its own notice; changing that contract needs its own wire decision.
- **Decision:** the user's instance is `kaneo.almostalways.dev`; `.com`, as first typed, doesn't resolve. The live check ran read-only against it and passed (19 of 19 required operations).
- **Decision:** `ensemblr-kaneo` uses `rustls-native-certs` (the system store), because ureq's platform verifier pulls `webpki-root-certs` (CDLA-Permissive-2.0), which `deny.toml` refuses. The spec check compares the HTTP method and literal path segments and ignores template parameter names, since Kaneo's pinned OpenAPI spells four parameters differently from phase 30's required list.
- **Decision:** the wire keeps the event name `LinearChanged` for cache invalidation of either tracker; the forge migration fixture pins its start at migration 20, so appending migrations doesn't change what it tests. A daemon restart starts a new full Kaneo sync against the durable cache, since sync cursors live in memory.
- **Decision:** with no repository claims, Kaneo's Backlog and Create from take every reachable project; an explicit claim narrows them. The Backlog's filter uses the cached column's final flag and the archived status, not the normalized state. Control tools keep `teamId` as the numbering-project field and require the organization on all six Kaneo tools; the timeline uses the generic Review icon; `getLinkedIssue` stays Linear-only.
- **Decision:** the Issues account filter reuses the house `segmented` control, and "remembered per Environment" is one layout slot for this machine's Environment. The Issues view has had no label filter since phase 29, so the label-filter clause of `p30-app.issues` acceptance line 1 was not built. The Setup wizard keeps Linear's Fluent step ids with the Trackers text, and the Setup scenes isolate the Kaneo check so it stays visible. Kaneo-only pickers hide the Linear project menu.
- **Decision:** `IssueDetail.due_date` was added for Kaneo, optional and omitted when `None`.
- **Known limits:** the code council ran two rounds. Round 2 found blockers that the fixer then fixed without a third review. Two nits stay: `owner.id` remains the organization fallback for injected in-memory account ports (removing it broke both Kaneo control seam tests), and the notices for sign-in cancel, timeout and denial share one failure code. The load-flaky `move_workspace` daemon test passes alone.
- **Known limits:** the host disk filled several times during the build. Old test binaries were deleted and local Time Machine snapshots thinned, builds ran lean (`CARGO_INCREMENTAL=0`, no debug info), and none started under 40 GB free. The user does the hands-on test of the real instance at pull request time.
- **How to undo:** `docs/adr/0255-*.md` says how each wire step rolls back; migration 25 and `EVENT_FORMAT` 4 refuse a rollback to a daemon that predates them. The Kaneo side is `ensemblr-kaneo`, `ensemblr-daemon/src/integrations/kaneo/` and the `kaneo` modules of the app.
- **ADR:** 0253, 0254, 0255.

### 2026-12-20 · A Concierge Task that steers a Session becomes its reply target (PS-425)

- **Decision:** chosen without the user: `send_follow_up` from a Concierge Task token records that Task for the target root when the message reaches the root's Harness, as a turn or a Steer, the last Task wins, and a steering brief is prefixed only when the last brief the Harness received named another Task, or none did. Only follow-ups to a Concierge root (depth 0, no parent) claim a tree, so a follow-up to a sub-agent, or to a peer or review a Session owns, is a plain message; reads and merges do not claim one. Session, terminal, Bridge and automation callers record nothing.
- **Why:** a Task steering an orchestrator it did not start never heard back; its replies went to the Bridge Task or a notification.
- **Known limits:** the map is in memory, so a restart drops it until the next follow-up. A queued message's claim is held in memory under its prompt id and committed when the queue delivers the row, and a removed or cleared row drops its claim. An edit that keeps the row's id keeps the claim, but a queued message the user edits in the app goes back to the composer, so it is the user's own message from then on and doesn't steer. So and a row that waits across a daemon restart goes out without a brief and commits nothing. A refused message changes nothing, and the actor finishes a steer whose caller has hung up. No lock spans a Harness start. `wait: true` reads the root's turn count after the send, so a turn that ends and another that starts before the read can make it wait for, and report, the later one. Concierge follow-ups to a Session now act in that Session's Workspace for its Permission mode and confirmation, resolved in dispatch only for callers with no Workspace of their own.
- **How to undo:** remove `claim`, `briefed` and `commit` from `bridge/started.rs`, the `claim` field of `Command::Send` and its use in the actor, and `send_agent`'s `claim`.
- **ADR:** 0256.

### 2026-12-21 · A Concierge Task resumes, re-steers and reviews the trees it reaches (PS-425)

- **Decision:** chosen without the user: a Concierge origin resumes a stopped root and reopens a closed root (depth 0 with no parent, so a Session's peer or review stays that Session's) but not a sub-agent; a Concierge follow-up that a root accepts starts the root's `message_concierge` lifetime count over by writing a reset marker row that the lifetime count ignores everything before (the per-minute cap still counts the last minute's rows); `start_review` adopts an open review with no recorded starter for the calling Task and gives a Task its own answer text.
- **Why:** a Task could not steer a root after a restart or `close_tab`, the ten-message budget never came back, and a review whose starter was lost locked the Task out.
- **Known limits:** the per-minute cap still counts the last minute's rows, so a session at three messages inside one minute waits that minute. A review a Task opens is still sent the Review action with no brief to report back. A Task and a root may steer each other without end; every Concierge follow-up restores the reply channel, and the per-minute cap alone bounds the loop, as a Task could already steer a root forever. A review a Task opens is recorded as the Session is opened, before its tab is visible, so another Task cannot adopt it half made; it has read no brief, so the Task's first follow-up briefs it. A review a Session opens records no Task.
- **How to undo:** `is_concierge_root` in `follow_up`, the `ledger::reset_lifetime` call in `bridge::commit`; the adopt branch, `reused_message` and `opened_message` in `spawn.rs`. A Task that starts a conversation or a review is recorded by `sessions::open` (`Opened::started_by`) before the tab is visible; `ledger::refund` matches a row's kind and key as well as its id.
- **ADR:** 0256.

### 2026-12-21 · A merged branch keeps its changes (phase 10)

- **Decision:** chosen without the user: once the Base branch holds all of `HEAD`, All changes, its totals and the commit list are measured from where the branch forked, not from the merge base, which is `HEAD` itself by then. The branch's pull or merge request says so: `HEAD` must be its head. GitLab names the fork (`diff_refs.base_sha`, kept as `PrSnapshot::base_commit`); without that it is the merge base with the first parent of the merge commit. A request whose commits changed has the stats worked out again.
- **Why:** a GitLab merge request merged with a merge commit or a fast-forward, and a GitHub pull request merged with a merge commit, emptied the Changes panel. A squash or a rebase never did, since those leave the branch's own commits out of the base.
- **Known limits:** a branch merged without a request still shows no changes, since git alone can't tell it from a branch that added nothing. A fast-forward needs the fork GitLab names, so one last read before this change shows its changes after the next refresh of the Checks panel, and a GitHub branch pushed onto its base by hand shows none.
- **How to undo:** `merged_base` in `apps/ensemblr/crates/ensemblr-daemon/src/stats.rs`, `fork_before_merge` in `git/read.rs`, and `WorkspaceGit::request`.

### 2026-12-21 · A stuck or undeclared automation recovers by itself

- **Decision:** chosen without the user: the `git checkout` that moves or fills the automation checkout gets five minutes, and another five when a stuck checkout is remade, with the Project's gate held meanwhile. A Project with an automation on that its verified settings don't declare is fetched again like one with no verified settings, which replaces that wording in the phase 31 entry.
- **Why:** a large clone needs more than the 30 seconds other git commands get, and a bad merge would otherwise stop the automation until someone noticed.
- **Known limits:** a checkout that had to be made again loses the untracked files earlier runs left in it.
- **How to undo:** `automation/checkout.rs`'s `MOVE_TIMEOUT` and `place`, and `automation/engine.rs`'s `needs_recovery`.
- **ADR:** 0260.

### 2026-12-21 · Dates and times follow the system, in numeric forms only

- **Decision:** chosen without the user: every date and time the UIs show comes from `ensemblr_ui::clock` in the system's short numeric form with no month names, chart axes included. The chart's *View data* table, its *Copy* and its SVG keep the spec's own text. A stamp shows its local day, not its UTC day. Month-step ticks of a chart stand on a day.
- **Why:** a month name would bring the system's language in beside the app's, and most of the app is numeric already.
- **Known limits:** Linux reads `LC_TIME` and no desktop clock setting. A region change shows at the first draw after a second on macOS (the formatter is reused for that long) and at the next start on Linux. A reset more than a day away still shows only a time.
- **How to undo:** the forms in `crates/ensemblr-ui/src/clock/dates.rs`, `Moment` in `crates/ensemblr-chart/src/ticks.rs` and `tick_text` in `crates/ensemblr-ui/src/markdown/rich/plot.rs`.
- **ADR:** 0261.

### 2026-12-22 · A New Workspace dialog can target a Machine with no clone

- **Decision:** chosen without the user: only a Machine the user picked stays picked when another repository is chosen; until then the dialog follows the repository's own clone. A clone that git or a forge CLI gave up on names the Machine and says to check it can reach the repository; any other failure says "Couldn't clone the Project." and the reason. The picker button cuts a long name at 180 px and its tooltip says it in full.
- **Why:** an unpicked default that cloned a repository to another Machine would do something nobody asked for, and the name pushed the reason off the row.
- **Known limits:** the clone's own log lines are dropped, as in the composer. Two apps cloning one repository to one Machine at once are not held apart; a clone that fails then reuses the Project with the same `origin`.
- **How to undo:** `listing_for` in `ensemblr-app/src/state/app/place.rs`, `picker-clone-failed` and `picker-clone-unreachable`, and `NAME_WIDTH` in `ensemblr-app/src/ui/environments/picker.rs`.
- **ADR:** 0263.

### 2026-12-25 · A view too large for a socket frame ends its subscription

- **Decision:** chosen without the user: both daemons explicitly end an oversized subscription instead of silently dropping its update. Other requests keep their connection. Both clients retire the update route and fail an opening response still waiting. Concierge limits the queued-message display to 1 MiB across all rows while retaining complete messages and exact Attachment paths for delivery.
- **Why:** silently losing an update leaves stale state on screen, and a refused Task subscription must not suppress a waiting Question's notification.
- **Known limits:** other state and Attachment paths can still exceed the 16 MiB frame limit. A socket path disappears when acceptance ends; the instance claim remains held through store shutdown.
- **How to undo:** the server adapter and local listener in `crates/ensemblr-socket/src/`, both protocols' `SubscriptionEnded`, and Concierge's `held_messages` projection.
- **ADR:** 0267.

### 2026-12-25 · A recorded change reaches every screen

- **Decision:** chosen without the user: one module records a Workspace's change and tells whoever shows what differs. Deleting a live Workspace made from an issue returns the issue to the Backlog. A promoted sub-agent reads as an Orchestrator at once, and a message sent while its Harness lets go waits for it. A Session with no Harness running shows its Workspace's Permission mode. The Backlog is recomputed by one task, so it can change a moment after the request that caused it is answered.
- **Why:** writers that told each screen by hand forgot some, and two at once could leave a screen behind the log until a restart.
- **Known limits:** the faults were found by reading the code, and only the deleted Workspace's issue was reproduced by a test. Clients can see a Workspace archived or restored one frame before its work state settles.
- **How to undo:** `ensemblr-daemon/src/workspaces/record.rs`, `sessions::follow` and `SessionFeed::follow`.
- **ADR:** 0265.

### 2026-12-25 · An update install cancels an automation run that hasn't started

- **Decision:** chosen without the user: a run that holds a slot and is still preparing its environment when an update install begins is cancelled, with the reason "an update is installing". Before, its process started anyway. It doesn't run again until the next interval or Run now.
- **Why:** a queued Workspace job already waits for an install, and a process started during one outlives the daemon that watches it.
- **Known limits:** if the install is then refused, that run stays cancelled.
- **How to undo:** `spawn_unless_cancelled` in `ensemblr-daemon/src/compute_queue/launch.rs`.
- **ADR:** 0268.

### 2026-12-26 · A repository's Issue links are picked in Settings and shared with the Fleet

- **Decision:** chosen without the user: a pick wins over `settings.toml` and is never merged with it, a Linear project can be linked as well as a team, and in a Fleet the pick is always shared, with no "Only on this Machine" mark. The pane shows **Use settings.toml** whenever both a pick and a list in the file exist, even when they name the same things.
- **Why:** the user asked to associate a Linear or Kaneo project with a repository, and wants every Machine to show the same issues. Telling equal lists apart needs every account's answer, so the button would come and go as they load.
- **Also decided without the user:** a pick made before the repository had an `origin` stays with that clone until **Share** or another change, and goes with the Project if that is removed first. Of two different Secret rows from before a first sync, one becomes the Fleet's and the other is marked "Only on this Machine"; both were marked before. A pick that can't be read is never replaced by another Machine's version, only by **Use settings.toml** on that Machine.
- **Known limits:** when two Machines changed a list while apart, one of the two lists is lost. An unlinked repository still takes every issue, also those another repository links. A Machine that leaves the Fleet right after an exchange broke off can forget an account or a row that no other member got.
- **How to undo:** the picks are one table, `issue_links`, read only by `ensemblr-daemon/src/integrations/links.rs`. Without a row, or with one that has no list, the file counts, as before.
- **ADR:** 0278.

### 2026-12-27 · A Machine a member turns away starts no automation

- **Decision:** chosen without the user: one handshake that one member doesn't admit holds the selected Machine, whatever the other members answer. A member that is silent or on another version doesn't. Every member goes on telling a removed Machine for 30 days.
- **Why:** a removed Machine that nobody told would run beside the newly selected one for good, and the members that admit it may not have heard of the removal.
- **Known limits:** a connection that something else closes during the handshake looks like a refusal, so a healthy Machine can stop until a handshake passes or the member is removed. A removed Machine that never slept notices at its next round, so it can fire for up to 10 minutes beside the new one. One that no refusing member can reach still runs.
- **How to undo:** `may_fire` in `ensemblr-core/src/fleet/automations.rs`, and the notes and the removed Machines still to be told in `ensemblr-daemon/src/fleet/`. Both are kept in `local_settings`, so the store needs no migration back.
- **ADR:** 0279.

### 2026-12-27 · A pickup's repository is approved, and a missing name is said

- **Decision:** chosen without the user:
  - A run that finds another repository than the approved one turns the pickup off. That includes a merged change of `git.forge` or `git.remote_origin` that changes the repository.
  - The ready marker is named as missing only when no searched tracker has it, and only after a search that found nothing.
  - A notice about a name stays until the next run, also after the name was corrected.
  - Another block's Workspace stops counting only when that block's marker differs. A renamed block whose report is gone is judged by the marker the block of the old name declares now, and keeps blocking when nothing tells its marker.
  - An overview whose lookup takes more than 3 s keeps what was read before.
- **Why:** agents can change a clone's remotes, and whoever writes the issues of the repository they name writes what an AFK Session is started on. The rest keeps a run cheap and errs on the side of not starting.
- **Known limits:** a changed remote counts only at the next run, and one changed and changed back between two runs goes unnoticed. A late row can show a repository that has changed since. Turning the pickup on checks again and refuses it.
- **How to undo:** the approved repository is its own table, so the store's `user_version` didn't move. The comparison is `turn_off_if_moved`, and the notices are in `ensemblr-daemon/src/automation/pickup/`.
- **ADR:** 0280.

### 2026-12-27 · One Session for all ready issues of a pickup

- **Decision:** the user asked for one triage Workspace for many issues. Chosen without the user:
  - A batch holds at most 20 issues.
  - The block waits for its Session before it starts another one, and the report calls a waiting issue over the limit.
  - `batch` is outside the approval, like `every` and `max_active`.
  - The Backlog goes on showing a batch's issues.
- **Why:** issues judged side by side need one Session. A batch of one at every interval would undo that.
- **Known limits:** a release rolled back past this one starts a Session for each issue that is still marked. A failed batch holds its issues until its Workspace is archived.
- **How to undo:** without the key every pickup works as before. The list is an optional field of the `Created` event, so the store needs no migration back.
- **ADR:** 0281.

### 2026-12-27 · Both apps ask once for a star

- **Decision:** the user asked for a dialog in the middle of the window, dismissed for good, that a release can reset, and never before the second launch. Chosen without the user:
  - Concierge asks too, with its own answer, so a user of both apps is asked twice.
  - A click outside the dialog and Esc count as **No thanks**.
  - Raising the round asks those who starred as well.
  - A launch that showed the wizard, or Concierge's Setup screen, never asks, even if it wasn't the first.
- **Why:** both apps are in the repository, and an app can't tell who starred it without asking GitHub.
- **Known limits:** Concierge wrote no layout file until something changed, so a user who never changed anything is asked one launch later.
- **How to undo:** the calls to `invite_to_star` in each app's `ui/main_window/`. The kept round is one optional field of each layout file.
- **ADR:** 0286.

### 2026-12-27 · The panel opens on Agents, and an automatic chat tab gives way

- **Decision:** the user asked for Agents as the default tab (PS-436), an empty folder that says so (PS-435) and no leftover "New chat" tab (PS-437). Chosen without the user:
  - An open diff, or a preview of a Workspace file, fetches GitHub's review threads whatever tab the panel is on. They used to come with the old default, Changes.
  - The draft tab Ensemblr opens itself, also after the last tab is closed, is replaced by an arriving root Session until the user acts in it. Acting means typing, even if the text is cleared again, dictating, sending, attaching, changing the model, thinking level, Plan Mode, AFK or a linked directory, even if undone, or opening the Attach Files, Attach Folder or Link Directory picker, even if cancelled. Changing the Workspace's Permission mode doesn't count. Until then it is replaced only while it holds nothing: no text, attachment, model, mode, linked directory or worktree. A tab opened with New chat stays, also when a Workspace's issue prompt arrives.
  - A sub-agent's Session alone doesn't replace it.
- **Why:** nobody asked for the automatic tab, and a tab with anything in it is the user's.
- **Known limits:** which draft tab is automatic is app state, so it isn't kept across a restart, as draft tabs aren't.
- **How to undo:** `ChatTabs::replace_auto_drafts`, called where Sessions fold into the app's state, and `#[default]` on `PanelTab`.

### 2026-12-28 · A pickup's issues are chips in its first message

- **Decision:** the user asked for issue chips in place of the plain links, as a `#` pick makes. Chosen without the user:
  - The issues are no longer attached above the message as well.
  - A slash command gets an issue or a pull request as its URL, and the `<attached_link>` after it, also when the user picked it with `#`.
- **Why:** a command that reads `$1` can't use a tag with spaces in it.
- **Known limits:** messages recorded before this change keep their links.
- **How to undo:** `first_message` in the daemon's `automation/pickup/pass.rs`, and `argument` in `sessions/opening.rs`.
- **ADR:** 0288.

### 2026-12-28 · A pickup's Workspace gets a name of its own

- **Decision:** the user asked for a unique branch name for each `explore` Workspace, and for a proper name in place of the ticket on an `implement` one. Chosen without the user:
  - What makes a batch's name unique is the composer its folder is named after.
  - The agent of `implement` picks the name once it has taken the issue, and leaves the issue's key out.
  - `explore` keeps the name it was given, also for a single issue.
  - An automatic name of any Workspace avoids the branches of archived ones, deleted or not. A Workspace named like an archived one gets a number more often.
- **Why:** the folder's name is unique already, archived Workspaces included. An archived Workspace needs its branch name back for a restore. The agent has read the issue and can name the work without copying its title.
- **Known limits:** the key shows until the agent has named the Workspace.
- **How to undo:** `naming::beside`, called in `create_for_pickup`, the recorded branches in `workspaces::taken`, and the paragraph "Then name the Workspace" in the factory's `maintain` skill.
- **ADR:** 0290.

### 2026-12-28 · Dictation with Cohere Transcribe beside Whisper

- **Decision:** the user asked for both speech models, with Cohere Transcribe 2 Nano as the default. Chosen without the user:
  - Cohere writes in the clean style, without "um", "uh" and false starts.
  - There's no language setting, because Cohere detects the language itself.
  - A dictation keeps the model it started with, also while it waits for that model to download. A change takes effect at the next one.
  - Ensemblr's setting is `app.dictation.speechModel`. `app.dictation.model` stays retired, since files from Ensemblr 0.2 hold other values there.
  - Concierge's choice is a row in **Settings › General**.
- **Why:** one choice of model is the only thing a user has to decide, and a recording must not move to a model that may not be on disk.
- **Known limits:** Cohere doesn't cover Russian, and neither does the English-only Whisper.
- **How to undo:** `run_options` in `ensemblr-dictation` for the style and language, the `model` field of each app's `DictationModel`, and `DictationSpeechModel` in `ensemblr-core`'s config.
- **ADR:** 0289.

### 2026-12-28 · The right panel's tools float over its content (PS-438)

- **Decision:** the issue asked for floating tools and stretched tabs up to 560 px. Chosen without the user:
  - The tools share one raised surface, rather than one each.
  - The content starts below them and scrolls under them.
  - The dock is a tab group of its own, so Tab still reaches it after the panel's content.
- **Decided by the user:** the floating surface's look, and the source chip and worktree picker without an outline on it.
- **Known limits:** the user guide's pictures of the right panel still show the tools in the tab strip.
- **How to undo:** `strip::layout` in `model/review/strip.rs` decides where the tools go, and `parts::floating_tools` draws them.
- **ADR:** 0291.

### 2026-12-28 · Plan Mode waits for a connected plan tool (PS-415)

- **Decision:** chosen while the user was away:
  - A Session with no process has unknown tool status. Its mode can be selected before launch; the actor checks the live process before delivering its first planning message.
  - The Harness's existing MCP status is asked at each planning boundary, every 100 ms, for at most ten seconds in total. A server that is pending or not listed yet is asked for again. Failed, disabled, needs-auth and unknown states refuse at once; a listed Codex server with no state counts as pending.
  - Pi is ready when this process's launch gave it the staged extension and the Session's tools file and both are still there, since it reports no MCP connection. The file isn't read.
  - The actor keeps its command order: Stop waits behind an unanswered check, then follows its usual path.
  - A refused first planning message goes into the held queue and the Session becomes idle; a refused queued one stays there, held. The refusal says whether the queue holds the message. A later message that was never queued stays with the app as a failed prompt.
  - Resume asks for the tool before it lets the queue go. A refused drain leaves one notice in the timeline.
- **Why:** waiting for a connection is different from retrying a failed one, and a user's message must survive a refusal.
- **Known limits:** a server can disconnect after a successful check; Plan Mode still restricts writes and the next planning request checks again. The check can add ten seconds to Stop. Claude Code and Codex were each run live once; live Pi and Linux were not.
- **How to undo:** `control::launch::plan_tool_connected`, `pi_wired` and `connected_within`, `sessions/actor/planning.rs`, and the check in `sessions::followup::resume`.
- **ADR:** 0294, amending 0223.

### 2026-12-28 · Queued-message edits and input waiting in the Dock (PS-415)

- **Decision:** chosen while the user was away:
  - Each click on Edit is a take with an id of its own. The daemon answers who has the message, and the app asks again under the same id after a reconnect. Which take got each message is kept in memory for as long as the daemon runs; of the messages themselves, only a Session's latest 32 are. A winner that asks again after that gets "unknown" and uses its own copy.
  - A take on a closed Session is refused only while the queue still has the message, so the app drops its copy on that refusal, as on `TurnRunning`.
  - A long sentence in the composer's strip wraps beside its buttons rather than pushing them onto lines of their own.
  - When the daemon doesn't know, the app's copy goes to the composer, even if another window may have the text too.
  - A second click on Edit while the first waits for its answer does nothing.
  - A line submitted while a foreground job owns the terminal is held for as long as the job runs. Its five seconds start when the shell is first seen back, by the query or the poller. A line submitted to the shell keeps five seconds from submission.
- **Why:** prompt ownership belongs to the daemon, and what it already knows is enough. A retry after a lost answer must not give two windows the same message.
- **Known limits:** a daemon restart forgets the takes, and quitting the app drops a message still on its way back. Edit on a failed prompt doesn't ask the daemon, so its text can be in two drafts. The terminal's wait ends five seconds after the shell is back, or after submission for shell input.
- **How to undo:** `sessions::takes` in the daemon, `model::chat::take`, `state::chat::takes` and `problem` in `ui/chat/composer/parts.rs` in the app, and `Terminal::has_foreground_job`, `Inner::foreground` and `Inner::foreground_loop`.
- **ADR:** 0294 for the takes, none for the terminal.

### 2026-12-28 · A lost reply, and a message sent twice (PS-415)

- **Decision:** chosen while the user was away:
  - A lost reply to a written Steer is `Unanswered`: the message is kept and never resent. Other lost replies end as an exit.
  - A Send under a prompt id the daemon knows delivers nothing: a recorded one is answered as started, a queued one as queued whatever the follow-up setting asked for, and one that an edit took is refused with `queued_message_taken`.
  - Rows doubled by an older release show as one, the first, and go together. They aren't cleaned up at startup.
- **Why:** a message that may have reached the agent must not be sent twice, and every sender gets the same rule from the daemon.
- **Known limits:** a daemon restart forgets the takes. Retry after another window removed the message sends it.
- **How to undo:** `SessionError::after_write`, `Actor::sent_before` in the daemon's `sessions/actor/prompts.rs`, `sessions/takes.rs`, and `read`, `insert` and `row` in `sessions/followup.rs`.
- **ADR:** 0294.

### 2026-12-28 · A failed update check keeps recovery possible (PS-415)

- **Decision:** chosen while the user was away:
  - The update's record is kept on a read failure that doesn't prove the backup missing, permission failures included.
  - A recovery failure before the exchange isn't fatal: the daemon serves and tries again on a later start. An unwritable probation record is the exception and stops startup.
  - The exchange itself marks the failures that happen after it, so startup never infers an exchange from an unreadable candidate.
  - Once the original verifies at the install path again it is relaunched, after a failed exec too, even if writing the history or clearing the record fails.
- **Why:** an unreadable copy has not been shown to be invalid, a bookkeeping failure must not keep both apps down, and an unrecorded attempt could not trigger a rollback after a crash in the same boot.
- **Known limits:** a permanent permission problem has to be fixed before recovery finishes. The permission-based test fixtures skip when run as root. No live update was performed. A second exec can still fail for an independent reason.
- **How to undo:** `recover_failed_candidate` and `rollback_or_relaunch` in `crates/ensemblr-update/src/daemon/startup.rs`, and `can_relaunch_after` in `crates/ensemblr-update/src/install.rs`.
- **ADR:** 0293, amending 0220.

### 2026-12-28 · Every Pi store lock is isolated the same way on Linux (PS-415)

- **Decision:** the existing auth, settings and trust lock entries are left out of Linux's private parent tmpfs; Seatbelt's writable-by-name policy stays.
- **Why:** all three use the same helper and lock directories, and could become bind mount points nothing can remove.
- **Known limits:** locks inside the Linux sandbox don't coordinate with Pi processes outside it.
- **How to undo:** `Builder::room` in `crates/ensemblr-sandbox/src/reach/harnesses.rs`.
- **ADR:** 0089 stays in force.

### 2026-12-28 · Test-only language changes get no captures (PS-415)

- **Decision:** the localized sign-in tests were run and no scene was captured. A source scan now fails a test that sets the language without the shared guard.
- **Why:** only tests gained serial guards. No rendered code or catalogue changed.
- **Known limits:** no fresh visual verdict for the unchanged screens. The scan reads attributed tests and direct qualified calls, not generated code or macro aliases.
- **How to undo:** delete `crates/ensemblr-ui/src/source_scan/tests/language.rs`, and capture the sign-in scenes.
- **ADR:** none.

### 2026-12-28 · What goes with the cutover (PS-439)

- **Decision:** chosen while the user was away:
  - `exec_legacy_cli` went, although 0.3.0 and 0.3.1 shipped the CLI at the path it served. The release notes say what to repoint.
  - The Harness session discovery went too: `transcripts_by_cwd`, `rollouts_by_cwd`, `sessions_by_cwd` and their bounds had no other caller.
  - Four readers beyond the issue's list went (question pairing without a request id, English state labels in the layout file, the `--appimage-extract-and-run` Linear script, the queued-prompt ids), since no release tag wrote their old form.
  - The adopted-root record is read for its `root` alone.
  - The release's signature check keeps 0.2.6's rule text under a 0.3 name, since `codesign` derives the same requirement for the installed 0.3 app.
  - `.worktreeinclude`, the SSH fallback to `MacOS/ensemblr` and the protection of the 0.2 installer folder stay.
  - `PROTOCOL_VERSION` stays 97 with a new fingerprint, as no release has shipped 97.
  - The Linux guides no longer send anyone to 0.2.6, and the release notes tell 0.2 users on macOS 13 or an old glibc to turn off automatic updates.
- **Why:** the issue asks for the cutover and its old forms to go; what stays still has a reader or protects a user's files.
- **Known limits:** pre-release development data in the old forms is no longer read.
- **How to undo:** revert the `cutover-removal` commits.
- **ADR:** 0295, which also amends 0226.

### 2026-12-28 · The live Pi tests' default model (PS-401)

- **Decision:** the default, `openai-codex/gpt-6-luna`, is written once, in `ensemblr_pi::live_test_model`. Chosen without the user:
  - An empty `*_LIVE_PI_MODEL` counts as unset, since `.env.example` lists the variables empty.
  - `ensemblr-sandbox` takes `ensemblr-pi` as a dev-dependency for it, and its live test now always sends its prompt.
  - The daemon's live test allows the control confirmations a write turn raises, as a user would.
  - The refused-question test names the `AskUserQuestion` tool, because Pi's model also has `ensemblr_ask_user_question`.
- **Why:** both apps' tests share one default, with or without `just`.
- **Known limits:** the confirmation answering is compiled, not run live. `just test-live-pi` wasn't run.
- **How to undo:** revert the two `test(pi)` commits.
- **ADR:** none.

### 2026-12-28 · What a fling updates (PS-399)

- **Decision:** the timeline notes its rows in view without an entity update, and the prompt rail redraws only when its marked prompt or its size changes. Chosen without the user:
  - The rows in view live in a `RefCell` on `SessionTimeline`.
  - Concierge's transcript is left as it is: with motion reduced, a scroller that never notifies gave the same counts as gpui-component's `MessageScroller`.
  - The fling is measured in a test window with gpui-fast's layer counts, since `just bench` needs Linux and a visible window.
- **Why:** an update on every frame of a fling made the drawn rows paint again.
- **Known limits:** `app_fling_frame_p99` is unmeasured. With motion on, Concierge's counts in a test window differ from run to run.
- **How to undo:** revert the `fix(ensemblr)` commit.
- **ADR:** none.

### 2026-12-28 · A thread's menu and the palette name the forge (PS-468)

- **Decision:** chosen without the user: **Open on the forge** reads Open on GitHub or Open on GitLab in a thread's menu, which takes the pull request's forge, and in the command palette, which takes the selected Workspace's Project. The menu bar and the shortcuts list keep **Open on Forge**.
- **Why:** both are built when they open, so the neutral label of the entry above isn't needed there.
- **How to undo:** revert the `fix` commit for PS-468.
- **ADR:** none.

### 2026-12-28 · Seventeen tickets in one pull request (PS-489, 496 to 506, 508 to 512)

- **Decision:** chosen without the user, and worth a review:
  - A turn the user started by typing in Ensemblr also tells the Concierge Task how it ended. An outcome is lost if Concierge is away or Ensemblr stops before Concierge takes it.
  - A turn that was told as waiting is still told how it ended, unless it ends with a plan that waits for review.
  - The Permission mode decides about every command a skill runs while loading, a skill the user typed included, because Claude Code reports an agent's `/skill` as the user's.
  - Factory triage closes an issue only when no work remains, with evidence from the Base branch. Commenting first stays an instruction of the skill; the daemon doesn't remember it.
  - After a Move, setup stays pending until its outcome is saved. An interrupted attempt runs again at the next daemon start or Commit, however often it is interrupted. A settled attempt runs no more for that Move; opening the Workspace can retry a failed setup. A script can repeat effects it made before its outcome was saved.
  - Copying files and removing the old archive after a Move are best effort: a failure is logged and setup still starts.
  - Stopping a Concierge Task interrupts the Harness at once and releases the Ensemblr token without waiting, so a card can stay up for a moment. Ensemblr checks the token before it takes an Allow.
  - The Task's sidebar row shows no bell while Ensemblr asks; only the line above the message field says so.
- **Why:** each ends the fault where it starts with the smallest interface, and nobody was there to ask.
- **Known limits:** no live run with both apps together, no live tracker write, and no run of Pi or on Linux for the Bridge changes.
- **How to undo:** revert the ticket's commits.
- **ADR:** 0301 to 0312.

### 2026-12-29 · The last fixes to the seventeen-ticket pull request

- **Decision:** chosen without the user:
  - The approval card for an agent's Merge Back keeps a short title and says in its body that ignored files are deleted. On this card the body replaces the general reason.
  - `~/.claude`, and `~/.codex` unless `CODEX_HOME` moved Codex's home, count as homes the Task writes, so a link at either leaves the startup places in them read-only (Concierge, ADR 0301).
  - A custom Kaneo column whose slug has the word `triage` between dashes is triage (ADR 0254, amended by 0308). As with Linear's triage, its issues are in neither the Backlog's unstarted list nor the started list.
  - A Concierge Task is told that a turn waits for the user even after the root's tree wrote to it in that turn, and a plan that waits for review counts as waiting (ADR 0306).
  - Texts name the CLI's merge command `ensemblr pr merge`.
- **Why:** each ends the fault where it starts, and nobody was there to ask.
- **Known limits:** a `~/.config` that is itself a link still loses the startup guard.
- **How to undo:** revert the `fix` commit for the item.
- **ADR:** 0254, 0301, 0306, 0308.

### 2026-12-29 · The right panel's tools on one island

- **Decided by the user:** one island of the same width on every tab, whose controls follow the tab, and its look from the rendered screens.
- **Decision:** chosen without the user:
  - The island is for the floating tools only. On a wide panel they still go to the end of the tab strip (ADR 0291); the user was asked and hasn't said.
  - The island stays on Checks before the forge answers and on no forge, so its content doesn't move.
  - A commit's subject and the line totals give way to the worktree picker.
- **Why:** the user approved the screens, which show each of these.
- **How to undo:** `parts::floating_tools` draws the island, and each tab's `tools` fills it.
- **ADR:** 0313.

### 2026-12-29 · GitHub and GitLab issues in the Issues view (PS-514)

- **Decided by the user:** the same editing as Linear issues have, and open issues only, with closed ones found through search.
- **Decision:** chosen without the user:
  - A picture is a `BlobPlace::ForgeAsset`, with no `ForgeIssueAsset` request, since blob requests already carry bytes from any daemon.
  - The list's answer names its repositories, because its sources can't name an empty repository. `IntegrationsFailure::ForgeIssue` is in the contract so later steps didn't each change the protocol.
  - GitHub Enterprise repositories are left out of the view, and the daemon asks github.com alone.
  - A list holds at most 8,000 rows in all, on top of 100 a repository. A repository with exactly 100 open issues also says it has more.
  - The assignee menu holds a repository's first 100 people, plus the viewer and the assignees. Comments stop at 500.
  - A tick or a text that already holds counts as saved and writes nothing, so a save can be repeated after a lost answer.
  - Signed out or a missing CLI drops that host's rows. Any other failure keeps the last rows.
  - After review: each list answer carries a revision, and a follow-up that names it is answered when the lists change or after half a minute with `unchanged`. A search has one deadline of 15 seconds for all its sources. An edit names who was signed in when the issue was opened, and is refused if someone else is signed in now.
  - The daemon's budget on a GitLab host is 75 requests a minute instead of 120, and the view's calls count against it (PS-513). gitlab.com's Free plan allows 100. The remaining 25 are a guess at what full refreshes and the user's own `glab` need.
- **Why:** each keeps the build inside the approved plan without another protocol change or an unbounded list.
- **Known limits:** every write ran against fakes only, and so did private repositories and pictures, signed-out, rate limit and SSO output, renames and self-managed GitLab. A rename is known only from what a forge answered since the daemon started. GitHub's search lags and silently skips unreadable repositories. Two saves in the same moment can still overwrite each other. A GitLab description line such as `/close` is expected to run as a quick action.
- **How to undo:** the view's requests are new, so reverting the phase removes them. `EVENT_FORMAT` and `user_version` didn't change.
- **ADR:** 0314.

### 2026-12-29 · The Automations pages (PS-515)

- **Decided by the user:** a page for each repository and one under You, Issue links edited only under Issues, "Set up the factory" with its message typed in and unsent, and nothing that turns on by itself.
- **Decision:** chosen without the user:
  - A row has one visible button: the fix for what stands in its way, or Run now. Runs, Edit and Remove are in its **⋯** menu.
  - A cause that stops the whole page is explained once, under Runs on, with its button. The rows repeat it in a few words and don't repeat the button.
  - Add and Edit start with New Workspace selected, except for a block that already waits in a Workspace. Remove writes to the Workspace whose file the page shows, or makes one when none is live.
  - An edit counts against the merged block as it was when the dialog opened. If that changed meanwhile, nothing is saved.
  - A command can't be turned into a pickup in place, or the other way round. It takes a new block.
  - The command field takes several lines, so Enter adds a line and doesn't save.
  - "Set up the factory" leaves the Add menu once a pickup's prompt starts with `/factory:`.
  - The picker for a repository's clone shows on this page only when a Machine outside the Fleet has one, since the Fleet's Machines are chosen under Runs on.
  - The daemon reads the automations again after a merge made in Ensemblr, when the base's fetched tip moves, whoever fetched it, and when a Workspace starts to be watched, with no automation on too. It reads each tip once and doesn't ask the remote for it.
  - A Project that declares no automation gets no automation checkout. After the update, each Project with a live Workspace is read once in the background.
  - A Machine that can't be reached is shown in plain text, not as a warning, since it may still be running.
  - When `gh` or `glab` is missing on another Machine, the row says so and has no button, because installing works on this computer only.
  - Concierge has no automations pages. Its Settings list of pages scrolls to the one shown, as Ensemblr's does.
- **Why:** the user asked for fewer words and controls, with the fix beside the problem. An edit that lands on something the user didn't see would change what they approve.
- **Known limits:** the page reads one Workspace's file at a time, so an unmerged block in another Workspace has no row. A merge made outside Ensemblr shows once somebody fetches the base, or at the next run or visit to the page. When every live Workspace has another base than the Project's, that fetch goes unseen until the next Workspace.
- **How to undo:** the page is `ui/settings/repo/automations` in `ensemblr-app`, and none of these choices is stored. The refresh is in the daemon's `automation/fetch.rs`.
- **ADR:** 0315.

### 2026-12-29 · Choosing a repository's Machine (PS-516)

- **Decided by the user:** a default Machine and a choice for one repository, pickups and commands together, and repositories that can take the same issue on one Machine.
- **Decision:** chosen without the user:
  - With no default chosen, a Machine picked on the page of a repository that uses the default becomes the default for all of them.
  - A repository whose own Machine left the Fleet stays stopped, and a Machine picked on its page is for that repository alone. The page, **Except** and the dialog that moves the default say so.
  - A repository can be pinned to the Machine that is the default now. It then stays there when the default moves.
  - A Machine without the repository can be chosen. Nothing runs there until a Workspace is made on it.
  - A refused choice offers to run both repositories on the chosen Machine. Each then has a choice of its own and no longer follows the default.
  - While a repository is held because of shared issues, its scheduled commands wait too.
  - A Workspace whose agent never started because the daemon stopped gives its issue back, as long as it holds no Session, a user's included. A start interrupted before this release keeps holding its issue until the Workspace is archived.
- **Why:** "No Machine is chosen, so nothing runs" is about every repository, so the pick that ends it is too. Two pinned repositories that share issues can't move one at a time.
- **Known limits:** those in ADR 0316. When another choice was made after the dialog was read, the daemon refuses this one. Switches the dialog turned by then stay turned, and it names them.
- **How to undo:** the choices are in `model/automation_machines` and `ui/fleet/choose_machine` in `ensemblr-app`, the last one in the daemon's `automation/pickup/taken.rs`.
- **ADR:** 0316, which has the rules that keep two Machines apart.

### 2026-12-29 · Every repository's automations, notices and marks (PS-517)

- **Decision:** chosen without the user:
  - A repository on You → Automations has two lines in place of the issue's four columns. The Fleet's clones of one `origin` share an entry, except that two clones on one Machine are two. A Machine outside the Fleet has an entry of its own.
  - The runs dialog reads every kept run when it opens and has no "show more".
  - The five minutes before "can't run" count from the first cause, also when another takes its place.
  - The automations a repository already has when it is first read are taken in silently, so one merged before that is never announced as ready.
  - A cause of the Machine is said once for the Machine, one of the repository once for each repository, and one of the automation's own for each automation. ADR 0317 lists them. While an automation that was told of a cause still can't run for it, another one it was said for stays quiet.
  - A failed fetch is said once a second run in a row failed to fetch, once for the repository. The page and the overview say it at once. Waiting for another Machine to stop causes no notice.
  - Automations of one repository that start to fail in the same look are one notice.
  - The one-time notice after the update to one Machine for each Fleet is gone, since "can't run" says that no Machine is chosen.
  - A hold that needs the user, such as shared issues or a clone that can't be read, counts as "can't run".
  - With desktop notifications off and the window in the background, a notice is dropped and isn't shown later.
  - Notices follow the setting for agent notifications. On macOS they name no automation and no repository.
  - The Board's "Started by pickups" hides tracker issues. The filter shows once a pickup has made a Workspace.
  - An issue that a batch holds can't be dragged on the Board, and no second Workspace can be made from it. Selecting it opens the Workspace that has it. While that Machine is away, it only selects the card. The Issues view shows **Open Workspace** for such an issue, or names the Workspace while its Machine is away. GitHub and GitLab issues are compared by the forge's id where both sides have it.
  - A Workspace made before this change gets its mark from its first Session.
- **Why:** the issue asked for one notice for each change, and for marks that lead to the work.
- **Known limits:** the issue pickers don't say that a batch holds an issue; creating a Workspace from it is refused. An older Workspace without a Session, or one that was moved to another Project, has no mark.
- **How to undo:** the notices are `model/automations/notices.rs`, the overview `model/automations/overview.rs` and the Board's part `model/board.rs`, all in `ensemblr-app`.
- **ADR:** 0317.

### 2026-12-29 · AFK's list on queued and typed commands (PS-518)

- **Decision:** chosen without the user:
  - The two handlers judge the command, beside their check for a Harness launch, and not `policy::decide`. A line typed in pieces is whole only in the terminal handler.
  - The refusal is the shell's sentence plus "Nothing was queued." or "Nothing was typed.", with the code `denied-permission`, as AFK's other control refusals have.
  - Shell code run through context-mode's `ctx_execute` and `ctx_batch` gets AFK's list too. The gate already read it for Harness launches and the compute queue.
  - Every check on a typed line now reads it as the shell does: a backslash before a return continues the line, and Ctrl+C or Ctrl+U drops what came before it. A command typed after a Ctrl+C passed all four checks before.
- **Why:** AFK promises that nothing is merged while the user is away, whichever way an agent runs the command.
- **Known limits:** the list still reads text only. A script file that calls `gh` and a run script the agent wrote aren't caught, and neither is a line edited with the arrow keys.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** none new. It applies 0197's list where 0235 already checks for a Harness launch.

### 2026-12-30 · The install script and the short README

- **Decision:** chosen without the user:
  - The script installs Concierge too, with `concierge` as its argument, since both apps ship the same way. Concierge has no headless installation.
  - It is served from `master` through `raw.githubusercontent.com`. A shorter address on `www.ensemblr.dev` would need a redirect there.
  - `--headless` turns on lingering when the system lets it without a password. It doesn't turn on the unencrypted file store for secrets, which stays the user's choice; it prints the command.
  - The app and the headless copy don't install over each other. The script names `--uninstall`, which keeps the data.
  - The README keeps the header, one line for each app and the install commands. The feature lists moved to the guides, and building from source, the layout and the rules for a change to `CONTRIBUTING.md`. The table of download links went, so a release no longer edits the README.
- **Why:** the user asked for a README as simple as possible and a script for generic Linux, with the app or without it.
- **Known limits:** x86-64 and glibc 2.39 or later only, as the AppImages. The script checks `SHA256SUMS`, not the minisign signature, which the updater checks from the first update on.
- **How to undo:** revert the change; `install.sh --uninstall` removes an installation.
- **ADR:** 0318.

### 2026-12-30 · A file chip's menu in the chat (PS-523)

- **Decision:** chosen without the user:
  - A right click on a file's chip, in an answer or a prompt, opens All files' menu, from the same builder. It has no Open Diff: a left click on an answer's chip already opens the diff of a changed file.
  - A sub-agent's chat has no composer, so its chips have no Attach to Chat.
  - The menu opens under its chip, left-aligned with it, as a chat tab's does, and not at the pointer. The user asked for it to be clear which chip a menu belongs to, and at the pointer it covered half of the chip. With no room below, near the bottom of a sub-agent's chat say, it opens above the chip. The wheel doesn't scroll the transcript under it, as it doesn't under the text's own menu, and a key or a command that moves the transcript closes it. An answer still being written can carry the chip up while the menu stays where it opened, as the text's menu does: a menu that moved with the lines would put another row under the pointer. A menu that opened above its chip covers it for a few lines then.
  - Attach to Chat takes a file outside the worktree by its path on the Machine that holds the Workspace. The app never reads or uploads it from its own disk, where another file may have the same path.
  - The first prompt of a new chat shows before its Session exists. Its timeline now knows the draft tab's Workspace, so its chips have the menu, and a left click on them, which did nothing until then, opens the file too.
  - A stored issue document (`AttachmentKind::Issue`) is a file and gets the menu. An issue's link, a pull or merge request, a Session and a terminal keep the text's menu.
- **Why:** the user asked for All files' menu on the chips.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** none.

## Muse Code, the fourth Harness (2026-12-31)

- **Goals are set, never edited.** The design said `goal/edit`; a fake-model probe showed it leaves paused work paused. The driver always sends `goal/set`, which replaces the goal and wakes it.
- **An old goal after a resume** is looked for at most eight view pages back (1,000 events each, 5 seconds a request), in the background. A live goal event wins. A history longer than that shows no goal until Muse reports one.
- **Start-up proof.** `hook/list` doesn't show our command-line hook, so the check is two harmless commands on a throwaway session instead of the list.
- **Too old is its own state** (`Readiness::TooOld`): a Muse older than 1.5.5 reads "Too old" and offers the install fix, not "Works".
- **Read-only tools.** `app.providers.museReadOnlyTools` is a new setting, like Claude Code's.
- **No Muse model is marked frontier.**
- **Mark.** Meta's symbol from Lobe Icons, in the text colour rather than blue: at 16 px it is as recognisable, and blue put a second blue beside Codex's.
- **Setup line shortened** to "Turn it off in Settings, …", so no word stands alone on a line. The longer form of the design did.
- **How to undo:** each is one change in the driver, the settings spec or the catalogues; nothing is stored beyond the new setting.
- **ADR:** 0324.

## An old Codex is too old to run (2027-01-01, PS-528)

- **Decision:** chosen without the user:
  - Ensemblr changes with Concierge. The issue says Ensemblr did this for every Harness already, but its daemon checked Muse Code only.
  - Claude Code and Pi keep "Works · untested version", since a Session starts on an old one of those.
  - A Codex from Homebrew whose version can't be read keeps OpenAI's installer first. `brew install` leaves a cask that is current as it is, so it wouldn't repair one.
  - A Codex from npm gets OpenAI's installer, as a Muse Code from anywhere but Homebrew gets Meta's. Where npm's directory comes first on the `PATH`, as nvm's does, the old Codex is still the one found, so both guides name npm's command.
  - Concierge's second button for a Codex from Homebrew is a text of its own, "Use OpenAI's installer", because French writes the name after "de" differently from Meta's.
  - Concierge's Diagnostics no longer says "Sign in below" about a Codex or Muse Code that is signed out and too old. The button below it is Update.
- **Why:** the Codex driver both apps share refuses the old version, so calling it ready only moved the failure to the first message.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** 0325.

## Models listed again while the daemon runs (2027-01-01, PS-533)

- **Decision:** the user asked, during the work, for the other Harnesses' models to be checked from time to time too. Chosen without the user:
  - Every four hours, the age at which Concierge replaces its warm spare. In Concierge that spare lists Claude Code's models, so its timer lists Codex's and Muse Code's, and Claude Code's only when no spare runs.
  - Pi isn't on the timer. Its files say when to list.
  - `models-store.json` is watched besides `auth.json` and `models.json`, because Pi fetches some providers' models after the sign-in and keeps them there.
  - Picking a model a running Pi doesn't know has that Pi read its models again, in both apps. The pick isn't refused, and the chat keeps its process.
  - A model menu that is open while the list changes keeps its rows until it is opened again, so nothing moves under the pointer.
  - A listing that finds a Harness signed out or gone updates its state. One that fails or takes too long leaves it as it was.
- **Why:** a new provider in Pi needed a daemon restart in both apps, and so did a new model of any other Harness.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** 0327.

## A running command moves to the background (2027-01-01, PS-534)

- **Decision:** the issue's triage set the control, the time in the working row and the playbook text. Chosen without the user while building:
  - The button sits on the command's own line, not on the working row, so each of several running commands has one.
  - It shows once Claude Code reports the command in the foreground, two or three seconds after it starts, so a quick command never flashes it.
  - The daemon lists those calls for the app (`foreground_calls`). The app doesn't work them out from its timeline.
  - The capability starts at Claude Code 2.1.358. Earlier versions may take the request too, but nothing here proves it.
  - A press that finds no match says nothing. Only a refusal shows a toast.
  - A call that waited for an approval counts from when it was made, as the duration on its line always has.
- **Why:** the user's only way past a command that held the turn was Stop.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** 0329.

## A finished background task's row opens (2027-01-01, PS-535)

- **Decision:** the issue asked for more than one line about a finished background task, on every Harness. Chosen without the user:
  - The timeline entry keeps the command, the exit code, the run time and the last 8 KiB of output, with the Workspace's secrets masked. ADR 0210 kept no output.
  - The daemon waits up to 5 seconds for Claude Code's last output before it records the end. An end without an answer is recorded without output.
  - A closed row doesn't show the Harness's report, except a failure's reason. The open row shows it.
  - Rows recorded before this keep their old words on the closed line.
  - The goal's rows moved 8 px to the left with the background work's, since the two stack in one run.
- **Why:** the row couldn't be opened and mostly repeated the task's name, and a Codex task's output was gone after 30 seconds.
- **How to undo:** revert the change. Entries written meanwhile still load, because an older daemon skips the field it doesn't know.
- **ADR:** 0330.

## A Steer lets a finished pickup's Workspace go (2027-01-01, PS-536)

- **Decision:** the issue's triage set the rule for messages, the log line and what stays as it was. Chosen without the user while building:
  - A sub-agent that was steered and then stopped, failed or ended on a tool call keeps the Workspace. ADR 0283 asks for an answer from the pickup's own Session only, and that stays so for a sub-agent nobody steered.
  - The line is logged at the info level, once for each guard of a Workspace until the daemon restarts. It names the first guard the checks meet.
  - A turn, a queued message, an armed Continue at reset, background work and an unfinished goal are logged as five different guards, because background work and a goal show least in the app.
  - A Workspace that stays because another block made an earlier one, or because its own block is off, is logged as well.
- **Why:** a note to a working triage Session kept its Workspace for good, and two Workspaces that stayed couldn't be explained.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** 0331.

## AFK and the factory bring in the base on their own (2027-01-01, PS-537)

- **Decision:** the issue's triage set when each loop looks at the base, the limit of two rounds, and that the factory merges while AFK rebases. Chosen without the user while building:
  - A conflict on an open pull request is resolved at once, not after the checks settle, because GitHub starts no `pull_request` workflow while the request conflicts.
  - Before it rebases, the agent takes in commits someone else pushed to the branch. A rebase that leaves them out would drop them, and a lease alone lets that through once any Workspace has fetched. So the loop's push adds `--force-if-includes`.
  - In the factory, a merge of the base without conflicts keeps the approval and verdicts its first parent had, once the local gates pass again. Only conflict resolutions are reviewed and verified again.
  - The text about the base is in `delivery.md`, outside the two forge files, so GitHub and GitLab can't drift apart.
  - The `ensemblr` skill's git reference gets the same exception as the playbook. It said that falling behind the base is never a reason to bring it in.
- **Why:** after merging one Workspace, the user had to turn AFK off in the others and ask for a rebase by hand.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** 0332.

## The island stays at every width of the right panel (2027-01-01)

- **Decision:** the user asked for the island at every width, capped and centred, and gone on Agents without agents. Chosen without the user:
  - The cap is 544 px, the island's width in a 560 px panel.
  - Past 560 px the tabs still keep to the left at their own widths.
  - The island stays on Agents while agents are open and none is closed, and while the closed ones are hidden, because Show is on it.
- **Why:** nothing changes up to the widest panel that opens by itself.
- **How to undo:** revert the change; nothing is stored.
- **ADR:** 0333.
