# The confirmation card and focus requests (phase 12)

What the app shows when an agent's control call waits for the user, and
what it does when an agent asks it to bring something forward. Tokens, type
and component states are in [`../design-language.md`](../design-language.md)
(ADR 0119); this note records what phase 12 adds and what the taste review
changed. The card is in `apps/ensemblr/crates/ensemblr-app/src/ui/control.rs`,
focus handling in `ui/control/focus.rs`, the state in `state/control.rs`,
which confirmation a Workspace shows in `model/control.rs`, the words in
`strings/control.rs` and the scenes in `ui/snapshots/control.rs`.

## What the card answers

An agent wants to do something Ensemblr won't do without the user. The card
says who asks and for what, why Ensemblr asks, and offers Approve and
Decline. The daemon holds the confirmation with no timeout, so the card
stays until the user answers or the agent's call goes away.

## Where it shows

- In the composer's place, in the Workspace the call acts in, where the
  approval and question cards sit (DL §4.1). The timeline gives the
  composer's room to the card while it shows, so no gap opens above it.
- A confirmation from the tab in front comes first. One from another tab,
  or from a Workspace's terminal, shows in whichever tab is in front instead
  of waiting unseen, and its footer names the tab it came from.
- One at a time: the front tab's own, then the oldest. "1 of 2" sits at the
  right of the title when more wait in the Workspace.

## Anatomy

The approval card's shape: `attention_card` (`rounded_xl`, border, surface,
`shadow_sm`), padding 16, gap 12.

- Line 1: the Needs-you diamond, then the title in 14/600, cut to one line:
  "Claude Code wants to merge the pull request". The subject is the asking
  tab's Harness, "An agent in a terminal" for a terminal, or "An agent"
  while the tab's summary hasn't arrived.
- Line 2: why Ensemblr asks, in 14 secondary. Each kind has one sentence: a
  control write under Approval required, a peer, a frontier model (it costs
  more, and an approval lasts for the Workspace until Ensemblr restarts), a
  settings change.
- What the call names, on the sunken step, when there is something to
  name. A peer's title and the settings sections are in the text face. An
  op the app has no words for is in mono, because it is a code.
- Footer: the tab it came from in 12 secondary on the left, then Decline
  (outline) and Approve (the one primary), right-aligned, small.
- While an answer is on its way both buttons are disabled and Approve shows
  its spinner. If the answer doesn't reach the daemon, a line under the
  detail says so and the buttons come back.

The card answers only by its buttons. Escape never decides (DL §4.3), and a
card that appears while the user types can't take a stray Enter.

## Focus requests

An agent's `open_tab` and focus ops arrive on the app's one control
subscription. A request acts only in the Workspace on screen:

- a chat tab becomes the open tab;
- a dock terminal: the dock opens on that terminal's tab;
- Files, Changes or Checks: the right panel opens on that tab;
- Agents: there is no Agents panel yet, so the Workspace's chat tabs, which
  show its agents, come forward;
- a file or a diff opens as a preview tab; a path outside the Workspace
  shows Changes instead;
- a comment opens Checks, where comments are listed.

A request for a Workspace that isn't on screen, or that the app doesn't
hold as live, is dropped. An agent never moves the user to another
Workspace or off the Board, History or Settings, because the user may be
typing there. The Concierge Bridge's `focus_workspace` and
`create_workspace` are the exception: the user asked Concierge for that
Workspace, so the app selects it. The app doesn't raise its window for a
request. The agent works in the app the user
already has open, and pulling the window over another application is worse
than a change the user finds when they come back.

## Taste review

The `design-taste-frontend` app-screen rules, applied by eye to the
snapshots; its HTML inspector can't run on a GPUI view. What it found and
what changed:

1. Monospace on prose. The first renders set a peer's title and the
   settings sections in mono, which reads as code; mono is for IDs and code
   only. Prose is in the text face now, and mono stays for an op the app
   can't name.
2. "Asked from Review the diff" ran the tab's title into the sentence. The
   footer now reads From the tab "Review the diff", so the title reads as a
   name.
3. A gap over the card. The timeline kept the composer's room while the
   card replaced the composer, which left an empty band above the card. The
   room goes to the card now.
4. The first draft named the tool (`set_workspace_status`) in mono under
   the title. Users don't read tool names, and the title says it in words,
   so a known op shows no detail.
5. The peer's reason wrapped at 960 with one word on its second line. It is
   one shorter sentence now.

Checked and kept: one primary per view (Approve; the composer it replaces
holds the other one); colour only on the Needs-you mark and the primary;
the composer's column width at every size, so the card doesn't move between
960 and 2560; the secondary lines' contrast, the approval card's, which the
design language measured.

## Scenes

`confirm-control-write`, `confirm-peer`, `confirm-frontier`,
`confirm-settings-two` (two waiting), `confirm-terminal` (a Workspace's
terminal asks) and `confirm-other-tab` (another tab's confirmation over the
tab in front), each at the five sizes, light and dark, Linux and Mac
chrome. Each renders twice the same.

## Open

- The asking tab's mark and the sidebar's Needs you count come from the
  Session summaries, and a waiting confirmation doesn't change them yet. A
  confirmation in a Workspace off screen shows only once the user opens it.
- Approve and Decline aren't in the command table, just as the approval
  card's Allow and Deny aren't: they act on the card in view and have no
  menu place.
