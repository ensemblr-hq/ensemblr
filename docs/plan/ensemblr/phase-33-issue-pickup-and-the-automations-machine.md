# Phase 33: Issue pickup and the automations Machine

> Changed on 2026-12-29 (PS-515 to PS-517). Pickups, commands and the choice of the Machine have Settings pages of their own (ADR 0315), and a repository can have a Machine of its own, which this file lists as out of scope (ADR 0316). Parts 4 and 5, "Out of scope" and the tests named for the old panes are history.

- Linear: [PS-430](https://linear.app/soldunov-dev/issue/PS-430), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 30](phase-30-kaneo.md), [phase 31](phase-31-project-automations.md), [phase 32](phase-32-fleet-accounts-and-secret-rows.md)
- ADRs: 0275 and 0276, with 0111, 0189, 0195, 0237, 0250, 0251, 0253, 0259, 0260, 0268, 0269, 0271
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-fleet`, `ensemblr-linear`, `ensemblr-control`, `ensemblr-daemon`, `ensemblr-client`, `ensemblr-cli`, `ensemblr-app`
- Protocol: `PROTOCOL_VERSION` 90 to 91, raised once, in part 1. The store gets no migration.

## Goal

A repository declares a status or a label and a prompt. On an interval, the daemon opens a Workspace for each issue that carries it and starts an AFK Session there, with no app open and no program of the repository's own. In a Fleet, this and every other automation runs on the one Machine the user selected.

The first consumer is Ensemblr's factory (`/factory:maintain`), which drops its engine and its own tracker keys. Any repository can use it with any prompt.

ADRs 0275 and 0276 have every decision and the reasons. This file says what is built, in which order, and what proves it.

## What each part does

Paths are under `apps/ensemblr/crates/` unless they say otherwise.

### Part 1: Foundation

- **Core.** An automation's two actions, what the user approves and its fingerprint, the limit, the scope, `linear.projects`, the parser and `apps/ensemblr/schemas/settings.schema.json`.
- **The Fleet's rule**, pure: the two numbers for each Machine, their merge in `ensemblr-fleet/src/list.rs`, the stopping list, the rule for firing, and the model test.
- **The wire** for all parts, as the two ADRs list it.
- **`permit`** in `ensemblr-daemon/src/automation/`, the one place that says whether an automation may start.

### Part 2: Pickup

- One finder for each tracker, behind the `TrackerAccounts` seam for Linear and Kaneo and beside the Backlog's reader for the forge. None reads the Backlog's cache or the user's checkout.
- The Linear and Kaneo scope is the repository's Issue links in effect (ADR 0278): the user's pick, else the verified file's teams and projects, by the one rule in `ensemblr-core/src/integrations/links.rs`.
- The rule for issues that are taken, which the Backlog and pickup share, with pickup's exception for another block's idle Session.
- Creating a Workspace from an issue already found, and starting its Session with the code `startConversation` runs.
- The run itself, its report, and settling a creation that a stop cut in half.
- The answer to "does a pickup of this Environment still hold a ready issue?", which part 3 needs.
- `batch = true`: one Workspace and one Session for all free ready issues (ADR 0281).
- The repository a pickup reads, approved with it, and the notices for a marker or a link that names nothing (ADR 0280).
- The hand-over and the archive: a pickup's Session that stops working without failing brings the Project's other blocks forward, and a pickup's Workspace is archived once a run of its block finds none of its issues marked and it holds nothing to keep (ADR 0283). A Steer that was answered doesn't keep it, and the daemon log names the guard that does (ADR 0330).

### Part 3: The automations Machine

- The selection, the confirmation and giving a Machine up, in `ensemblr-daemon/src/fleet/`.
- The question to the Fleet after a start and a wake.
- A member that doesn't admit this Machine holds its automations, and a member goes on telling a Machine it removed after a restart (ADR 0279).
- Both guards handed to the Compute queue, and the pipe a process waits on until its group is recorded.
- Turning automations off on leaving, and finishing a leave that was cut off.

### Part 4: Settings file and CLI

- One checked write for everything the Issue pickup pane edits, and the labels of a Project's repository.
- `ensemblr automation list`, `enable`, `disable`, `run-now` and `log` for both kinds, `limit`, and `machine show`, `set` and `give-up`.

### Part 5: The app

- Repository → Scripts: Issue pickup with Add, Edit and Remove, the scope, the ready-marker picker and a run's record; and where automations run, with each Machine's limit and what it lacks.
- Settings → Environments, Fleet: "Automations run on", the dialog that lists what to turn on at the new Machine, "It won't come back", and the limits of the choice.
- The notice after the upgrade, and the limit in "Copy settings to…".
- Every word in all eleven languages (ADR 0212), and a snapshot of every state.

### The agent side

Built first, and merged:

- A pickup's Session is marked in its lineage.
- A first message that is a slash command goes ahead of what Ensemblr adds, and `prompts.general` goes with the first message of every new chat tab.
- The shorter linked-issue directive for a pickup's Session.
- `ensemblr_get_linked_issue` for Linear, Kaneo, GitHub and GitLab; a Kaneo organization named by its slug; the team key in Linear's metadata.
- The skill's reference says what `glab` may do while AFK is on.

### Records

ADRs 0275 and 0276 with the notes in the ADRs they amend, the glossary, the skill's `settings-toml.md`, `AGENTS.md`, this file and the assumptions.

## Order

The agent side and the records don't wait for anything. Parts 2, 3 and 4 start side by side once part 1 is in. Part 5 follows part 4. The review rounds start when all parts are merged.

## Test strategy

Test-first, against the existing fakes. Each row is proved by at least one test, named in its last cell.

| # | What it proves | Where | Tests |
| --- | --- | --- | --- |
| 1 | Parsing: each kind, the mixed block, the empty block, `max_active` at 0, 1, 10 and 11, `batch` as a boolean and as anything else | `ensemblr-core` | `a_pickup_block_is_read_with_its_marker_prompt_and_limit`, `a_pickup_limit_is_from_one_to_ten_or_the_block_is_dropped`, `a_pickup_batches_only_when_told_and_is_dropped_for_anything_but_a_boolean`, `a_block_of_both_kinds_is_an_error_and_is_dropped`, `a_pickup_needs_both_its_marker_and_its_prompt_and_neither_blank` |
| 2 | For each of the four trackers, a ready issue gives one Workspace from it and one AFK root Orchestrator, whose first message is the prompt and the link | `ensemblr-daemon/tests/it/` | `a_linear_issue_in_the_ready_status_is_picked_up`, `a_kaneo_task_in_the_ready_column_is_picked_up`, `a_labelled_github_issue_is_picked_up`, `a_labelled_gitlab_work_item_is_picked_up_once` |
| 3 | A second tick starts nothing for an issue whose Session is running, finished or failed, or whose Workspace was made by hand; after archiving it starts again. A `/-/work_items/` link for GitLab. A triage and a build block hand an issue on once the triage Session is idle, and not before; a renamed block hands on nothing | `ensemblr-daemon/tests/it/` | `an_issue_whose_session_runs_is_not_started_again`, `an_issue_whose_session_finished_is_not_started_again`, `an_issue_whose_session_failed_is_not_started_again`, `an_issue_with_a_workspace_made_by_hand_waits_for_its_archive`, `a_build_block_takes_over_from_triage_once_triage_is_idle`, `a_renamed_block_starts_none_of_its_failed_issues_again` |
| 4 | The limit counts across two pickup blocks of a Project, and a finished Session frees a place | `ensemblr-daemon/tests/it/` | `the_limit_counts_across_blocks_and_a_finished_session_frees_a_place` |
| 5 | Two Projects, one Linear account and no scope start nothing; `linear.projects` narrows a shared team | `ensemblr-daemon` | `an_account_shared_by_projects_starts_nothing_without_a_scope`, `a_linear_project_narrows_a_shared_team` |
| 6 | An assigned issue and a dismissed one are both picked up | `ensemblr-daemon/tests/it/` | `an_assigned_issue_and_a_dismissed_issue_are_picked_up` |
| 7 | One tracker fails: the others' issues start, and the run is recorded as failed | `ensemblr-daemon/tests/it/` | `one_tracker_failing_leaves_the_others_issues_and_fails_the_run` |
| 8 | A changed `prompt` or `issues` turns the automation off, a pickup runs only while the approved Issue links are picked, a changed `every`, `max_active` or `batch` doesn't, and an existing `command` approval survives the upgrade, while a pickup's recorded without a repository doesn't | `ensemblr-daemon/src/automation/tests/` | `a_changed_marker_or_prompt_turns_it_off_and_a_changed_interval_limit_or_batch_does_not`, `an_approval_given_before_batches_stays_valid_and_covers_both_values`, `the_fingerprint_is_the_plain_sha256_of_the_command`, `a_commands_approval_needs_no_repository_and_a_pickups_does` |
| 9 | An unmerged edit to the declaration or the scope changes nothing | `ensemblr-daemon/src/automation/tests/` | `an_unmerged_edit_to_the_block_or_its_scope_changes_nothing`, `an_unmerged_remote_or_base_branch_changes_no_workspace` |
| 10 | Every key can be set, changed and cleared from Settings, and the file parses to the same values | `ensemblr-core`, `ensemblr-daemon`, `ensemblr-app` | `every_key_of_a_block_is_set_changed_and_cleared_alone`, `batch_is_written_kept_and_cleared`, `every_scope_list_is_set_changed_and_cleared_alone`, `write_pickup_writes_the_workspace_and_refuses_a_stale_or_unreadable_value`, `adding_a_pickup_sends_the_block_the_fields_spell`, `removing_a_pickup_asks_first_then_drops_its_block` |
| 11 | An Environment's limit wins over `max_active` there and changes no file | `ensemblr-daemon/src/automation/tests/` | `this_environments_limit_wins_over_max_active_and_changes_no_file` |
| 12 | Two members with clones of one `origin`, both approved: only the selected one fires, for an interval, a catch-up, a wake and Run now, and for both kinds | `ensemblr-daemon/tests/it/`, `ensemblr-daemon` | `only_the_selected_machine_runs_an_automation_both_have_on`, `only_the_selected_machine_picks_an_issue_up`, `a_machine_that_wakes_before_its_network_hears_of_the_move_and_fires_nothing` |
| 13 | The handover: nothing fires on B before A's confirmation or on A after it learns of the move, and an issue still ready on A isn't started on B. A Session still opening when its Machine is deselected isn't recorded. The connection is cut at each step of a move, a chained move with A unreachable, and two conflicting moves | `ensemblr-fleet/tests/fleet/`, `ensemblr-daemon` | `a_cut_at_every_step_of_a_move_leaves_at_most_one`, `after_a_move_the_new_machine_waits_until_the_old_ones_command_has_ended`, `a_move_waits_until_the_old_machines_session_lets_its_issue_go`, `a_machine_that_is_deselected_while_a_session_opens_records_none` |
| 14 | B waits for an unreachable A until A is given up; an A that returns asks first and fires nothing; a Machine that left or was removed fires nothing until an automation is turned on there again | `ensemblr-daemon` | `a_given_up_machine_that_returns_asks_first_and_fires_nothing`, `a_machine_that_learns_it_was_removed_fires_again_only_once_turned_on_there`, `a_machine_that_leaves_fires_again_only_once_turned_on_there` |
| 15 | No selection fires nothing in a Fleet, and an agent's process can't change the selection | `ensemblr-daemon/tests/it/` | `an_automation_that_was_on_waits_for_a_selection_in_a_fleet_and_fires_outside_one`, `a_raw_client_this_daemon_marked_is_turned_away_on_both_sockets` |
| 16 | A `prompt` that starts with `/` runs as a slash command in a repository with `prompts.general`, with the issue attached | `ensemblr-daemon/src/sessions/opening/tests.rs`, `ensemblr-daemon/tests/it/` | `a_slash_command_goes_first_and_the_rest_of_the_preamble_follows_it`, `a_typed_slash_command_still_reaches_the_harness_first`, `a_slash_command_prompt_stays_first_before_the_general_prompt` |
| 17 | After an upgrade an automation that was on fires nothing in a Fleet until a Machine is selected, and fires as before outside one | `ensemblr-daemon` | `an_automation_that_was_on_waits_for_a_selection_in_a_fleet_and_fires_outside_one` |
| 18 | A removed Machine that a member turns away starts nothing, also with every other member restarted or one of them asleep, and one that never slept; a member of another version doesn't stop the selected Machine; a silent address hides no refusal; this Machine's own listener turns nobody away; the app's tunnel counts; a note waits for the change lock; a Machine that left by itself isn't told; a restarted member still tells a removed Machine, which leaves; a handshake that passed clears only the refusal it saw when it began; one dialed before this Machine joined again notes nothing; the tunnel answers a passed handshake without waiting for the change lock; a member that still holds this Machine is tried again after a pass that went through; a survey begun before a release doesn't count as asking; the CLI's `machine show` names who turned the Machine away | `ensemblr-daemon`, `ensemblr-cli` | `a_removed_machine_that_a_restarted_member_turns_away_starts_nothing`, `a_turned_away_machine_starts_nothing_while_that_member_is_asleep`, `a_selected_machine_that_never_slept_is_held_by_its_next_round`, `a_member_of_another_version_has_answered`, `a_member_that_turns_it_away_holds_it_until_it_takes_it_again`, `a_refusal_by_one_address_holds_it_while_another_never_answers`, `its_own_listener_in_a_members_entry_turns_nobody_away`, `a_tunnel_a_member_refuses_holds_it_and_one_it_lets_in_releases_it`, `a_refusal_waits_for_the_command_that_holds_the_change_lock`, `a_machine_that_left_by_itself_isnt_told_it_was_removed`, `a_restarted_member_tells_the_removed_machine_which_leaves`, `a_survey_that_ends_after_a_refusal_leaves_it_held`, `a_refusal_repeated_while_an_older_pass_is_under_way_keeps_it_held`, `a_pass_queued_before_it_joined_again_notes_no_refusal_of_its_old_key`, `a_tunnel_that_passes_carries_the_apps_hello_while_the_change_lock_is_held`, `a_member_that_still_holds_it_after_a_pass_that_went_through_is_tried_again`, `a_survey_begun_before_a_release_doesnt_count_as_asking_after_it`, `the_state_of_a_machine_turned_away_names_who_did_it` |
| 19 | The repository shown is the one read: an `upstream` remote, `gh repo set-default`, another `git.remote_origin` and a GitLab fork's upstream. One that changed since it was shown is refused. A run that finds another starts nothing from any tracker and turns the pickup off, also once it is changed back. A repository that can't be told leaves the approval and can't be turned on. A run that read the old repository leaves a newer approval alone. An overview whose lookup is late keeps what was read before, a failure's reason included, and says unknown only when there is nothing | `ensemblr-daemon/tests/it/` | `the_repository_shown_is_the_one_the_upstream_remote_is_on`, `the_repository_shown_is_the_one_gh_was_told`, `the_repository_shown_follows_the_remote_the_settings_name`, `a_gitlab_forks_upstream_is_shown_by_its_path`, `a_repository_changed_since_it_was_shown_is_refused`, `a_remote_changed_after_the_approval_starts_nothing_until_turned_on_again`, `a_repository_that_cannot_be_told_leaves_the_approval_alone`, `an_overview_keeps_the_repository_it_read_when_the_next_lookup_is_late`, `an_overview_calls_a_repository_it_never_read_and_cannot_name_in_time_unknown`, `a_run_that_read_the_old_repository_leaves_a_newer_approval_alone`, `an_overview_keeps_why_it_could_not_read_the_repository_when_the_next_lookup_is_late` |
| 20 | A marker no searched tracker has is named, for each of the four, and clears once a run finds it; so is a Linear or Kaneo link no account knows, while the others are read. A status that is no label gives nothing, and neither does a marker while a tracker can't be read | `ensemblr-daemon/tests/it/` | `a_marker_no_github_label_has_is_named_until_one_does`, `a_marker_no_gitlab_label_has_is_named`, `a_marker_no_linear_status_has_is_named`, `a_marker_no_kaneo_column_has_is_named`, `linear_links_no_account_knows_are_named_and_the_rest_are_read`, `kaneo_links_no_account_knows_are_named_and_the_rest_are_read`, `a_linear_status_that_is_no_label_gives_no_notice`, `a_tracker_that_cannot_be_read_leaves_the_marker_unsaid`, `a_ready_issue_proves_the_marker_without_asking_for_it` |
| 21 | A batch: one Session in one Workspace for every free issue, with the exact first message; an issue taken before the run is left out, and one taken while git runs makes nothing and lets the others wait; the 21st issue waits; a second run starts nothing while the Session is at work and takes the new issues after; an idle batch hands its issues on to a block with another marker and keeps them from its own; a turn-off or a stop between the Workspace and its Session settles every issue; an event without the list reads and writes the same bytes; the Backlog still shows the issues; the CLI names a batch | `ensemblr-core`, `ensemblr-daemon/src/automation/tests/`, `ensemblr-daemon/tests/it/`, `ensemblr-cli` | `one_session_in_one_workspace_takes_every_free_issue`, `an_issue_taken_while_git_runs_makes_nothing_and_the_others_wait`, `a_batch_holds_at_most_twenty_issues`, `a_new_issue_waits_until_the_batchs_session_is_done`, `a_renamed_batch_block_waits_for_the_session_of_its_old_name`, `an_idle_batch_hands_its_issues_on_and_keeps_them_from_its_own_block`, `a_turn_off_between_the_workspace_and_its_session_fails_every_issue`, `a_turn_off_before_the_workspace_is_recorded_leaves_no_start`, `a_stopped_daemons_batch_is_settled_issue_by_issue`, `a_created_event_without_issues_reads_and_writes_the_same_bytes`, `a_batchs_issues_are_recorded_and_folded`, `the_backlog_still_shows_a_batchs_issues`, `a_batch_is_named_in_the_list_and_before_it_is_enabled` |
| 22 | The next block runs at the next tick, never for its own Session or a command. A Workspace goes once a later run of its block finds none of its issues marked, a batch only when none of them is; a run begun before it stopped, a failed one, one with a notice or more left out than it names, and one for another marker keep it, as does an earlier Workspace of another block for one of its issues; each thing that works, holds work or shows the user took it over keeps it; a message, a Move, a later run or a change of Machine during the decision wins, as do a pin, a window and a new chat at the last look; a restored one stays; a failed Session brings nothing forward; a failed archive isn't tried again | `ensemblr-daemon` (`automation/tests`, `tests/it/issue_pickup`), `ensemblr-cli`, `ensemblr-app` | `a_hand_over_starts_the_next_block_early_and_archives_the_first_workspace`, `a_batch_goes_once_a_run_of_its_block_finds_none_of_its_issues_marked`, `a_batch_with_one_issue_still_marked_stays_whole_until_that_one_moves`, `a_run_whose_marker_no_tracker_has_archives_nothing`, `an_implement_workspace_that_took_over_from_triage_stays_once_its_ticket_moved`, `what_works_holds_work_or_was_taken_over_keeps_the_workspace`, `a_run_that_finds_the_ticket_marked_again_while_the_archive_is_decided_wins`, `a_machine_deselected_while_an_archive_is_decided_archives_nothing` |

What those tests don't prove yet:

- Row 9: that an unmerged `linear.projects` changes no issue.
- Row 10: every menu, edit and removal through the rendered form.
- Row 13: a connection cut under a real transport, with launches in between.
- Row 16: that a real Harness runs the command. The fake one only shows the order of the input.

Beyond the list:

- **The model test** plays random histories of selecting, sending, losing and repeating messages, starting, ending, confirming and crashing over four Machines. At most one may run or be allowed to. With joins, removals and giving up added, an overlap may involve only the exact Machines and selections ADR 0276's limits name. A second test shows that every history can settle, so the rule isn't safe by never firing.
- **The daemon killed between starting a process and recording its group** leaves no process behind.
- **A stop at each step of a creation** gives the state ADR 0275's table names, and no issue gets two Sessions.
- **An `enable` that waits for its fetch while the Machine leaves** writes nothing.
- **A released store** opens with its `user_version` unchanged.
- **No log line and no stored report** holds an issue's title.

## Out of scope

- Picking up pull or merge requests.
- Tracker operations for the `automation` Origin. Command automations and their five operations stay as they are.
- Webhooks, retries, a time limit for each issue, a `model` key.
- A selection for each repository, two Machines that share the work, and moving to another Machine when the selected one is off.

## Done when

- The tests above pass, then `just check` and the Linux and macOS signoffs.
- On a scratch repository, with a headless daemon and no app open, a Linear issue moved to the ready status becomes a Workspace with a working AFK Session within one interval. So does a labelled issue on the repository's forge.
  **Done 2026-12-27** at `d8dd5cc30`, on a Mac. The enable showed the marker, the prompt, the interval, the scope and the repository. A labelled GitHub issue and a Linear issue moved to the ready status each became a Workspace with a working AFK Session, and the Linear issue started nothing while it was in the backlog. A later run left the GitHub issue out as taken.
- The same setup works from Settings alone, from adding the pickup to selecting another Machine, with a screenshot of each pane.
  **Still open.**
- With two real Machines in a Fleet, the selected one picks an issue up and the other one doesn't, before and after a move.
  **Done 2026-12-27** at `d8dd5cc30`, with a Mac and a Linux server. With no Machine selected, neither ran anything. With the Mac selected, it started a new issue and the server didn't. During the move to the server both said they were waiting for the Mac, and neither started the next issue. The server started it once the Mac had stopped.
  A removed Machine was checked too (ADR 0279). The Mac was removed while its daemon was stopped, and the server was restarted before the Mac came back. When the Mac could be dialed, it was told and left the Fleet. When it couldn't, it stayed turned away and started nothing with an issue labelled, with the server up and with it stopped, while the server picked the issue up. `automation machine show` didn't name who had turned it away. `eb96b5085` fixes that, and the live run wasn't repeated after it.
- The PROGRESS log, the ASSUMPTIONS entries, this file and the Linear issue agree.

## Risks

- **Two Machines run at once.** It is the one promise users can't check for themselves. The model test, the argument in ADR 0276 and the handover tests cover the rule; the limits say where it ends.
- **A deadlock between the gates.** A start now holds the Project's gate and the Fleet's lock into the Compute queue. The order in ADR 0276 has to hold everywhere, and nothing slow may run under the Fleet's lock.
- **Agents that fail at once.** Every tick opens Workspaces up to the limit, and nothing pauses the block. The check before the first creation catches a Harness the daemon knows to be missing or signed out, and no other cause.
- **A move that never ends.** A tracker that can't be read holds the old Machine's stop back. The user's way out is "It won't come back".
