# Ensemblr's accent is an azure

ADR 0140 set Ensemblr's default accent to a royal blue, `#2357dc` in light and `#2862f7` in dark, at OKLCH hue 264. Beside the two-line e (ADR 0213) it leans violet. The owner asked for a more azure blue.

## Decision

**With the default palette, Ensemblr's accent is `#0963c4` in light and `#146cd1` in dark** (OKLCH 0.51 0.169 256 and 0.541 0.174 256). Hue 256 is azure's, the hue of `#007fff`, and sits between the mark's sky and its arc.

**ADR 0140's mechanics stay.** The dark fill still takes a white label, so it draws in two cuts: the fill carries the primary action, the selection and the tints, and a cut 30% toward white draws the text, the ring, the caret, the links and the info colour. The light steps and the dark steps are derived as before. Only the two values change.

| | Light | Dark |
| --- | --- | --- |
| Fill | `#0963c4` | `#146cd1` |
| Hover, pressed | `#0859b0`, `#074f9d` | `#2275d4`, `#115cb2` |
| Label on fill, hover, pressed | white, 5.84:1 or more | white, 4.60:1 or more |
| Text, ring, caret, link | `#0963c4`, 4.73:1 or more on every surface | `#5b98df`, 4.57:1 or more on every surface |
| Marks and edges (ADR 0215) | `#0963c4`, 5.74:1 on a popover | `#5b98df`, 4.85:1 on a popover |

The colour-blind palettes keep their own blues (ADR 0136). The shared info blue, `#2160d0` and `#5c9cf5`, stays Concierge's. The Ensemblr Bridge's lit e in Concierge (ADR 0186) takes the new light accent through `theme::ensemblr_mark`, and in dark mode keeps `#5c9cf5`, already an azure at hue 257.

## Considered options

- **Hue 259, `#085ed1` and `#0a66e1`.** It's brighter, but close enough to the old blue that the change hardly shows.
- **Hue 253, `#0a66ba` and `#0c6fc9`.** At the depth a white label needs, it turns steel grey and leans cyan.
- **A lighter azure such as `#007fff`.** White reads on it at 3.8:1, so the dark fill would go back to the near-black label ADR 0140 moved away from.

## Consequences

- At this depth sRGB holds less chroma at hue 256 than at 264, so the fills are a little less saturated (0.17 against 0.21 to 0.23).
- Every Ensemblr snapshot with an accent changes. Nothing in Concierge changes except the Bridge's lit e in light mode.
- ADR 0140 stands, except for its two values and its table.
