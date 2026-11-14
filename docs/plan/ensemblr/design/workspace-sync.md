# Workspaces on other Machines (phase 16, part C)

> Removed in phase 19 (ADR 0189). Kept as history.

The views phase 16's part C adds: where a Workspace works when it isn't
here (a sidebar row's and a Board card's second line, the header's pill
and Move here, the banner over the composer), the notice of changes kept
as Orphaned refs, the sync status in the sidebar footer, the Account
sheet, the Collaborators sheet, and two small dialogs (the Orphaned refs,
Projects from other Machines). The tokens, type and component states are
in [`../design-language.md`](../design-language.md) (ADR 0119); this note
records what these views decide and what the taste review changed. The
code is in `apps/ensemblr/crates/ensemblr-app`: `ui/sync.rs` and
`ui/sync/`, `state/sync.rs` and `state/sync/`, `model/sync.rs`,
`strings/sync.rs`, and the scenes in `ui/snapshots/sync.rs`.

## What each screen answers

The Workspace view answers "can I work on this here, and if not, who has
it?" Nothing new draws while the Workspace is here or nothing syncs, which
is the case for almost every Workspace on a one-Machine setup. When
another Machine has it, the answer sits in three places that already
exist, so nothing moves around: the second line of its row and card, a
neutral pill in the header, and a strip over the composer, which is where
the user finds out by trying to type.

The Account sheet answers "which Account is this Machine on, and which
Machines share it?" The Collaborators sheet answers "who else can work in
this Workspace, and can I trust their key?"

## The row's and the card's line

While another Machine has the Workspace, its second line says so instead
of the agent's last line, which can't be live from another Machine
anyway: a 12 px Monitor icon and "Working on brahms", "Waiting for
brahms", "Moving here…" or "No Machine has it", in the secondary grey at 12.
A Collaborator's Machine carries their address after a middle dot. The
status mark keeps its own meaning, so the lease never takes the slot the
agent's state uses.

Machine names drop the " (Ensemblr)" the server's name ends with: every
Machine that holds a lease runs Ensemblr, and "brahms (Ensemblr) (dev is
running)" read badly in the first round.

## The header

A neutral pill (20 tall, 12/500, Concierge's pill) sits before Open in:
"On brahms", "Free", "Waiting" or "Moving…", its tooltip the whole
sentence. Where the Workspace can move here, a raised Move here follows it,
the band's secondary button style, never the primary.

## Over the composer

A strip as the queue's: the surface, a hairline border, `rounded_lg`, 40
tall at least. The icon, a 13/500 line, a 12 px secondary line under it,
and its buttons at the right:

| Lease | Line | Under it | Buttons |
| --- | --- | --- | --- |
| Elsewhere | brahms has this Workspace | A message you send here waits until the Workspace moves here. | Move here (primary) |
| Free | No Machine has this Workspace | Move it here to carry on from its latest changes. | Move here (primary) |
| Asking | Waiting for brahms (a turn is running · dev is running) | 2 messages wait to be sent here | Stop it and move here (outline), Keep it there (ghost) |
| Moving | Bringing the Workspace here from brahms… | | |

The composer stays usable: a message sent while another Machine holds the
Workspace parks and asks for it, and the strip counts what waits. The strip
is its own cached `BannerView`. It watches the app state and redraws only
when the lease or Orphaned-ref facts change. The composer embeds it as a
deferred cached view, so typing does not rebuild the strip or its observers.

The Orphaned-ref notice is the same strip with a branch icon, Show changes
and Dismiss. Dismissing it hides it until another ref arrives.

## The sidebar footer

Sync takes the slot after the health phrase. It is the status mark alone
(the finished dot when synced, the working mark during a round, the idle
ring signed out or offline, the failed triangle for a clock ahead, a
server too old, a restore from backup or a sign-out elsewhere), its label
in the tooltip and as the popover's first line. The plan asked for a dot
and a short label; at 252 px, with "Codex not signed in" and the two
buttons, the label ran under the Settings icon in the first round, so it
moved into the tooltip. Signed out it is a Cloud icon that opens the
Account sheet.

The popover says the status in a sentence, lists up to six Workspaces only
other Machines have, each with Move here, and ends with Account… and
Sync now.

## The Account sheet

A 520 dialog in Concierge's Account pane's parts (`settings_parts`:
groups, rows, facts, notes, the alert): the server and the address, then
the code, and the Recovery key field once the daemon says the Account
exists. A new Account's Recovery key shows once in a sunken box in the code
face, with Copy and "I've kept it". Signed in, the Account's facts (the
key's fingerprint in the code face), then every Machine of both apps with
its app's name and a "This Machine" pill, then Sign out… at the left and
Done at the right. Signing out confirms first and, on the Account's last
Machine, says that it deletes the Account; changes that haven't gone up
ask again, with Sign out anyway. The Settings nav opens it from an
Account row under the You panes.

## The Collaborators sheet

The same parts: what inviting does in one note, the address and Invite,
then each Collaborator with their address and fingerprint and Remove. A
removed one dims and gets a "Removed" pill instead. A changed key gets the
one red mark on the sheet, a "Key changed" pill, and a line saying to
check it with them.

## The dialogs

The Orphaned refs list each ref's Machine and age, then the command that
shows its changes (`git diff HEAD refs/ensemblr/orphaned/…`) with Copy;
the review panel can't show an arbitrary ref yet. Projects from other
Machines lists each Project a remote Workspace is in that has no clone
here, with Use a folder… and Clone here.

## Taste review

The app-screen run, with the style Ensemblr already has (achromatic
ledger, seed 799828888, Concierge's palette and type kept). Each scene at
960 × 600, 1280 × 800, 1440 × 900, 1920 × 1080 and 2560 × 1440, light and
dark, both chromes, rendered twice and byte-identical, in
`target/ui-snapshots/ensemblr/sync-*.png` (200 files). Found and fixed:

1. The footer's "Synced" ran under the Settings icon at every size: the
   status became its mark, the label went to the tooltip and the popover.
2. Machine names doubled their brackets ("brahms (Ensemblr) (dev is
   running)"): the lease's words drop the app's suffix.
3. The Elsewhere banner wrapped its one long sentence over two lines at
   960: it is now a short line and a secondary line under it.
4. The Recovery key step had two titles stacked (the dialog's and its
   own): its own became a 13/500 label.
5. Dismissing the Orphaned-ref notice didn't redraw the cached composer:
   Dismiss notifies it.
6. Dialogs opened in the scenes before the window's root existed and
   panicked: the scenes open them deferred, as phase 11's do.
7. Building the strip during each composer draw raised the benchmark's 4k
   composer p99 from 8.8 ms to 39-44 ms. Keeping one cached `BannerView` per
   composer brought two clean-run p99s back to 9.0 and 9.5 ms with the strip
   visible.

Left as is, with the reason:

- Move here shows twice when the chat is open (the header's raised button
  and the banner's primary). The header's stays for every view where the
  composer isn't on screen; the banner's is the one next to where the
  user types.
- While this Machine waits, the strip can't say what keeps the holder busy:
  no event carries the holder's state, so the reasons show only when the
  daemon has them.
