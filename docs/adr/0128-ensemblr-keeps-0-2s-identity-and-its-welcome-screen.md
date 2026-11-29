# Ensemblr keeps 0.2's identity and its welcome screen

Identity superseded by ADR 0137. Ensemblr now wears the 2026-11 brand: the e as its app icon, tray glyph and title-band mark (the two-line e since ADR 0213), and the banded wordmark on the welcome screen. The welcome screen's layout below still holds. The text below is kept as the record of the earlier decision.

The user's first QA pass on the new Ensemblr asked for the existing Ensemblr's identity: its app icon and its wordmark. It also asked for the welcome screen 0.2 opened on, with its three ways to add a project, in place of the one sentence the centre showed ("Choose a workspace in the sidebar."). ADR 0103 keeps agents out of 0.2's `src/` and `resources/`, and ADR 0116 says no layout comes from 0.2's UI. Neither covered a product's identity, so this decides it.

## Decision

**The identity carries over as files.** 0.2's app icon, a dot-matrix E with a cyan and red fringe on a black squircle, is copied from `apps/desktop/assets/` in `ensemblr-hq/ensemblr`, which ADR 0103 doesn't close: `icon.svg` becomes `packaging/linux/dev.soldunov.ensemblr.svg`, the master the Mac bundle renders, and the PNG ladder becomes `packaging/linux/ensemblr-icons/`. Agents may read that folder for brand assets. `src/` and `resources/` stay closed.

**Linux installs the raster sizes only.** The SVG clips and blurs its glow, which Qt's SVG renderer drops, so KDE would draw a scalable icon wrong. `nix/ensemblr.nix` installs the PNGs under `hicolor/<size>x<size>/apps/` and no scalable icon, as 0.2's AppImage did.

**The wordmark is redrawn, not copied.** ENSEMBLR in a five-by-seven dot matrix, read off 0.2's README wordmark, is drawn by `ensemblr-app`'s `ui::wordmark` as rounded squares in the theme's ink, so it follows light and dark and stays sharp at any scale. A few cells dim and come back, one step every 320 ms, only while the wordmark is on screen, and not at all under a frozen clock. The same E is the title band's mark and the tray's glyph, replacing the worktree fork.

**No brand colour on the chrome still holds** (ADR 0119). The icon's cyan and red live in the app icon only; in the window the wordmark and the mark are ink.

**The welcome screen comes back, designed fresh.** Whenever no Workspace shows (no Project yet, nothing selected, or the selected Workspace just archived), the centre shows the wordmark, one line, and three cards: Open a project, Open a GitHub project and Quick start, which run the commands the menus and the palette run. The sidebar's top button is New project, a menu of the same three. A Workspace is made from its Project's header, whose + is always visible and names the Project in its tooltip; New workspace with no Project opens the welcome screen.

## Considered options

- **Keep the worktree-fork mark and a new icon.** The user asked for the existing identity by name, and two Ensemblr icons in one dock would confuse anyone running both during the cutover.
- **Ship the wordmark as 0.2's GIF or a PNG.** It can't take the theme's ink and blurs at fractional scales.
- **Keep New workspace at the top of the sidebar.** With several Projects it doesn't say where the Workspace goes, and with none it makes no sense at all.

## Consequences

- ADR 0103's closed folders don't change; only the brand assets folder is named as readable.
- The welcome screen redraws about three times a second while it shows, and not at all otherwise.
- The tray glyph and the title band mark change shape; the needs-you blue on the tray is unchanged.
