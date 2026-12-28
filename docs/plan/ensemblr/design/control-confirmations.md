# The confirmation card, the Task's dialog and focus requests (phase 12)

What the app shows when an agent's control call waits for the user, and
what it does when an agent asks it to bring something forward. Tokens, type
and component states are in [`../design-language.md`](../design-language.md)
(ADR 0119); this note records what phase 12 adds and what the taste review
changed. The card is in `apps/ensemblr/crates/ensemblr-app/src/ui/control.rs`,
focus handling in `ui/control/focus.rs`, the state in `state/control.rs`,
the Task's dialog in `ui/control/ask.rs`, which confirmation each shows in
`model/control.rs`, the words in `strings/control.rs` and the scenes in
`ui/snapshots/control.rs`.

## What the card answers

An agent wants to do something Ensemblr won't do without the user. The card
says who asks and for what, why Ensemblr asks, and offers Approve and
Decline. The card stays until the user answers or the agent's call goes
away. A call that doesn't block ends just before its `dispatchTimeoutMs`:
the agent gets `denied-permission` and the card is withdrawn (ADR 0175).
So does every call of a Concierge Task's own, blocking ones included, and
its card also goes when the Task's token is released, replaced or runs out
(ADR 0304). The deadline covers the asking only.

## Where it shows

A Task's `create_workspace` names no Workspace yet, so it gets a dialog of
its own (below) instead of a card. Every other confirmation is a card that
belongs to a Workspace:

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
  more, and an approval lasts for the Workspace until Ensemblr restarts).
- What the call names, on the sunken step, when there is something to
  name. A peer's title is in the text face. An
  op the app has no words for is in mono, because it is a code.
- Footer: the tab it came from in 12 secondary on the left, then Decline
  (outline) and Approve (the one primary), right-aligned, small.
- While an answer is on its way both buttons are disabled and Approve shows
  its spinner. If the answer doesn't reach the daemon, a line under the
  detail says so and the buttons come back.

The card answers only by its buttons. Escape never decides (DL §4.3), and a
card that appears while the user types can't take a stray Enter.

## The Task's dialog

A module dialog (ADR 0266) over the whole Main window, whichever screen is in
front, also with no Workspace. Nothing under it moves. It is an alert, like
Discard and Merge Back, 440 wide.

- The title asks the question: "Create a Workspace for Concierge?".
- One sunken block holds the three facts as label and value in two columns:
  Task, Project, New Workspace. A long value is cut at two lines, with all of
  it in the tooltip.
- Footer: Deny, then Allow.
- It can appear while the user types, so the first focus is on neither button
  and Enter or Space there answer nothing. Tab reaches Deny, then Allow.
  Escape and Deny deny. A click beside it does nothing. The focus and the
  composer's draft come back when it closes.
- It waits while another dialog is open. One question at a time, oldest
  first; the next opens after the answer.
- When the daemon withdraws the question (the deadline, Stop, an answer from
  another window) the dialog closes by itself.
- A failed answer is said in the dialog, which stays open. After a failed
  Deny it opens again saying so.

## Focus requests

An agent's `open_tab` and focus ops arrive on the app's one control
subscription. A request acts only in the Workspace on screen:

- a chat tab becomes the open tab;
- a dock terminal: the dock opens on that terminal's tab;
- Agents, Files, Changes or Checks: the right panel opens on that tab;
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

1. Monospace on prose. The first renders set a peer's title in mono, which reads as code; mono is for IDs and code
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
`confirm-terminal` (a Workspace's
terminal asks), `confirm-other-tab` (another tab's confirmation over the
tab in front) and `confirm-create-workspace-*` (the Task's dialog), each at the five sizes, light and dark, Linux and Mac
chrome. Each renders twice the same.

## Open

- The asking tab's mark and the sidebar's Needs you count come from the
  Session summaries, and a waiting confirmation doesn't change them yet. A
  confirmation in a Workspace off screen shows only once the user opens it.
- Approve and Decline aren't in the command table, just as the approval
  card's Allow and Deny aren't: they act on the card in view and have no
  menu place.
