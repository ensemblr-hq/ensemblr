# Phase 32: A Fleet shares its accounts and Secret rows

- Linear: [PS-427](https://linear.app/soldunov-dev/issue/PS-427), a sub-issue of [TSC-312](https://linear.app/theswisscheese/issue/TSC-312)
- Depends on: [phase 19](phase-19-environments-and-the-fleet.md), [phase 24](phase-24-languages.md), [phase 30](phase-30-kaneo.md)
- ADRs: 0259, with 0125, 0189, 0190, 0191, 0192, 0195, 0212, 0237, 0254
- Crates: `ensemblr-core`, `ensemblr-protocol`, `ensemblr-daemon`, `ensemblr-client`, `ensemblr-app`, `ensemblr-cli` where it stops compiling, and the shared `ensemblr-secrets`
- Protocol: `PROTOCOL_VERSION` 80 to 81 (part 2). The store gets one migration (part 2).

## Goal

The user connects Linear, Kaneo or Infisical once, or types a Secret row once, on any Machine of the Fleet, and every other member has it. No app has to be open for that.

ADR 0259 has every decision and the reasons. This file says who builds what, in which order, and what proves it.

## What each part does

Each part builds on the one before it and leaves `just check` green.

### Part 1: The pure rules, in core

No I/O, no secret and no clock. Values never enter this module: a caller that has both says whether they are equal.

| File, under `apps/ensemblr/crates/ensemblr-core/src/` | Change |
| --- | --- |
| `fleet.rs` | declares `sync` and `refresh` |
| `fleet/sync.rs` (new) | `ItemKey`, one variant for each row of ADR 0259's table, with a stable text form for the store; `Stamp { revision, deleted, renewal, fresh, by }` and its order; `compare`, which turns the caller's stamps and ours into the items to send and the names to ask for; `meet_account` and `meet_row`, which say what to do with one received version |
| `fleet/refresh.rs` (new) | `refresh_step(asked, refused)` and nothing else, with ADR 0259's stricter variant named in its doc comment |

`meet_account` and `meet_row` answer one of: keep ours, take theirs, keep ours with the next `revision`, or, for rows only, mark ours "Only on this Machine" (with or without taking theirs).

Tests, in `fleet/sync/tests.rs` and beside the code in `fleet/refresh.rs`:

- `a_higher_revision_wins_whatever_the_times_say`
- `a_new_connection_beats_an_old_tombstone`
- `a_refresh_never_beats_a_disconnect`
- `a_connection_beats_a_disconnect_of_the_same_revision`
- `both_sides_pick_the_same_version`, over every pair of a set of stamps, and the order is transitive over every three
- `two_unshared_rows_with_different_values_both_stay_on_their_machine`
- `an_unshared_row_that_meets_the_fleets_is_marked_and_the_fleets_is_taken`
- `an_unshared_row_with_the_same_value_becomes_the_fleets`
- `two_rows_shared_apart_at_revision_one_lose_no_typed_value`
- `the_more_recent_of_two_unshared_accounts_is_kept`
- `a_joining_machines_account_beats_a_tombstone_and_an_older_shared_one`
- `stamps_in_step_send_and_ask_for_nothing`
- `a_refresh_goes_ahead_when_some_members_are_away`
- `a_refused_refresh_waits_while_a_member_is_away`
- `a_refused_refresh_with_every_member_asked_needs_reconnecting`

### Part 2: The exchange, in the protocol and the daemon

This part shares Infisical and Kaneo accounts and Secret rows. Linear follows in part 3, because its tokens change by themselves.

| File, under `apps/ensemblr/crates/` | Change |
| --- | --- |
| `ensemblr-protocol/src/handshake.rs` | version 81 |
| `ensemblr-protocol/src/fleet.rs` | `FleetRequest::Exchange` and `Give`, their answers, the names either side left out, and the item with its `SecretValue`s |
| `ensemblr-protocol/src/integrations.rs`, `integrations/info.rs` | `SetSecretRow.only_here: Option<bool>` (`None` leaves a row as it is and shares a new one); `ShareSecretRow { scope, name, only_here }`; `SecretRow.reach` (shared; only here, with whether the Fleet has the name too, which part 4 asks about; or nothing to share with); `IntegrationsInfo.fleet` with the number of shared rows, `None` outside a Fleet |
| `ensemblr-client/src/integrations/secrets.rs` | the same two requests |
| `ensemblr-daemon/src/store.rs`, `src/integrations/local.rs` | one migration: `fleet_items` (item, stamp, the local account id), `secret_rows.only_here`, `linear_accounts.client_id`. The test that no column holds a token or a secret covers it |
| `ensemblr-daemon/src/fleet/items.rs`, `items/take.rs`, `items/leave.rs`, `items/defer.rs` (new) | reads this Machine's items, applies a received one, raises what is left at `revision` 0 after an exchange, and forgets everything shared |
| `ensemblr-daemon/src/fleet/gossip.rs` | after `Merge`, takes in the answered list and runs the exchange, for members only; the ten-minute round; a call that asks every other member and says, for each account, how many were heard about it |
| `ensemblr-daemon/src/fleet/requests.rs` | answers `Exchange` and `Give`; one transaction for the list that removes this Machine and the shared rows and accounts; `leave()` in ADR 0259's order; the upkeep finishes a deletion a keyring refused |
| `ensemblr-daemon/src/connection.rs` | refuses `Exchange` and `Give` from `Peer::Local` |
| `ensemblr-daemon/src/integrations/secrets/rows.rs`, `secrets/layers.rs`, `integrations/local.rs` | shared rows under the app or an `origin`, their keyring keys, and the order a process gets them in. `sweep` leaves rows under an `origin` alone |
| `ensemblr-daemon/src/integrations/infisical/account.rs`, `kaneo.rs`, `kaneo/connect.rs` | a connect or a disconnect writes its stamp in the same transaction as the row; a received account is stored without logging in first |
| `ensemblr-cli/src/integrations/secrets.rs` | passes `None` for `only_here`; nothing else |
| `ensemblr-daemon/src/integrations/keyring.rs`, `crates/ensemblr-secrets` | a view of the keyring that never opens the store, and `Store::is_locked`, which asks the Secret Service without unlocking. An exchange and the cleanup after leaving use only these |

Tests. Two or three daemons in one process, in a new `ensemblr-daemon/src/fleet/items/tests.rs`. They sit inside the crate because a locked keyring and a stop halfway through leaving need its insides:

- `an_infisical_account_added_on_one_member_reaches_the_other`, and the same for a Kaneo account
- `a_member_that_doesnt_listen_sends_and_receives_in_its_own_call`
- `a_third_machine_learns_through_the_one_member_it_reaches`
- `a_row_of_an_unknown_project_waits_and_applies_once_the_project_is_there`
- `removing_a_project_leaves_its_shared_rows_on_every_member`
- `a_project_without_an_origin_and_a_workspace_share_no_row`
- `different_rows_from_before_the_first_sync_stay_and_are_marked`
- `a_row_only_on_this_machine_is_never_sent_and_wins_over_the_fleets`
- `disconnecting_on_one_member_disconnects_on_one_that_was_off`
- `an_account_connected_again_after_a_disconnect_stays`
- `a_removed_machine_gets_the_merge_and_no_items`
- `leaving_forgets_what_was_shared_and_keeps_what_was_not`
- `a_daemon_that_stops_halfway_through_leaving_has_no_shared_account_when_it_starts`, stopped after each step
- `leaving_with_a_locked_keyring_finishes_when_it_answers`
- `a_locked_keyring_refuses_the_exchange_and_shows_no_prompt`
- `members_in_step_send_no_value`
- `the_local_socket_is_refused_an_exchange`
- `no_secret_is_in_the_store_the_log_or_debug_output`, which searches the database file and the captured log for known values

In `ensemblr-daemon/src/fleet/items/tests/whole_fleet.rs`, exchanges in which something can't be read, sent or applied:

- `what_one_member_cant_send_holds_nothing_else_up_for_a_third_machine`, in both calling directions
- `an_interrupted_first_receipt_recovers_through_an_exchange`, in both calling directions
- `a_member_that_syncs_while_another_refreshes_is_never_asked_to_reconnect`
- `a_member_that_cant_read_its_newer_pair_keeps_only_that_account_waiting`
- `a_joining_machines_working_account_repairs_the_fleets`
- `a_repair_never_undoes_a_disconnect_it_has_not_heard`
- `a_member_without_a_value_gets_it_back_from_another`
- `a_joining_machines_row_isnt_shared_over_one_whose_value_is_missing`, in both calling directions
- `deleting_an_own_row_beside_a_shared_one_leaves_the_shared_one_everywhere`
- `editing_an_offered_row_reaches_a_member_that_already_has_the_old_value`
- `a_losing_row_keeps_the_record_of_the_old_value_still_to_delete`
- `connecting_on_a_machine_that_never_got_a_refused_account_repairs_the_fleet`
- `members_holding_one_refused_pair_dont_raise_each_others_revision`
- `meeting_a_received_account_in_every_state`
- `a_kaneo_account_whose_sync_is_running_holds_nothing_else_up`
- `a_kaneo_account_that_no_longer_works_is_not_offered`

### Part 3: Linear's tokens

| File, under `apps/ensemblr/crates/ensemblr-daemon/src/integrations/linear/` | Change |
| --- | --- |
| `tokens.rs` | the pair as one keyring entry, read from the two old ones until the next write; ask, `refresh_step`, refresh with the stored client id, store with the next `renewal`, pass on at once; checks that the account still exists before it stores a pair |
| `accounts.rs` | the client id, the waiting state, the stamp in the same transaction |
| `sign_in.rs` | a connect takes the next `revision` and revokes nothing; a disconnect revokes once, here, and writes the tombstone |
| `problem.rs`, `../linear.rs` | waiting as a problem of its own |
| `../keyring/commits.rs` (new) | a keyring write and its transaction, which put the old value back when either refuses |
| `../../fleet/items/linear.rs` (new) | applies a received Linear account without taking the refresh lock |

`TrackerAccountState` and `TrackerProblem` in `ensemblr-protocol/src/integrations/info.rs` get the waiting state, and `ensemblr-cli/src/integrations/linear.rs` a word for it.

**Locks.** A Linear call holds the account's credentials for reading while it refreshes, and a refresh holds the account's refresh lock while it asks. So answering an `Exchange` never takes the refresh lock, or two members that ask each other would both wait out their five seconds. A received pair for the same connection stores only the tokens. Its revision, viewer and client id must agree: independent first sign-ins can both have revision 0. A received account with another `revision` waits for the credentials on a task of its own, never inside the refresh that asked. A received Kaneo account waits the same way for its sync and call lanes when either is busy, and the exchange names it as left out. The lock on items covers a keyring write and its transaction, and no network call.

Tests, against the fake Linear in `ensemblr-daemon/tests/integrations_support/`, in `ensemblr-daemon/src/fleet/items/tests/linear.rs`. These run in the daemon crate beside the exchange tests, so expiry, credentials gates and removal interleavings can be forced without exposing them through the production protocol:

- `a_newer_pair_from_a_member_is_used_without_asking_linear`
- `a_refreshed_pair_reaches_the_other_members_at_once`
- `two_members_refreshing_at_once_end_with_one_pair`
- `two_members_asking_each_other_dont_wait_for_each_other`
- `a_refresh_uses_the_client_id_the_account_was_connected_with`
- `a_refused_refresh_waits_while_a_member_is_off_and_asks_linear_nothing_more`
- `a_waiting_account_works_again_when_a_newer_pair_arrives`
- `a_waiting_account_needs_reconnecting_once_every_member_was_asked`
- `connecting_again_on_one_member_repairs_every_member`
- `a_replaced_authorization_is_never_revoked`
- `a_disconnect_revokes_once_on_the_member_that_asked`
- `a_refresh_that_ends_after_leaving_stores_nothing`

### Part 4: The app

Load the `gpui` skill first, and design each view as `docs/plan/ensemblr/README.md` asks.

| File, under `apps/ensemblr/crates/ensemblr-app/src/` | Change |
| --- | --- |
| `ui/integrations.rs`, `ui/integrations/linear.rs`, `linear/settings.rs`, `kaneo.rs` | the pane's line that accounts are shared, the waiting state with its Connect again, the disconnect dialogs that name the whole Fleet |
| `ui/integrations/secrets.rs`, `ui/settings/repo/secrets.rs`, `state/secrets.rs` | the "Only on this Machine" mark and its switch; the delete dialog; the question before a marked row replaces a shared one |
| `ui/fleet/remove.rs` | what to revoke if the Machine is lost: each account by name and the number of shared rows |
| `state/environments/copy.rs`, `ui/integrations/copy_sign_in.rs` | no Linear, Kaneo or Infisical for a target in the same Fleet |
| `strings/`, `locales/*/integrations.ftl`, `integrations-linear.ftl`, `integrations-kaneo.ftl`, `integrations-secrets.ftl`, `fleet.ftl`, `copy.ftl` | every new or changed text, in all eleven languages. `fleet-section-note` says "nothing leaves it", which stops being true |

The app posts the first-sync notice for its own Environment, once, and remembers that it did. To know when that sync happened, `FleetSharing` carries `synced`, which the daemon sets after its first finished exchange since it started (`fleet.rs`, `fleet/items/take.rs`, `integrations/feed.rs`, and the protocol's `integrations/info.rs`). The app remembers with an empty file, `fleet-sharing-noticed`, beside its saved Environments.

The setup wizard's Trackers step draws its own rows, so `ui/onboarding/linear.rs` has the shared line and the waiting state too. The Board's strip offers Open Integrations for a waiting account. Three older lines that said accounts and rows stay on this computer were reworded.

Tests:

- `a_fleet_member_isnt_offered_linear_kaneo_or_infisical_and_an_ssh_target_is`, in `copy_sign_in/tests.rs`
- `the_disconnect_dialog_names_the_fleet_only_inside_one`
- `the_removal_dialog_has_a_row_for_each_service_and_the_shared_rows`
- `a_row_with_nothing_to_share_with_shows_no_switch`
- `sharing_a_marked_row_asks_when_the_fleet_has_that_name`
- `the_first_sync_notice_shows_once`
- the catalogue tests of ADR 0212
- snapshots, `ENSEMBLR_SCENES=fleet-share-`: the Integrations pane for Linear (shared and waiting), Kaneo and Infisical, the rows with a marked one, the removal dialog with short and long names, the wizard's Trackers step

## Out of scope

- `gh`, `glab` and Harness credentials, settings, `infisical_choices`, `infisical_approved`, `infisical_dismissed` and Backlog dismissals.
- A switch for a Machine or an account.
- A quorum, a lease or an elected member for the refresh.
- New CLI commands. `ensemblr secrets set` shares a new row, and marking one is done in the app.
- Starting a Workspace on another Environment from a Kaneo issue. `create_issue` in `ensemblr-app/src/state/trackers.rs` sends the own Environment's account id there, where it means nothing. ADR 0259 keeps ids local, so this phase doesn't change that.

## Where it stands (2026-12-21)

All four parts are built. Five rounds of review by two models left nothing above a nit open, and ADR 0259 names the one known limit found last: a repair can put an older Linear pair over a newer one.

Still open:

- The Linear probe (step 2 below), which the user has to run.
- The check by hand with three Machines (step 3 below).

## Verification

1. Each part runs the tests of the crates it changes.
2. **The Linear probe is still to be run, by the user, before the merge.** It is `.context/fleet-sync/probe/probe.mjs`, a local file that isn't in the repository. It needs an OAuth app and an approval in a browser. It answers what ADR 0259 calls unverified: what a refresh token does more than 30 minutes after it was replaced, and whether revoking one authorization ends the user's others.
   - If an old refresh token ends the authorization, `refresh_step` in `ensemblr-core/src/fleet/refresh.rs` gets the stricter rule, with its tests, and ADR 0259 is updated.
   - If revoking one ends the others, the disconnect dialog says so, and ADR 0259 is updated.
3. By hand, with two Machines in a Fleet and a third with listening off: connect Linear on one, see it on the others, let the access token expire and use Linear on each in turn, disconnect on one, remove one Machine and see its accounts gone.
4. The root Session runs `just check` once, after the reviews, and the Linux and macOS signoffs before the merge.

## Done when

- The four parts are in, and every test named here exists and passes.
- The probe's result is in ADR 0259, or the user has said to merge without it.
- `just ui-snapshots` shows the new scenes in light and dark, at every size.
- The PROGRESS log, the ASSUMPTIONS entries, this file and the Linear issue agree.

## Risks

- **An old Linear pair ends the authorization.** Every member then needs one reconnect. Asking first and passing the new pair on at once make it rare, and `refresh_step` is the one place to change.
- **A deadlock between a refresh and an exchange.** Part 3's lock rules and its test for two members asking each other cover it.
- **The first sync runs on real accounts.** Nothing typed is overwritten and nothing is revoked, so the way back is to remove the Machine from the Fleet and connect again.
