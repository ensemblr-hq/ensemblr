# State marks are icons from the shared set

Amended by ADR 0148: the Board's columns and issue states share one set of marks, with In progress in attention yellow and In review in green. Agent, Task and Workspace marks keep the colours below. Amended by ADR 0159: a Workspace's git mark takes the PR band's colour, so checks running is attention yellow, ready to merge is green, and a conflict joins failing checks in red. Amended by ADR 0165: merged is purple, and a conflict draws a merge conflict icon.

ADR 0119 drew state as abstract shapes: a hollow ring for idle, a diamond for needs you, a triangle for failed. In use the ring read as random, and the diamond and triangle had to be learned. The marks are now icons from the shared Lucide set, at the same 12 px, drawn by `ensemblr_ui::status_mark` for both apps. Shape first still holds: each icon is told apart by its outline alone, and the colour-blind palettes still move the hues. This replaces ADR 0119's "State is a shape first" section; the rest of 0119 stands.

## Decision

**Needs you is yellow in both apps.** Yellow is the colour people already read as "look at this", and it belongs to neither app's accent, so Ensemblr's blue stays for focus, selection and primary actions and Concierge's amber for its own. The colour is one shared token, `attention`, in `ensemblr-ui`'s palettes. Light mode takes a deep amber-yellow (`#8a6a00`, `#6b5200` for text such as the Needs you count) and dark a bright yellow (`#f2c230`), so the mark holds 3:1 and its text 4.5:1 on every surface in both looks, every palette and both contrasts. Its hue sits near pure yellow, away from Concierge's orange amber. The tritan palette keeps the yellow. The red-green palette moves it to magenta (`#a03c8c`, `#8c3079` for text, `#f093dc` in dark), because that palette's failed is orange and a yellow would look the same to its viewers. A test simulates each palette's viewers and holds attention apart from failed and from the working mark's ink. The tray glyph turns the same yellow while an agent waits.

**The rest stays quiet.** Most marks are muted ink, and the palette's red is only for failures. A finished mark is muted, not green.

**Agent and Task states**, in both apps:

| State | Icon | Colour |
| --- | --- | --- |
| Needs you: approval, question, plan to review, password | bell | attention yellow |
| Working | the turning spinner | ink |
| Failed turn or failed build | crossed circle | red |
| Stopped by the user | circle with a square | muted |
| Refused tool call | slashed circle | muted |
| Finished | check | muted |
| Not started, not installed | dashed circle | muted |
| Offline or signed out of Sync | crossed cloud | muted |

An idle Task in Concierge shows no mark. A Task at work on another Machine shows the spinner, muted.

**An Ensemblr Workspace at rest shows its git state:**

| State | Icon | Colour |
| --- | --- | --- |
| No pull request yet | branch | muted |
| Draft pull request | pull request with a dashed stem | muted |
| Pull request open, checks running or passed | pull request | muted |
| Pull request open, a check failed | crossed circle | red |
| Pull request ready to merge | pull request with a check for its base | attention yellow |
| Merged | merge | muted |
| Closed without merging | pull request with a cross | muted |
| Archived with nothing to ship | check | muted |

Ready to merge keeps a pull request icon of its own instead of the bell, so the bell always means an agent is waiting.

**Precedence.** A Workspace shows one mark: needs you, then working, then a failed or stopped turn, then its git state. A finished, unread turn shows the git state, since unread is already the name's weight. A merged or closed pull request still shows on an archived Workspace.

**Every mark has a tooltip** that names the state, such as "Pull request #93 open · checks failing". The tooltip is also the mark's label, since GPUI has no accessibility tree yet. The daemon sends the pull request's number beside its pill; a summary from an older daemon reads without it and the tooltip leaves the number out.

**No view draws a mark of its own.** A source scan in each app fails when a view uses one of the state icons outside the shared part.

The tray menus are native and have no icon slot, so they still list Workspaces by name only.
