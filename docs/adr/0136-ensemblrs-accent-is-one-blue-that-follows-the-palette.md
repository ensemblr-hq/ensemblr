# Ensemblr's accent is one blue that follows the colour-blind palette

ADR 0140 gives Ensemblr's default accent its own values, `#2357dc` and `#2862f7` (`#0963c4` and `#146cd1` since ADR 0214), apart from the palette's blue below, and draws a dark-mode accent that takes a white label in two cuts.

ADR 0129 gave each app one accent on the shared component set and left Ensemblr's to its own design work. Until now Ensemblr kept ink on the keys the accent covers (the ring, the primary action, links, the caret, text selection, the active table row, progress, drag and drop) and used blue only for "needs you".

## Decision

Ensemblr's accent is the needs-you blue of the palette in use. With the default palette it is `#2160d0` in light and `#5c9cf5` in dark.

- Light `#2160d0` takes white labels at 5.8:1 and reads as text at 4.6:1 or more on every light surface, the hover step included. It replaces the design language's `#1d5fbf`, which was a duller navy.
- Dark `#5c9cf5` takes the near-black label `#161514` at 6.5:1 and reads at 4.8:1 or more on every dark surface.
- Each colour-blind palette's own needs-you blue becomes the accent while that palette is on, so the ring, the primary action and the selection change with the marks. `Palette::paint_accent` derives every accent key from that one blue: the hover and pressed steps, the link colours and the translucent tints. The theme file holds the default palette's values, and a test pins that the two agree.
- Every other key matches Concierge's theme. The one exception is the dark labels on Ensemblr's dark-mode status fills, which reach 4.5:1 where Concierge's light labels don't.

An agent that needs the user stays distinct by the diamond (ADR 0119, 0129) and by the accent-edged attention card. Blue alone no longer marks it.

## Consequences

- The contrast tests (4.5:1 for text, 3:1 for rings and marks) run over both looks, every palette and both contrast settings.
- Ensemblr's primary buttons, focus rings, links and selections turn blue, so every Ensemblr snapshot changes.
