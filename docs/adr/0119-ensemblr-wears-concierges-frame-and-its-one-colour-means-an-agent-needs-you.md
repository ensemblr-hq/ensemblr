# Ensemblr wears Concierge's frame, and its one colour means an agent needs you

Status: its "State is a shape first" section is superseded by ADR 0138. The marks are icons from the shared set. ADR 0161 raises the working marks' rate from 8 to 30 frames a second; they still move in step. The rest stands.

Ensemblr and Concierge are sibling apps in one workspace (ADR 0102), and the user wants them to look like one family: Ensemblr should share Concierge's translucent, blurred chrome and the rest of its look. ADR 0116 makes Concierge the baseline, asks for colour-blind safe palettes, and leaves the minimum window open. Ensemblr's user also watches up to fifty agents at once (ADR 0108) and has to see which ones are waiting without reading every row. Phases 7 to 15 build every view on what is settled here.

## Decision

**Concierge's look is the family baseline.** Ensemblr takes Concierge's window frame and dialog dim, its translucent chrome blurred by KWin or the macOS window server and painted opaque where nothing blurs, its inset content panel, its warm neutrals, fonts, theme size, radii and spacing, its title band geometry and its raised buttons. Ensemblr departs only where its work needs to: dense two-line Workspace rows, the Board, the diff, the dock and the status marks.

**The look's code is shared.** The frame and the blur already live in `ensemblr-ui` (ADR 0102). The title band, the content panel and the raised controls join them there, and Concierge draws through the same code. The tray, opening at login and the single instance aren't part of the look; they go in `ensemblr-desktop` (ADR 0105).

**Text on blurred chrome always reads.** Chrome that carries text is at least 0.88 opaque in light mode and 0.90 in dark mode. Secondary text is dark enough, or light enough, to keep 4.5:1 over any window behind it, from a black terminal to a white page. A test holds the floors.

**One hue, one meaning.** (Superseded by ADR 0129: both apps share one component set, and the accent, amber in Concierge and blue in Ensemblr, covers the primary action, selection, focus ring and links.) Ensemblr has no brand colour on its chrome. (Superseded by ADR 0138: an agent waiting for the user is attention yellow in both apps, and blue is only Ensemblr's accent, per ADR 0136.) Blue appears only when an agent is waiting for the user: an approval, a question, a plan to review, a pull request ready to merge, a password prompt. Red marks a failed turn and green a finished one. Diffs keep green and red, and code keeps its syntax colours. Links, text selection and the focus ring are ink.

**State is a shape first** (superseded by ADR 0138). Idle is a hollow ring, working is a dot with a turning arc, needs you is a diamond, failed is a triangle, finished is a check. A row shows one mark, its Workspace's most urgent. Appearance offers palettes for protanopia, deuteranopia and tritanopia that move the hues and keep the shapes.

**Working marks move at 8 frames a second, in step**, so fifty of them cost one redraw.

**The minimum window is 960 by 600**, half of a 1920 screen. Below 1101 px the sidebar and the right panel take turns, so the chat is never narrower than 520 px.

**The values live in `docs/plan/ensemblr/design-language.md`** and in `ensemblr-ui`'s theme, which starts from Concierge's. They can change without a new ADR as long as the rules above hold.

## Considered options

- **A look of Ensemblr's own, with opaque chrome.** That was the first draft. The two apps read as strangers, and the user asked for the family look and its blur.
- **Concierge's chrome at its own tint (0.70 light, 0.60 dark).** Over a black or white window, its grey text drops to 2.4:1 and 1.5:1, and Ensemblr's sidebar is mostly that text.
- **Concierge's amber as Ensemblr's accent too.** The amber covers links, rings and selections, so it can't keep one meaning, and the two apps would be hard to tell apart.
- **A colour per state, as most dashboards have.** Five hues on fifty rows turn into noise, and about one man in twelve can't tell the red and green states apart.
- **Full-rate spinners.** GPUI redraws the window on every animation frame, which would keep it at the display's refresh rate the whole time agents think.
- **The chrome in `ensemblr-desktop`, beside the tray.** The frame and the blur were already in `ensemblr-ui`, and splitting the look across two crates would give each app two places to follow.

## Consequences

- Concierge's title band and content panel draw through `ensemblr-ui` with the same pixels. Its tests check that, and so do the snapshots that come out the same in two runs; the others vary from run to run with the clock and the spinner, so a person compares them.
- Concierge's chrome fails the same contrast check today. Raising it to Ensemblr's floors is a Concierge change of its own.
- The blur shows a little less in Ensemblr than in Concierge. That is the price of the floors.
- The sidebar item ADR 0116 calls Dashboard is labelled Board, as the glossary requires.
- Control borders stay near 1.4:1, under WCAG's 3:1 for component edges. An option to raise contrast is planned with phase 15, for both apps.
- Linux snapshots stand in for the Mac's type, because Geist and SF Pro share x-height and cap height within 1%. The traffic lights and the window server's blur still need a check on the Mac.
