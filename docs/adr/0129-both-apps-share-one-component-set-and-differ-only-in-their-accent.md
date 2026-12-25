# Both apps share one component set and differ only in their accent

Status: ADR 0161 raises the working marks from 8 to 30 frames a second, still in step. The rest stands.

ADR 0119 made Concierge's look the family baseline but kept colour off Ensemblr's chrome, and the two apps still draw many of the same things twice: spinners and state marks, menus, dialogs, tooltips, focus rings, notices, cards, headings, pills and the sizes and spacing between them. The owner wants Concierge and Ensemblr to read as one product family that a user can tell apart at a glance, so the parts themselves have to be one set, and the colour is what tells the apps apart.

## Decision

**One component set, in `ensemblr-ui`.** Every element both apps draw lives once in `crates/ensemblr-ui`: the state marks and the working spinner (ADR 0119's shapes, at 8 frames a second, in step), buttons and their one size scale (32 px, or 28 px dense, nothing smaller), menus and their widths, dialogs, tooltips, the keyboard's focus ring and Tab order, notices and strips, cards, headings, pills and key caps, radii, spacing and the type scale. Each app draws through them. Where one app has a better version of a part, it moves into `ensemblr-ui` and the other app's copy goes; neither app keeps a fork.

The card of the agent's Questions is one of these parts, with its keyboard, its drafts and the sending of an answer: an app says which Questions wait and carries the answer, and the only setting is whether the card sits in a window or in a panel, which keeps Esc for itself.

**The accent is a theme token, and it is the only difference.** Concierge's accent is the amber of its mark. Ensemblr's is a blue, chosen in its own design work. The accent covers the same keys in both apps: the primary action, the current selection, the focus ring, links, the caret and text selection, and the "needs you" state. Everything else in the two themes is the same: the warm neutrals, surfaces, borders, the status hues for failed and finished, and the colour-blind palettes.

**"An agent needs you" stays distinct by shape first.** With blue now Ensemblr's accent everywhere, colour alone no longer singles out a waiting agent. The diamond of ADR 0119 does: a waiting Task, Workspace or card carries the needs-you mark, the accent-edged attention card holds the question, and a row shows its most urgent mark. Ensemblr's own design work may add more, such as a stronger fill or motion for the needs-you mark, within this component set.

This supersedes ADR 0119's "One hue, one meaning" section. The rest of ADR 0119 stands: the frame and blur, the tint floors, state as a shape first, the 8 frames a second working marks and the minimum window.

## Considered options

- **The accent as the needs-you colour only, with ring, links, selection and primary actions in ink in both apps.** ADR 0119's rule would hold, but Concierge would lose the amber on its primary actions and selection that its owner asked to keep, and Ensemblr would have no colour that says which app is open.
- **Each app keeps its own parts and shares only the theme.** That is how the two apps drifted: two spinners at different speeds, two focus rings, two state vocabularies, five copies of the status dot.

## Consequences

- Concierge moves onto the shared state marks and spinner, so its sidebar and title bar marks change shape to ADR 0119's.
- Ensemblr's theme takes the accent on the keys above, which ADR 0119 kept in ink. Its blue and its needs-you treatment are Ensemblr's design work, not Concierge's.
- A test pins that the two themes differ only in the accent keys.
- A shared change is checked against both apps' snapshots.
