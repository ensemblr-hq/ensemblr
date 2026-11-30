# Ensemblr takes the 2026-11 brand as its identity

Amended by ADR 0219, which sets the minimum macOS version for the app and its icon to 14.

> Amended by ADR 0186: Concierge draws the symbolic e as its Ensemblr Bridge's icon: alone on the composer's button, beside the name on a Project's tab and in Settings' list.
>
> Amended by ADR 0213: the app icon, the title band's coloured e and the 48 px tray glyph draw the two-line e. The three-line e is no longer used.

ADR 0128 kept 0.2's identity: the dot-matrix E app icon, a dot-matrix wordmark drawn in the theme's ink, and the same E in the title band and the tray. The owner has since made a new identity for Ensemblr, delivered as a brand guide and kit dated 6 November 2026: a lowercase e drawn as three lines that run side by side, a wordmark sliced into three blues, an app icon, and a one-colour symbolic e for trays and menu bars. This replaces 0128's identity. Its welcome screen stays.

## Decision

**The app icon is the kit's three-line e, built with Icon Composer.** `packaging/macos/ensemblr/Ensemblr.icon` holds the navy ground and the mark's three lines as three layers, as the guide asks, so the system's glass separates them. The dark appearance takes a black ground. `ensemblr-bundle.sh` compiles it with `actool` into `Assets.car`, which macOS 26 draws in its default, dark, clear and tinted appearances, and `Ensemblr.icns`, which macOS 15 reads. Linux installs the kit's hand-drawn small sizes (the whole-pixel 16 and 32, the two-line drawing at 24, 48 and 64) and its 1024 render at 128 and up, as PNGs only.

**The tray and the title band draw the symbolic e.** The tray takes the kit's hand-drawn glyph whose size fits the panel and draws it unscaled: the two-line 32 in the macOS menu bar, still a template image; the solid open e on a 16 px panel; three lines at 48. The title band, and the Fake harness, draw the two-line symbolic SVG in the theme's ink.

**The e and the name never stand together.** Superseded for the Main window's title band by ADR 0166: every screen now shows its e, including beside "Ensemblr" and over onboarding. The hero wordmark rule below still holds. The owner's rule: the e mark and the "ensemblr" wordmark or name are never set next to each other, stacked or side by side. Where the name shows, it stands alone; the mark stands alone only where there is no name: the app icon, the tray and menu bar glyph, and small slots. The title band drops its e while it reads "Ensemblr", and keeps it beside a Project, a Workspace or a view's name. The kit's lockups aren't used.

**The welcome screen and onboarding show the wordmark alone**, at the hero size, 64 px tall, in the dark ground's blues or the paper's. The kit sets the wordmark in a face the app doesn't ship (TeX Gyre Adventor, a stand-in until custom lettering), so both pieces are the kit's renders, one each at 1x, 2x and 3x, drawn at exactly their size. They hold still: the dot matrix's twinkle goes with it.

**No CRT glow.** Superseded by ADR 0149: the dark wordmark now wears the bloom and scanlines on a clear ground, one render per quarter scale step, each drawn 1:1. The guide allows a blue bloom and scanlines on the welcome screen's wordmark. Its pre-rendered picture brings its own near-black ground, which shows as a box on the app's dark grey, and its 3 px scanlines beat when the picture is scaled to the window. GPUI has no shader to draw them live. The wordmark stays flat.

**No brand colour on the chrome still holds** (ADR 0119). The three blues appear only in the app icon, the mark and the wordmark.

## Considered options

- **Keep 0.2's identity.** The owner replaced it.
- **One .icns from the kit's PNGs.** Without appearances macOS 26 can't draw the dark, clear or tinted icon, and the kit's 1024 render bleeds to the edge where macOS expects a margin.
- **The CRT wordmark, live or pre-rendered.** See above; ADR 0149 takes the pre-rendered one.
- **The guide's stacked lockup on the welcome screen.** It sets the e above the name, which the owner's rule rules out.

## Consequences

- ADR 0128's welcome-screen decision stands, with the wordmark in place of the dot-matrix one. Its identity decisions are superseded.
- Icon Composer takes no drawing per size, so on macOS the system draws the small sizes from the three-line layers. The guide marks those sizes as needing a macOS check.
- The welcome screen draws once and no longer redraws three times a second.
- `packaging/linux/dev.soldunov.ensemblr.svg` and `ui::wordmark` are gone.
