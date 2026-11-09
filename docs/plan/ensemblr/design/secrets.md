# Secret storage and Infisical (phase 14, part A)

The two views phase 14 adds are Settings → Integrations, which owns this
Machine's secret storage and Infisical Machine Identities, and Repository →
Secrets, which owns one repository's Infisical link and Secret rows. The
tokens, type and component states remain those in
[`../design-language.md`](../design-language.md) (ADR 0119). This note records
the information order, the safety rules visible in the interface and the
phase's taste review.

The code is in `apps/ensemblr/crates/ensemblr-app`: the views are
`ui/integrations/secrets.rs` and `ui/settings/repo/secrets.rs`, their state is
in `state/secrets.rs`, their plain data is in `model/secrets.rs`, and the
scenes are in `ui/snapshots/integrations_secrets.rs`.

## What each view answers

Settings → Integrations answers two questions in order: where will this
Machine keep credentials, and which Infisical Machine Identities can it use?
The storage row comes first because adding an identity cannot finish without
a store. Each identity then shows its local name, instance, client ID and
last connection result. The client secret never returns to this view.

Repository → Secrets answers which external values a Workspace will receive
when a terminal or script starts, then which local Secret rows add to that
environment. Its Infisical link comes first. The local rows follow in a
separate section with an App, Repository or Workspace scope picker.

Both views use Settings' existing sections and rows. There are no dashboard
figures, status tiles or extra cards. Colour appears only in an error alert;
the selected controls and primary Save button use the existing neutral theme.

## Secret storage

The storage row names the active store as System keyring, Encrypted file
(weaker), Memory only or Unavailable. Its description says that credentials
and Secret rows stay on this computer.

When the system keyring is unavailable, the row offers Use encrypted file…
and explains the consequence in plain language: the file is encrypted, but
its key is stored beside it, so someone who can read both files can recover
the secrets. The first click arms the action and changes its label to Confirm
weaker storage. The second click accepts it. No dialog or error uses the
secret itself as evidence.

Memory only is shown as a state, not as a durable choice in Settings. It is
used by tests and configurations that deliberately start without persistent
credentials.

## Machine Identities

Each identity is a settings row:

- its local label is the row title;
- its instance and client ID are secondary text;
- Connected, Client credentials refused, Instance unreachable, Keyring
  unavailable or Client secret missing appears below the row, as the last
  login went, whether a check, a launch or the project picker asked for it;
  the last two mean the keyring, not Infisical, stopped it;
- Re-check repeats authentication without asking for a new client secret;
- Remove becomes Confirm remove on its first click, and only the second click
  forgets that same identity.

Add Machine Identity opens a 560 px dialog. Its fields are Name, Instance,
Client ID and Client secret. The instance starts at the US cloud address; a
line in the dialog also gives the EU address and says that an HTTPS custom
instance is accepted. The secret field is masked. After Add, the value leaves
the form in one request and the dialog closes. Reopening the dialog produces
an empty secret field.

The row controls wrap below their text at narrow widths. Identity names and
connection states keep the same reading order when that happens.

## The Infisical link

The link section begins with a named Workspace. Saving writes through that
Workspace, so a user with several Workspaces in one Project can see which
checkout receives the setting. The next rows choose an Infisical project,
environment and path. Project choices include the Machine Identity as their
secondary line. The path defaults to `/`, which means the environment's root
folder. When one identity cannot list its projects, the picker keeps the other
projects and names the missing identity and its public failure state above the
rows.

The origin sits beside the project as Detected from `.infisical.json` or
Saved in `.ensemblr/settings.toml`. A detected link has Dismiss next to Save
link. Dismiss affects this Machine's detected copy; Save writes the selected
link to the repository settings through the named Workspace.

The identity chooser appears only when more than one local Machine Identity
matches the link's Infisical instance. A unique match needs no extra control.
No match is reported by the daemon's ordinary error state.

Resolved names appear as read-only masked chips. Their values are absent from
the response and cannot be revealed from the pane. The line under them states
that values never return to the app.

## Secret rows

The scope picker is the first row. Its choices say exactly where a row
applies:

- App: every Project and Workspace on this computer;
- Repository: every Workspace in this Project;
- Workspace: only the selected Workspace.

Saved rows show the variable name followed by a fixed eight-dot mask. The
mask does not encode the value's length. The secondary line says that the
value stays hidden. Timestamps are deliberately omitted from this working
view because they do not help the common action, which is replacing a value.

The add row has a variable-name field, a masked New value field and Add.
Using an existing name replaces its value. A stored value never fills either
field after the request returns.

Delete is also a two-click action. Its first click changes the selected row's
button to Confirm delete; the second click deletes that row in the current
scope. Changing scope cancels the pending confirmation. Button identifiers
use row positions rather than Secret-row names, so UI diagnostics do not gain
another copy of a name.

## Failure and loading states

Requests disable the controls that would conflict with them. A failure stays
inside the affected pane, above its sections, with the daemon's public error
text. Service response bodies and credentials are never shown. When no
Project is selected, Repository → Secrets asks the user to choose a Project
instead of drawing an empty editor.

The first load keeps the existing Settings frame. It does not add a full
screen loading state or move the navigation.

## Narrow widths and keyboard use

Settings' shared row lays its control below the words when both no longer
fit. The button groups and the pair of Secret-row inputs wrap as groups, so a
button cannot paint over the pane beside it. Fields cap at 260 px and at the
available pane width.

Every action is a labelled Button and every value entry is an Input with a
visible row label. The interface does not rely on colour to distinguish a
connected identity from one that failed. Destructive actions require a
second activation on the named row.

## Scenes

`integrations-secrets` shows an unavailable keyring and its weaker-store
choice, one connected identity and one identity whose credentials were
refused. `repo-secrets-detected` shows a detected link and the text explaining
what Save writes. `repo-secrets-committed-ambiguous` shows a committed link,
two matching identities, two resolved names and repository-scoped Secret
rows. Both repository scenes also show one identity whose project listing was
narrowed. All three use the real Settings route and the shared Main window.

The scenes cover all five standard sizes, both modes and Linux and Mac
chrome. Their fixture freezes time and contains names only; no fixture value
can enter the app model. The normal snapshot runner draws each scene twice
and compares the bytes.

## Taste review

The `design-taste-frontend` app-screen rules were applied to the existing
Ensemblr design language, whose achromatic-ledger direction, Concierge
palette and type stay fixed. This phase adds settings views, so it uses the
existing Settings rows instead of dealing a new shell or style.

The static review found and changed four things:

1. The first Secret-row list exposed raw RFC 3339 timestamps. They competed
   with the row's only useful fact, that the value is stored but hidden. The
   rows now state that fact directly.
2. Delete acted on one click. It now requires a second click on the same row,
   and a scope change cancels the confirmation.
3. The add controls and action groups could overflow a narrow pane because
   GPUI rows do not wrap their own children. Those groups now wrap while the
   shared Settings row keeps its label and control order.
4. A single global Accounts panel could attach a later window to an earlier
   app model. Panels are now retained per App entity and stale ones are
   discarded.

Kept after review: Secret storage before identities, the Infisical link
before local rows, one primary action in each view, neutral chrome, names
masked wherever they represent stored values, and the identity chooser only
for an ambiguous match.

No GPUI screenshots were captured during this pass because the build host was
below the project's free-space floor. The deterministic scenes are present
for the next `just ui-snapshots` run; this note does not claim a visual check
that was not run.
