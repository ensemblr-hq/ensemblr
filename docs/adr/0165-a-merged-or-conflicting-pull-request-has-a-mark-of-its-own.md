# A merged or conflicting pull request has a mark of its own

Amends ADR 0159's table of Workspace git marks, which amended ADR 0138's.

ADR 0159 gave a Workspace's git mark the PR band's colour for the same state, with two exceptions the owner has now reported. A merged pull request's band is purple, but its mark stayed muted, so the row read as an open or closed pull request at a glance. A pull request that conflicts with its base drew the crossed circle, the icon a failed turn also draws, so a red mark on a row didn't say whether the agent or the pull request needed attention.

## Decision

**A merged pull request's mark is the merge icon in the band's merged purple** (`theme::hues().merged`), through a new `Tone::Merged` in `ensemblr-ui`'s `status_mark`. It stays purple once the Workspace is archived, as the mark itself already did.

**A conflicting pull request's mark is Lucide's merge conflict icon in red**, a new `Shape::Conflict`. Only the pull request draws it, so no other state shares its outline.

**A failing check keeps the crossed circle in red.** GitHub draws a failed check the same way, and the mark's tooltip says which it is.

The rest of ADR 0159's table stands. A row still shows only what GitHub knows: uncommitted files, unpushed commits and conflicts found in the worktree show in the band and not on the row, for the cost ADR 0159 gives.

| State | Icon | Colour |
| --- | --- | --- |
| No pull request yet | branch | muted |
| Draft pull request | pull request with a dashed stem | muted |
| Pull request open | pull request | muted |
| Checks running | pull request | attention yellow |
| A check failed | crossed circle | red |
| Conflicts with its base | merge conflict | red |
| Ready to merge | pull request with a check for its base | green |
| Merged | merge | purple |
| Closed without merging | pull request with a cross | muted |
| Archived with nothing to ship | check | muted |

## Considered options

- **The pull request icon in red for both a failing check and a conflict.** Open, checks running and failing would then share one outline told apart by colour alone, which ADR 0138 rules out for the colour-blind palettes.
- **Keep merged muted.** It is what ADR 0159 chose, and it is what the owner reported as wrong.

## Consequences

- `ensemblr_ui::status_mark::Shape` has fifteen shapes and `Tone` has a variant more; both apps share them, and Concierge uses neither new one.
- A failed turn's crossed circle and a failing check's still look alike; the tooltip tells them apart.
