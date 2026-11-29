# Marks and edges take the ring's cut of the accent

`theme::accent` drew fills and small marks alike. On a popover a mark in it falls under the 3:1 a graphic needs: Ensemblr's dark fill reads at 2.83:1 (2.89:1 before ADR 0214) and Concierge's light amber at 2.50:1. Eight places draw a mark or an edge in it, several on popovers: a running row's dot in a menu, the model picker's keyboard edge and its tab's edge, the composer's drop outline, a picked onboarding card's border and check, a selected row's bar, the timeline rail's current tick, and the context ring once the window is mostly full.

## Decision

**Marks and edges take `theme::accent_mark`, the theme's `ring` colour, in both apps.** `focus_rings_and_marks_stand_out` already holds the ring at 3:1 on every surface in both looks, the popover included. `theme::accent` stays for fills: the primary action, the selection and a lit toggle's tint.

| | Light | Dark |
| --- | --- | --- |
| Ensemblr's marks | `#0963c4`, the fill as before, 5.74:1 on a popover | `#5b98df`, the text cut, 4.85:1 |
| Concierge's marks | `#cf7225` in place of `#e88c3b`, 3.39:1 | `#e8893a`, as good as unchanged, 5.59:1 |

## Considered options

- **`theme::accent_text`.** Concierge's light text cut, `#9a5218`, is browner than its ring, for a mark that needs only 3:1.
- **Change `theme::accent` itself.** The fills would follow, the lit toggle's tint among them, which its contrast test models on the fill.
- **Fix only the marks on popovers.** The same running dot would then differ between a menu and the sidebar.

## Consequences

- In Ensemblr's dark mode the marks are a lighter blue than the buttons, as the links already are.
- Concierge's marks are a shade deeper in light mode.
- Snapshots with these marks change in both apps.
