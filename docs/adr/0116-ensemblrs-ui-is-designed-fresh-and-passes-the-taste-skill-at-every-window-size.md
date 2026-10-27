# Ensemblr's UI is designed fresh, and passes the taste skill at every window size

The user wants the new Ensemblr's UI to be immaculate, and doesn't want any of 0.2's UI jank carried over (ADR 0103). Concierge's look is the baseline, not a rule: Ensemblr gets whatever is best for it. Testing starts on Linux, but the app has to be right on macOS from the first commit, not patched when phase 18 arrives.

## Decision

**The design is new.** No component, layout or style comes from 0.2's React UI. The information architecture starts from four regions:

- the sidebar, with Dashboard, History, Settings and Help over the Projects and their Workspaces;
- the centre, with chat tabs, the timeline and the composer;
- the right panel, with All files, Changes and Checks;
- the lower dock, with Setup, Run and Terminal.

The design pass may change any of that. Every change gets its reason written into the phase file.

**Every UI change goes through the taste skill.** The `design-taste-frontend` skill's app-screens run reviews each view, and its findings are fixed before the phase closes.

**Every view is checked at every window size.** The sizes are the minimum window, 1280×800, 1440×900, 1920×1080 and full screen at 2560×1440, each in light and dark. Each view is added to `just ui-snapshots`, which is extended from Concierge's recipe to render the Ensemblr app.

**One command table drives every menu.** It feeds the macOS menu bar through `cx.set_menus`, and the in-app menus and the command palette, from the same entries.

- Every item is wired to a real action. An item with no handler shows disabled.
- An accelerator goes only on a chord that means one thing across the whole app, because AppKit claims a key equivalent before the view sees it (Ensemblr 0.2 ADR 0046).
- The menus follow ADR 0063's shape: the app menu, then File, Edit, View, Window and Help.

**The title bar is one component with a platform parameter.** On macOS, windows open with a transparent title bar and the native traffic lights at a fixed `traffic_light_position` (ADR 0063). The layout reserves room for the lights and aligns its first content to them. On Linux, the app draws its own window controls. `just ui-snapshots` runs on Linux and renders both chromes at every size: the Linux controls, and the macOS layout with placeholders where the traffic lights sit. GPUI's Mac platform can't render in the test harness (ADR 0063).

**The real Mac checks what Linux can't.** `just mac-check` syncs to the Mac at `CONCIERGE_MAC_HOST` (10.24.24.6, with Nix and Xcode) and runs `just check` there. Every UI phase runs it. Where the Mac's logged-in session allows, the phase also launches the app there and captures the menu bar and the title bar with `screencapture`, and checks them against the snapshots.

**UI text uses the system font on macOS** (ADR 0063). Monospace stays the bundled JetBrains Mono Nerd Font, which terminals already need.

**Accessibility and the keyboard come first.**

- Every action is reachable from the keyboard, and Escape closes the nearest layer first.
- Failures are announced to screen readers.
- The palettes have colour-blind safe options.
- 0.2's shortcut set is the starting point, shown as a read-only reference.

**A UI phase is done only when all of these pass:**

1. snapshots at every size, in both chromes;
2. the taste review;
3. `just mac-check`;
4. the performance budgets (ADR 0108).

## Considered options

- **Port 0.2's layout pixel for pixel.** It would carry the jank the rewrite exists to drop.
- **Concierge's layout as a fixed rule.** Concierge has no diff view, dock or board, so its frame doesn't fit Ensemblr.
- **macOS chrome in phase 18.** Fitting traffic lights into a finished title bar means redoing the layout of every view at the top of the window.
- **Menus written per platform.** A menu bar with items that do nothing is what this ADR exists to rule out.

## Consequences

- Each UI phase takes longer, because the snapshot set grows with every view times sizes times themes times two chromes.
- A view that can't fit the minimum window has to change its layout, not clip.
- Linux snapshots show where the traffic lights sit, but only the Mac shows real SF Pro metrics. Spacing that depends on the font gets its final check there.
