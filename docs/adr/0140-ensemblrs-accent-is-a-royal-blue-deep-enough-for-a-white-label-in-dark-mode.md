# Ensemblr's accent is a royal blue, deep enough for a white label in dark mode

> Amended by ADR 0214: the default accent is the azure `#0963c4` in light and `#146cd1` in dark. The two cuts and the derived steps below still hold.
>
> Amended by ADR 0215: marks and edges take the ring's cut, not the fill.

ADR 0136 made Ensemblr's accent one blue that follows the colour-blind palette: `#2160d0` in light and `#5c9cf5` in dark. The owner found it washed out, the dark one most of all: a pale blue fill under a near-black label reads as pastel, and its chroma (OKLCH 0.148) is lower than the mark's own blues. The brand guide calls its accent value a stand-in, so the app may choose its own within the mark's family.

## Decision

**With the default palette, Ensemblr's accent is `#2357dc` in light and `#2862f7` in dark** (OKLCH 0.51 0.21 264 and 0.555 0.23 264). Both sit in hue between the mark's accent `#5c9cf5` and its ultramarine `#3f5ee8`, so the primary action reads as the same family as the app icon.

**A dark-mode accent deep enough to take a white label is drawn in two cuts.** `Palette::paint_accent` checks the fill: when white reads on it at 4.5:1, the fill carries the primary action, the selection and the tints, and a cut 30% toward white draws the text, the ring, the caret, the drag border, the links and the info colour, which have to read on the dark surfaces. The info pill then takes a near-black label, as Ensemblr's other dark status fills do, and the info toast's icon reads at 5.1:1 on a popover instead of 3.05:1. A lighter blue, such as the colour-blind palettes' dark ones, keeps ADR 0136's single cut and the near-black label. The label is chosen per fill, so `primary.foreground` and `info.foreground` are now accent keys.

**Accent text is `link.active`.** `theme::accent_text` returns it for Ensemblr, so the icon of a lit Plan or AFK toggle uses the text cut on the fill's tint.

**The steps are derived as before.** Light: hover and pressed 10% and 20% toward black, link hover 20% toward black. Deep dark: hover 6% toward white, so the white label still reads, pressed 15% toward black, link hover 45% toward white.

**Only Ensemblr's default accent changes.** The colour-blind palettes keep their own blues (ADR 0136) and pass every floor below with the label chosen per fill. The default palette's shared blue, `#2160d0` and `#5c9cf5`, stays as the info colour Concierge's toasts and notices draw; `Palette::accent` holds Ensemblr's value apart from it.

| | Light | Dark |
| --- | --- | --- |
| Fill | `#2357dc` | `#2862f7` |
| Hover, pressed | `#1f4ec6`, `#1c46b0` | `#356bf7`, `#2253d2` |
| Label on fill, hover, pressed | white, 6.06:1 or more | white, 4.57:1 or more |
| Text, ring, caret, link | `#2357dc`, 4.90:1 or more on every surface | `#6991f9`, 4.58:1 or more on every surface |
| Lit toggle icon on its tint | 3.40:1 or more | 3.68:1 or more |
| Fill as a mark on the panel and the chrome | 5.36:1 | 3.42:1 |

## Considered options

- **A brighter single blue in dark mode**, `#5a93fe` or `#3f94ff` with the near-black label. Chroma rises to 0.17 or 0.18, but the label stays dark, so the button keeps the pastel look the owner objected to.
- **The mark's ultramarine `#3f5ee8` as the dark fill**, with `#304de0` in light. It matches the mark exactly but leans toward indigo, and its text cut `#798eef` reads lavender beside the yellow attention colour.
- **A calmer deep fill, `#2b68e1`.** It passes every floor, with a 4.53:1 margin on its hover label, but next to the mark it looks greyer than `#2862f7` does.
- **A saturated azure at the edge of sRGB**, such as `#0055fc` in light. It reads as neon.

## Consequences

- Every Ensemblr snapshot with an accent changes. Nothing in Concierge does.
- The contrast tests now also check Ensemblr's links and ring on the wells, the hover step and the chrome, the info pill's label, and the lit toggle's icon on its 14%, 20% and 26% tints, in both modes, every palette and both contrast levels.
- ADR 0136 stands, except that Ensemblr's default accent is no longer the palette's needs-you blue and a deep dark accent takes two cuts.
