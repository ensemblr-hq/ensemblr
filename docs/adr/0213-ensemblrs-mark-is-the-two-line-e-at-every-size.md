# Ensemblr's mark is the two-line e at every size

ADR 0137 took the 2026-11 kit's three-line e for the app icon, the title band's coloured e and the 48 px tray glyph, and kept the kit's two-line drawing for the symbolic mark and the small sizes. So Ensemblr showed two versions of its mark. The owner finds the two-line e reads better in most places and asked for it everywhere.

## Decision

**The mark is the symbolic two-line e at every size**: an inner e and an outer arc, the two paths of `crates/ensemblr-ui/assets/icons/ensemblr.svg`, stroked 24 wide in its 280 box. The coloured versions paint the inner e in sky and the arc in ultramarine, as the kit's 24 to 64 px icons do.

**The app icon has two layers.** `packaging/macos/ensemblr/Ensemblr.icon` holds `sky.svg`, the inner e in `#a6d8ff`, over `ultramarine.svg`, the arc in `#3f5ee8`, placed where the kit's three layers sat: the mark's box 761.6 wide at 131.2 on the 1024 canvas. The middle line's layer, `accent.svg` in `#5c9cf5`, is gone. The grounds stay: navy, and black in the dark appearance.

**Linux draws the same e at 128 px and up.** `packaging/linux/ensemblr-icons/128.png`, `256.png` and `512.png` are the two layers drawn on the kit's ground. The kit's hand-drawn small sizes stay: two lines at 24, 48 and 64, whole pixels at 32, and the solid e at 16. About in Settings shows the 256.

**The title band's coloured e is the two-line e**, at 18 px with renders at 1x, 2x and 3x: sky and ultramarine on the dark theme, `#2f7fd0` and `#1b2f8f`, the light kit mark's inner and outer blues, on the light one.

**The 48 px tray glyph is the two-line e in whole pixels.** The 16, 24 and 32 glyphs stay as drawn.

Concierge's Ensemblr Bridge already draws the symbolic SVG (ADR 0186), so it keeps its icon. The wordmark keeps its three bands, which belong to the lettering.

## Considered options

- **Keep the three-line e for the large sizes.** That keeps two versions of one mark, which is what the owner asked to end.
- **Thin the two lines to the three-line e's weight at large sizes.** The icon would then differ from the small sizes and the symbolic mark in weight; one stroke at every size keeps them one drawing.
- **Scale the kit's 64 px drawing up.** Its pixels blur past 64.

## Consequences

- The coloured e, the 48 px tray glyph and the Linux icons from 128 up are drawn from the symbolic SVG, no longer taken from the kit's renders.
- macOS 26 separates two layers in its glass instead of three. The default, dark, clear and tinted icons need a look on a Mac after `just ensemblr-bundle`.
- `packaging/macos/tests/ensemblr.sh` checks that the icon names two layers.
- ADR 0137 stands, except for which e the app icon, the title band and the 48 px tray glyph draw.
