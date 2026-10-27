# Linear (phase 14, part B)

The Linear surface, its account rows, and a Workspace's linked-issue label.
The shared tokens and component states come from
[`../design-language.md`](../design-language.md) (ADR 0119). This note records
what these views decide. The code lives under
`apps/ensemblr/crates/ensemblr-app/src/{model,state,ui,strings}`; its scenes are
in `ui/snapshots/integrations_linear.rs`.

## What the surface answers

The list answers “what is active across the Linear organizations connected on
this Machine?” Its detail answers “what is this issue asking for, and where
does it stand?” The editor is a rail rather than a mode that replaces the
detail, so the source remains visible while a field changes.

The surface uses the app's achromatic-ledger direction. Organization, project,
state, and priority are compact facts rather than colored decoration. The only
strong color remains the existing Needs-you signal elsewhere in the shell.

## Layout

The existing title band and sidebar remain in place. The centre has a 44 px
filter strip, then three columns:

- a 318 px virtualized issue list;
- a flexible detail pane with the Markdown description, image fallback, and
  read-only comments;
- a 272 px editor rail when editing.

At the 960 px minimum, opening the editor yields the issue list's column to
keep the detail readable beside the rail; it returns from 1280 px upward.
Without the editor, the list and detail remain side by side. Rows are 66 px.
A narrow first column holds the state and project,
which makes each sorted group visible; the rest holds the identifier,
organization, and one title line. A row does not try to carry every Linear
field.

The detail gives the issue title the only large type on the surface. Markdown
uses the same renderer as the chat timeline. An image that cannot be fetched
keeps its place as an outlined “Linear image” fallback, so a signed URL or a
failed request never leaves a broken browser glyph.

## Filters and edits

Filters belong to the Linear view, separate from the Board and issue picker.
The current account, team, scope, and assignee choices persist with app view
state; Reset filters restores the bounded recent window. The daemon returns a
merged list and names any account it had to leave out.

Each editor interaction sends one `LinearUpdateIssue`. The model applies the
single field first, keeps the previous detail, and restores it if the daemon
refuses. Comments stay read-only in this phase.

## Accounts and onboarding

Settings → Integrations has one row per organization, including the viewer and
whether it needs a new sign-in. Reconnect starts OAuth again. Disconnect opens
a 440 px confirmation that says the local token and cached issues will be
removed. Connect is disabled only when the build and config provide no OAuth
client id, with the remedy written beside it.

The onboarding step uses the same Connect action. It remains optional and says
that the account can be added later in Settings.

## Linked issues

A Workspace created from an issue gets a small link control in the title band:
source glyph, identifier, and the full `identifier · title` in its tooltip.
Linear issues open this surface on the matching organization and issue. GitHub
and other web issues open their recorded URL. With no issue, no space is
reserved.

## Taste review

The app-screen review used Ensemblr's established style seed, 799828888, and
the achromatic-ledger direction.

1. The first list rows carried state, priority, assignee, project, and
   organization at equal weight. The final row puts state and project in a
   narrow grouping column, then keeps identifier, organization, and title in
   the main column; the detail carries the rest.
2. An early editor replaced the detail, which made changes hard to check. It
   became a right rail and leaves the issue in view.
3. Organization colors made the list look like a dashboard legend. Neutral
   tags now keep color available for states that require attention.
4. The image fallback originally collapsed to alt text and changed the detail's
   geometry. It now keeps a bounded outlined placeholder.
5. Disconnect was a destructive text button in the row. It now opens an
   explicit confirmation naming what leaves this Machine.

## Scenes

`linear-view`, `linear-editor`, `integrations-linear-confirm`, and
`workspace-linked-issue` run through the central deterministic harness at all
five sizes, light and dark, with Linux and Mac chrome. The Linear view fixture
uses two organizations, including one that requires reconnecting, and an image
placeholder. The Integrations fixture also supplies an unavailable keyring so
part A's keyring section and this part's account rows compose in one scene.
