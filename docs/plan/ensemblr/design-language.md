# Ensemblr design language (TSC-312), for phases 7 to 15

Revision 2. The user asked for Ensemblr to read as Concierge's sibling, with Concierge's
transparency and blur. Revision 1 had opaque, cool-graphite chrome; this one takes Concierge's frame,
translucent blurred chrome, inset content panel, warm neutrals, type, radii and rhythm, and keeps
Ensemblr's own look only where its needs differ. §0 lists what changed.

Adopted in phase 7's step 0 as ADR 0119, which holds the rules; this file holds the values.
Authority order: ADR 0116 (UI rules), ADR 0119 (the family look), ADR 0108 (budgets), ADR 0115
(strings), the glossary, then this file. Where this file changes something an ADR or a phase file
says, §3.7 and §6 say so and why.

Sources: ADRs 0063, 0108, 0115, 0116; phase files 07, 08, 15 (09 for the mono font);
`apps/ensemblr/GLOSSARY.md`; `docs/gpui.md`; the look both apps share in `crates/ensemblr-ui/src/`
(`window_frame.rs`, `background_blur.rs`, `theme.rs`, `theme.json`,
`parts.rs`; from phase 7 also `title_bar.rs` and `chrome.rs`); Concierge's
`apps/concierge/crates/concierge-app/src/ui/main_window.rs`, `ui/main_window/title_bar.rs` and
`ui/composer.rs`; 0.2's `ux-conventions.md` and `docs/guide/04-08, 11, 13` for behaviour only
(ADR 0103). The contrast numbers below came from scripts and an HTML mock that aren't kept in the
repository.

---

## 0. What changed from revision 1

| Area | Revision 1 | Revision 2 (now) |
| --- | --- | --- |
| Chrome | Opaque graphite | Concierge's frame: translucent chrome blurred by the compositor or window server, opaque where nothing blurs; Ensemblr raises the tint floor to 0.88 light / 0.90 dark so text always reads (§2.2) |
| Content | Square regions on the chrome, hairlines | Concierge's inset content panel: 6 px from the frame, radius 9, hairline edge, 0.78 opacity; centre, right panel and dock live inside it |
| Neutrals | Cool greys | Concierge's warm greys verbatim, with a darker secondary grey that survives the blur |
| Type | Theme rem 15, steps at ~1.38 line height | Same faces and rem; line height 1.45 like Concierge's frame |
| Radii | 4 / 6 / 8 / 12 | Concierge's: controls 6, rows md, cards lg, composer xl, panel 9, popovers 10, pills full, window 12 |
| Spacing | 4 px scale | Concierge's rem helpers (quarter-rem steps); fixed sizes in px |
| Title band | 38, lights at (12, 12) | Concierge's 36, lights at (12, 11), same 76 px reserve; one shared constant |
| Sidebar | 232 to 280 by window size | Concierge's 252, with its raised "New" button and search on top |
| Dialog dim | Own scrim | Concierge's (ink 15% light, black 55% dark), painted by the frame |
| Status colours | Blue, red, green | Unchanged hues; idle and the colour-blind sets' failed marks darkened to keep 3:1 on blurred chrome |
| Board columns | min 224 | min 212 (the 252 sidebar and panel inset take width); stats moved off line 1 so names don't truncate |
| ADR (now 0119) | "drawn in ink and grey" | Concierge as the family baseline, blur with tint floors, blue for needs-you (§7) |

Unchanged: status by shape, the synced working mark (30 fps since ADR 0161), blue only for "needs you", Board not
Dashboard, minimum window 960 × 600, the dock spanning centre and right panel, contrast checks,
colour-blind sets, Escape layering, the component inventory.

---

## 1. Direction

**Character.** Ensemblr is Concierge's sibling for code. It wears the same window: a softly rounded
frame, translucent warm chrome with the desktop blurred behind the title band and sidebar, and the
work on an inset panel that lets a little of that blur through. The same faces (the desktop's font or Inter on Linux,
SF Pro on macOS, JetBrains Mono), the same radii, the same raised buttons on the chrome. Where
Concierge is a calm chat, Ensemblr is the room you sit in for eight hours while fifty agents work,
so its insides are denser: two-line workspace rows that show each agent's last line, a board, a
diff, a terminal dock. Concierge's accent is its amber; Ensemblr has no brand colour on its chrome.
Its one saturated hue is blue, and blue means one thing: **an agent is waiting for you** (an
approval, a question, a plan to review, a password prompt). Status is
carried by shape first (an icon per state, ADR 0138), so it is colour-blind
safe by construction. Nothing moves except what is working, at 30 frames a second, in step (ADR 0161), so fifty
spinners cost one cheap redraw (ADR 0108).

**The idea sentence** (taste skill, app run): *in Ensemblr, the agents that need you become the only
colour in Concierge's quiet frame.* The signature element is the sidebar's **Needs you** row: a
count, the yellow bell and ⌘J, which jumps to the oldest waiting session.

**Style.** `draw.mjs --app --kind devtools`, seed 799828888, dealt **achromatic-ledger**; the shell
was redrawn to **open plane** (ADR 0116 fixes a sidebar). Revision 2 keeps the style's move (no
colour in the chrome, one hue on the data that matters) and takes its frame, surfaces and type from
Concierge instead of the sheet, as the skill allows for an existing brand (`--keep palette,type`).

**Deliberate exception to the skill.** The skill bans glass and backdrop blur on app screens. The
user asked for Concierge's blur, and it is the family trait, so Ensemblr keeps it and pays for it
with tint floors (§2.2): text never depends on what's behind the window.

**Avoid:** a tinted sidebar or a coloured active row with a left bar (the active row is
Concierge's 7% ink pill); colour on chrome (no blue buttons, tabs, links or focus ring; the primary
button is Concierge's near-black); a status chip on every row (one 12 px mark, shape-coded); spinners
at full frame rate; KPI tiles; gradients, glows, shadows on things at rest beyond Concierge's
composer and attention card; uppercase tracked labels, zebra rows; illustrated empty states, emoji.

---

## 2. Tokens

### 2.1 Neutrals: Concierge's, with Ensemblr's deltas marked

Start from Concierge's `ui/theme.json` and change only the rows marked **Δ**.

| Token (Concierge key) | Light | Dark | Use |
| --- | --- | --- | --- |
| chrome (`sidebar.background`) | `#f2f1ee` at **≥ 0.88 Δ** (Concierge 0.70) | `#1c1b1a` at **≥ 0.90 Δ** (Concierge 0.60) | The frame: title band and sidebar sit on it, transparent themselves |
| panel (`background` × `PANEL_OPACITY` 0.78) | `#fcfcfb` at 0.78 | `#1b1a19` at 0.78 | The inset content panel |
| surface (`background`) | `#fcfcfb` | `#1b1a19` | Opaque things inside the panel: composer, cards, inputs |
| sunken (`muted.background`) | `#f3f2ef` | `#242321` | Prompt block, code blocks, tool output, board column wells, terminal |
| raised (`popover.background`) | `#fdfdfc` | `#201f1d` | Menus, popovers, palette, dialogs, toasts |
| raised fill on chrome (Concierge `raised`) | white at 0.62, +0.20 hover | white at 0.08, +0.05 hover | "New workspace", sidebar search, title-band secondary buttons |
| hover on chrome (`sidebar.accent` × 0.6) | ink at 0.042 | white at 0.042 | Row hover in the sidebar and title band |
| selected (`sidebar.accent`) | ink `#1c1b19` at 0.07 | white at 0.07 | Selected sidebar row, active nav pill |
| hover on surface (`list.hover.background`) | `#f3f2ef` | `#242321` | Rows inside the panel |
| border (`border`) | `#e6e4e0` | `#2b2a28` | Hairlines inside the panel, card edges |
| chrome border (`sidebar.border`) | ink at 0.07 | white at 0.09 | The panel's own edge against the chrome |
| control border (`input.border`) | `#dcd9d4` | `#353331` | Inputs, secondary buttons, composer |
| text (`foreground`) | `#1c1b19` | `#ebeae7` | Everything you read |
| secondary **Δ** (Concierge `muted.foreground` `#6b6862` / `#9a9690`) | `#524f4a` | `#b8b4ae` | Sublines, meta, counts, placeholders, everywhere (chrome and panel) |
| disabled | `#8a867f` | `#77736c` | Disabled labels only, with a reason nearby |
| primary (`primary.background`) | `#1c1b19`, label `#fcfcfb` | `#ebeae7`, label `#161514` | The one primary button per view |
| ring, caret **Δ** (Concierge: amber) | `#1c1b19` | `#ebeae7` | Keyboard focus ring, text caret |
| selection **Δ** (Concierge: amber at 25%) | `#524f4a40` | `#b8b4ae52` | Text selection, neutral so blue keeps one meaning |
| links **Δ** (Concierge: amber) | text, underlined | text, underlined | Prose links |
| dialog dim (Concierge `dim`) | ink at 0.15 | black at 0.55 | Painted by the frame plugin over the window's shape |

Why the secondary grey moved: on translucent chrome over a black window (light mode) or a white one
(dark mode), Concierge's `#6b6862` falls to 2.4:1 at its 0.70 tint, and still fails at 0.88 (3.3:1).
`#524f4a` / `#b8b4ae` hold 4.8 / 5.0:1 there. Ensemblr uses that one secondary everywhere, so there
are still only two text greys.

### 2.2 Chrome, blur and the tint floor

The mechanism is Concierge's, shared rather than copied (§6 Q1):

- **Frame.** `window_frame`'s two root plugins: rounded frame (radius 12, shadow inset 24, 1 px rim
  at 0.85, faint drop shadow 0.12/0.07 light, 0.26/0.16 dark by active state), resize bands, square
  corners once any edge tiles, the dialog dim. `see_through(color)` paints the chrome at its alpha
  where something blurs and opaque where nothing does.
- **Linux.** `background_blur`'s `ext_background_effect_v1` on KWin, region = the frame's shape.
  Opaque fallback on GNOME, Sway, X11, and whenever KWin's Blur effect is off (the manager drops
  `blur` from its capabilities). Keep `window_background` at `Transparent` (`docs/gpui.md` §Wayland).
- **macOS.** The window server blurs behind the whole transparent window through
  `CGSSetWindowBackgroundBlurRadius` at radius 40, as Concierge does (ADR 0063): GPUI's `Blurred`
  background (`NSVisualEffectView` vibrancy) draws no blur on macOS 27. With Reduce transparency on,
  `available` is false and the chrome paints opaque. Metal composites alpha as
  Linux's renderer does, so the content panel takes the same fill on both.

**Where text sits on blurred material, and why it stays readable.** Worst cases computed with the
backdrop a uniform black, white or mid-grey window (the blur averages detail but cannot lighten a
large black terminal), hover and selected fills included:

| Surface | Material under its text | Text there | Worst text / secondary (light) | Worst (dark) | Without blur |
| --- | --- | --- | --- | --- | --- |
| Title band | chrome ≥ 0.88 / 0.90 | breadcrumb 13/600, branch mono 12, button labels | 10.2 / 4.8 | 8.6 / 5.0 | chrome opaque: 15.2 / 7.2 |
| Sidebar: nav, project headers, workspace rows, footer | chrome, plus 4.2% / 7% ink for hover / selected | names 13, last lines 12, counts | 10.2 / 4.8 | 8.6 / 5.0 | 15.2 / 6.3 on selected |
| Raised buttons on chrome | white 0.62 / 0.08 over chrome | labels 13/500 | 15.0 / 7.1 | 8.3 / 4.9 | higher |
| Content panel (centre, right panel, collapsed dock bar, board) | 0.78 panel over chrome | timeline prose, file rows, tabs | 13.5 / 6.4 | 11.1 / 6.5 | `#fcfcfb` / `#1b1a19` opaque |
| Status marks on chrome or panel | as above | (non-text, needs 3:1) | idle 3.2, needs 3.6, failed 3.4, finished 3.2 | idle 3.1, needs 3.7, failed 3.3, finished 4.4 | higher |
| Composer, code, cards, inputs, menus, dialogs, toasts, palette | opaque | | ≥ 13.5 | ≥ 11.1 | same |

**The floor:** any chrome that carries text is at least 0.88 opaque in light mode and 0.90 in dark
mode; the panel stays at Concierge's 0.78 over that; nothing with text sits directly on the desktop.
A test in `ensemblr-ui` asserts the floors against the theme, the way Concierge's
`dialogs_leave_the_dimming_to_the_window_frame` checks `overlay`. At these floors 10 to 12% of the
blurred desktop tints the chrome: visibly the family's glass, a little calmer than Concierge's.

Concierge's own chrome (0.70 / 0.60) fails the same worst case: muted text 2.4:1 light and 1.5:1
dark, primary text 3.8:1 in dark mode over a white window. §6 Q2.

### 2.3 Agent states

A workspace row, a chat tab, a board card and a dock tab all show the same 12 px mark. A workspace's
mark is its most urgent session state: needs you, then working, then failed, then finished, then
idle; its last line comes from the session that set the mark. A working tab (chat, dock, Agents
row) keeps its own icon and wears the turning arc as a 10 px badge on a disc of the tab's fill,
over the icon's bottom-right corner. While the dock is closed, its tabs' arcs stand still, as under
reduced motion, and turn again once it opens. At rest (idle or finished) a
Workspace shows its git state instead. ADR 0138 has the icons, which replace the shapes below.

| State | Daemon meaning | Icon (12 px slot) | Light | Dark | Motion |
| --- | --- | --- | --- | --- | --- |
| Idle | No turn running, nothing unread | Git state at rest (ADR 0138), dashed circle elsewhere | `#6e6a63` | `#8f8b84` | None |
| Working | A turn is running | Lucide loader-circle, turning | text | text | Arc turns, 30 fps cap, 1.2 s a turn, synced |
| Needs you | Approval, question, plan review, password prompt | Bell, attention yellow | `#8a6a00` | `#f2c230` | None |
| Failed | Last turn failed (rate limit, crash, refusal) | Crossed circle; stopped: circle with a square, muted | `#c4242a` | `#f0646c` | None |
| Finished | Last turn finished and is unread | Check, muted | `#6e6a63` | `#8f8b84` | None; becomes Idle once read |

Concierge's own status hues (`danger` `#d4483e`, `success` `#2f8f52`, `info` `#2f78c4`) measure
2.4 to 2.7:1 on worst-case blurred chrome, under the 3:1 a state mark needs, so Ensemblr keeps the
deeper values above. Its `danger.*`, `success.*` and `info.*` keys take them too.

Pills (Concierge's shape: `rounded_full`, 20 tall, 12/500): tint = status over surface at 10% light,
16% dark. Light: needs `#e6ecf5` / text `#2160d0`, failed `#f6e6e6` / `#b3202a`, finished
`#e7efe8` / `#256b33`, neutral `#efeeed` / secondary. Dark: needs `#252f3c` / `#5c9cf5`, failed
`#3d2626` / `#ff7a83`, finished `#243427` / `#52bd72`, neutral `#2b2a29` / secondary. All ≥ 4.9:1.

Unread is not a second mark: an unread row or tab sets its name in 600 instead of 500, and its
accessible name says "unread". It shows only for a chat the user talks to (depth 0) once its turn
has ended, asked something or failed: never while a turn runs, and never for a sub-agent, which
also lends its Workspace only Working or Idle (ADR 0158). Pull requests use the same machine: no PR
shows nothing; Draft and Open are neutral pills; checks running is neutral with the Working mark;
failing is Failed; ready to merge is Finished; merged is Finished. A Workspace's git mark takes the
PR band's colours instead (ADR 0159, 0165): amber while checks run, green when ready, red for
failing checks or conflicts (a conflict draws its own merge conflict icon), purple once merged.

Concierge's `warning.*` keys stay as they are for gpui-component's own widgets; Ensemblr's views
never use warning. A setup check that warns is a neutral pill with words.

### 2.4 Diff

| Token | Light | Dark |
| --- | --- | --- |
| `diff.add` (gutter sign, counts) | `#1c6e37` | `#6ccf87` |
| `diff.add.line` | `#e6eee7` | `#28372b` |
| `diff.add.word` | `#cbddd0` | `#33503a` |
| `diff.remove` | `#b0212e` | `#ff8c92` |
| `diff.remove.line` | `#f4e6e6` | `#3f2c2c` |
| `diff.remove.word` | `#ebccce` | `#5f3c3d` |

The diff view is opaque (it sits on `surface`), so these hold whatever is behind the window. Line
text stays `text` (14.5 / 14.2:1 light, 10.4 / 10.9:1 dark). Outside the diff, change stats are
secondary text with signs (`+412 −38`); a file row omits a zero side (`+188`).

### 2.5 Colour-blind sets

Appearance offers Default, Protanopia, Deuteranopia and Tritanopia (phase 15). Only hues change;
neutrals, shapes, blur and layout stay. Blue means "needs you" in every set.

| Set | Mode | Needs you | Failed (mark / text) | Finished | Diff add | Diff remove |
| --- | --- | --- | --- | --- | --- | --- |
| Default | light | `#2160d0` | `#c4242a` / `#b3202a` | `#2b7a3a` / `#256b33` | `#1c6e37` | `#b0212e` |
| Default | dark | `#5c9cf5` | `#f0646c` / `#ff7a83` | `#52bd72` | `#6ccf87` | `#ff8c92` |
| Protanopia, Deuteranopia | light | `#2b64c3` | `#9a5503` | `#1b575a` | `#2b64c3` | `#9a5503` |
| Protanopia, Deuteranopia | dark | `#4693f1` / `#5f9df2` | `#e39849` | `#70c0c9` | `#4693f1` | `#e39849` |
| Tritanopia | light | `#1d4a93` | `#b52f1f` | `#753b07` | `#1d4a93` | `#b52f1f` |
| Tritanopia | dark | `#4ebdf7` | `#f3606a` / `#ff7a83` | `#ddae6c` | `#4ebdf7` | `#f3606a` |

Revision 2 darkened two light-mode failed marks (`#aa5f04` → `#9a5503`, `#d33d2c` → `#b52f1f`) so
they keep 3:1 on blurred chrome. Separation, Machado 2009 at severity 1.0, OKLab distance (0.10 is
clearly distinct): in its target vision every pair of coloured states is ≥ 0.10 (P/D light 0.104,
P/D dark 0.121, tritan light 0.126, tritan dark 0.166); idle is grey and set apart by its hollow
shape. The default set collapses where expected (deutan: failed vs finished 0.049; dark add vs
remove 0.007), which is why the sets exist; shapes keep the default usable meanwhile.

### 2.6 gpui-component theme keys

Copy Concierge's `ui/theme.json` as the starting `ThemeSet` (keys already checked against
gpui-component's `rename` attributes; `docs/gpui.md` §Theme), name the themes "Ensemblr Light" and
"Ensemblr Dark", and change only:

| Key | Light | Dark |
| --- | --- | --- |
| `sidebar.background` | `#f2f1eee0` (0.88) | `#1c1b1ae6` (0.90) |
| `muted.foreground`, `table.head.foreground`, `tab.foreground` | `#524f4a` | `#b8b4ae` |
| `ring`, `caret`, `drag.border`, `progress.bar.background` | `#1c1b19` | `#ebeae7` |
| `selection.background` | `#524f4a40` | `#b8b4ae52` |
| `link`, `link.hover`, `link.active` | `#1c1b19` | `#ebeae7` |
| `list.active.background`, `table.active.background` | `#1c1b1912` | `#ffffff12` |
| `list.active.border`, `table.active.border` | `#00000000` | `#00000000` |
| `drop_target.background` | `#1c1b190d` | `#ffffff0d` |
| `danger.background` | `#c4242a` | `#f0646c` (foreground `#161514`) |
| `success.background` | `#2b7a3a` | `#52bd72` (foreground `#161514`) |
| `info.background` | `#2160d0` | `#5c9cf5` (foreground `#161514`) |

Everything else (font size 15, mono 13, radius 6, radius.lg 10, `shadow: false`, `overlay`
transparent, `title_bar.*` transparent, primaries, secondaries, popovers, borders, scrollbars)
stays Concierge's. Copy the registry default `highlight` into each config as Concierge's
`ui/theme.rs` does. Colour-blind sets swap `danger`, `success` and `info` plus Ensemblr's own
status and diff tokens.

### 2.7 Type

Concierge's: the desktop's own UI font on Linux, with bundled Inter (OFL) behind it and in the snapshots, `.SystemUIFont` (SF Pro) on macOS (ADR 0063, 0116), and
JetBrains Mono. `Theme::font_size` is 15, as in Concierge, so gpui-component's `text_sm` (13.1 px)
is the UI size and `text_xs` (11.25) stays above the floor. Line height 1.45 (Concierge's frame sets
it on the surface).

| Step | Size / line height | Weight | Used for |
| --- | --- | --- | --- |
| `meta` | 11 / 16 | 400 | kbd hints, timestamps in dense rows. Nothing smaller |
| `small` | 12 / 17 | 400, 500 | last lines, card meta, counts, pills, list headers |
| `ui` | 13 / 19 | 400, 500, 600 | sidebar names, tabs, buttons, menus, inputs, card titles, dialog body |
| `read` | 14 / 20 | 400, 600 | timeline prose, prompts, composer text |
| `title` | 16 / 23 | 600 | dialog titles, settings group titles |
| `view` | 20 / 29 | 600 | the h1 of a full view (Settings pane, workspace landing, wizard step) |
| `mono.small` | 12 / 17 | 400 | paths, branches, IDs, issue keys, keycaps (Concierge's keycap is mono) |
| `mono` | 13 / 20 | 400, 700 | code blocks, diff lines, tool output |
| `terminal` | setting, default 12; cell = ceil(1.32 × size) | 400, 700 | dock terminals (phase 9) |

Weights 400 / 500 / 600, no 700 in UI text. `tnum` on every number that is compared or updates.
Sentence case. Where two sizes share a row, one line height and the nudge from `docs/gpui.md`
§Type and sizes.

Inter, the Linux snapshots' font, stands in for SF Pro with a larger x-height and cap height (0.546 vs
0.526 em, 0.727 vs 0.705; measured from the bundled Inter-Regular.ttf), and the desktop's own font
may differ again, so leave 4% slack in fixed-width labels for the Mac and for Linux.

Mono: ADR 0116 names the bundled JetBrains Mono Nerd Font; Concierge bundles plain JetBrains Mono.
Bundle `JetBrainsMonoNerdFontMono-{Regular,Bold}.ttf` in `ensemblr-ui` from phase 7 for code,
paths and terminals (same metrics; about 2.4 MB a weight).

### 2.8 Radii, spacing, sizes, icons

- **Radii (Concierge's helpers, rem 15):** controls `theme.radius` 6; rows, keycaps, tab hover
  `rounded_md` (5.6); board cards, code blocks, the prompt block `rounded_lg` (7.5); composer,
  approval and question cards `rounded_xl` (11.25, Concierge's `attention_card`); content panel 9
  (`PANEL_RADIUS`); popovers, menus, dialogs, palette, board column wells `radius.lg` 10; pills and
  chips `rounded_full`; window frame 12.
- **Spacing:** Concierge's rem helpers, quarter-rem steps (at rem 15: `gap_1` 3.75, `gap_2` 7.5,
  `px_2p5` 9.4, `p_4` 15). The panel inset is 6 (`PANEL_INSET`). Fixed sizes are px constants, as in
  Concierge.
- **Fixed sizes:** title band 36; chat and panel tab strips 36; dock tab bar 28; sidebar 252; nav
  rows 28 (Concierge `ROW_HEIGHT`); project headers 28; workspace rows 44 (Ensemblr's two-line row);
  sidebar footer 40 (Concierge `FOOTER_HEIGHT`); raised chrome buttons 30; file and tool rows 28;
  board cards 80 on an 88 pitch; menu items 26; palette rows 32.
- **Icons:** Lucide from gpui-component, 1.5 stroke, secondary, 16 in nav and buttons, 14 inline.
  Serve any extra Lucide SVG the way Concierge's `ui/assets.rs` does. Status marks are Ensemblr's
  five SVGs at 12. No icon in a tinted container.

### 2.9 Elevation

Concierge's logic, top to bottom: the blurred chrome is the floor; the content panel is one step up
(0.78, hairline edge, no shadow); opaque surfaces inside it (composer, cards, code, inputs) are the
next step; floating layers are opaque `raised` with a `border` edge.

| Level | Background | Edge | Shadow |
| --- | --- | --- | --- |
| 0 chrome | chrome (translucent or opaque) | frame rim | Concierge's frame shadow |
| 1 panel | panel 0.78 | chrome border hairline | none |
| 2 inside the panel | surface or sunken, opaque | `border` | composer and attention cards only: Concierge's `shadow_sm` |
| 3 floating: menu, popover, tooltip, toast | raised, opaque | `border` | as gpui-component draws them under Concierge's theme |
| 4 modal: dialog, palette | raised, opaque | `border` | same, plus the frame's dialog dim |

Rules from `docs/gpui.md`: a drop shadow reaches 3 × blur and is cut at the surface; a drop shadow
darkens what's under a translucent element, which is why every floating surface is opaque and the
frame's shadow is faint; children paint into rounded corners, which is why the title band and sidebar
are transparent and the panel is inset; a popover paints above dialogs (hide it while a dialog is up).

### 2.10 Motion

| What | Duration | Notes |
| --- | --- | --- |
| Hover, press, selection | 0 ms | GPUI has no transitions |
| Menu, popover, tooltip open | 100 ms ease out | opacity only; close instant |
| Dialog, palette open | 140 ms ease out | opacity; the frame's dim fades with it |
| Toast in / out | 140 / 100 ms | opacity |
| Working mark | 1.2 s a turn, linear | `Animation::new(1.2 s).repeat_synced().with_max_fps(30.)` (ADR 0161) |
| Resize and collapse of regions | 0 ms | a layout animation relayouts the window every frame |
| Tooltip delay | 500 ms first, 0 ms between neighbours | |
| Spinner delay | 300 ms | |

Reduced motion: GPUI's `cx.set_reduce_motion` exists and its animations honour it, but nothing reads
the OS (§6 Q7). Reduce transparency is already read on macOS by `background_blur::available`.

---

## 3. Layout

### 3.1 Regions

```
┌ frame (radius 12) · chrome, blurred ─────────────────────────────────────────────┐
│ title band 36: [lights 76 | toggle] breadcrumb · branch     Create PR · Open in · Search · ⨯ │
│ sidebar 252                 ┌ content panel (inset 6, radius 9, 0.78) ────────────────┐ │
│ [+ New workspace] [⌕]       │ chat tabs 36                     │ Agents·Files·Changes·Chk│ │
│ Board                       │ timeline (≤ 720, bottom-anchored) │                        │ │
│ History                     │                                  │                        │ │
│ ◆ Needs you        2  ⌘J    │ composer (xl radius, opaque)     │                        │ │
│ projects / workspaces (44)  ├──────────────────────────────────┴────────────────────────┤ │
│ footer 40: ● Ready   ⚙ ?    │ dock 28: Setup · Run · Terminal (opens upward)             │ │
└─────────────────────────────┴────────────────────────────────────────────────────────────┘
```

- **Chrome and panel.** As Concierge's Main window: the frame paints the chrome; the title band and
  the sidebar have no background of their own; the work sits on one inset panel (6 px from the frame's
  right and bottom edges, and from the left when the sidebar is hidden; radius 9; chrome-border
  hairline; 0.78). Centre, right panel and dock are inside that panel, split by `border` hairlines
  (`px(1. / scale_factor)`, `docs/gpui.md` §Borders).
- **Sidebar:** 252 by default (Concierge's width), drag between 200 and 360, persisted; ⌘B hides it
  and the panel then insets 6 on the left too. Below 252 the change stats leave workspace rows.
- **Right panel:** 30% of (window − sidebar) below 1920 wide, 40% from 1920, clamped to 320 to 960;
  drag to resize; ⌥⌘B toggles it. Up to 560 its tabs fill the strip and the shown tab's tools float
  over the top of the content on one island, 36 tall and as wide as the panel, 8 from the strip and
  both edges, the same on every tab: what the tab shows on the left, what can be done on the right.
  The content starts 8 below it and fades out under it (ADR 0313). Wider, the tabs keep to the left,
  and the tools sit at the strip's end once every label and all of them fit (ADR 0291).
- **Centre:** never narrower than 520. Below 1101 px wide (252 + 6 + 2 + 320 + 1 + 520) the sidebar
  and the right panel take turns: opening one closes the other. No overlays, no drawers.
- **Timeline column:** ≤ 720 wide, centred, 24 padding; the composer matches it. A short session
  sits at the bottom against the composer (GPUI `ListAlignment::Bottom`).
- **Dock:** inside the panel, spanning centre and right panel. Collapsed it is the 28 px tab bar
  (Setup, Run, Terminal with state marks; a password prompt shows Needs you; a queued script shows a
  neutral hourglass). Open, it defaults to 32% of the panel height, at least 160, and never leaves
  the timeline under 160 above a 96 composer. ⌃\` toggles it. Open state and tab persist per workspace.
- **Board:** app-level; it takes the whole panel. **Settings:** full window, as Concierge's Settings.

### 3.2 Title band (one `TitleBar`, `platform` parameter; Concierge's geometry)

Left to right: [macOS lights] · sidebar toggle · the Ensemblr mark (16, where Concierge shows its
`brand_mark`; §6 Q8) · breadcrumb (Project / **Workspace** 13/600, then the branch in `mono.small`
secondary) · drag space · the workspace's next action (Create PR, or the PR pill and Merge) · Open in…
(⌘O) · Search (⌘K) · right panel toggle · [Linux controls].

| | macOS | Linux |
| --- | --- | --- |
| Window | `TitlebarOptions { appears_transparent: true, traffic_light_position: Some(TRAFFIC_LIGHTS) }`, where `TRAFFIC_LIGHTS = (12, 11)` is Concierge's constant | client-side decorations through the shared `window_frame` |
| Leading reserve | 76 (12 + 52 + 12), Concierge's `leading_padding` | 12 |
| Vertical centre | 18 (lights 14 tall at y 11) | 18 |
| Window controls | the system's | Concierge's: 24 px, `theme.radius`, only what `window_controls()` offers, none under server-side decorations |
| Double click | `window.titlebar_double_click()` | maximize on `click_count() == 2` |
| Drag | app-owned; move on the first mouse move after a press | same, plus `show_window_menu` on right press |
| Full screen | drop the reserve | n/a |

Buttons in the band: Concierge's `raised` fill for secondary actions (Open in…, Search), near-black
primary for the next action, ghost for toggles; all 30 tall. Narrow rules as width runs out: hide the
branch (< 1280); Search and Open in… become icon buttons (< 1280); the Project crumb goes (< 1100).
The band is `no_text_selection` and stops its controls' presses (Concierge's `title_bar.rs` rules).
Linux snapshots draw the Mac lights as dashed placeholders (ADR 0116); the Mac confirms them.

### 3.3 Region sizes at each window size

First-launch defaults, every region open (exclusive below 1101). Panel inner width =
W − 252 − 6 − 2 (W − 14 with the sidebar hidden); inner height = H − 36 − 6 − 2.

| Window | Sidebar | Centre | Right panel | Timeline column | Dock open (default / max) | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| **960 × 600** (minimum) | 252 | 700 | closed (exclusive) | 652 | 178 / 236 | Opening the right panel (320) hides the sidebar: centre 625 |
| 1280 × 800 | 252 | 699 | 320 (30% = 308, clamped) | 651 | 242 / 436 | |
| 1440 × 900 | 252 | 823 | 356 | 720 | 274 / 536 | |
| 1920 × 1080 | 252 | 992 | 667 (40%) | 720 | 332 / 716 | Diff can go side by side ≥ 900 |
| 2560 × 1440 | 252 | 1376 | 923 | 720 | 447 / 1076 | Spare width goes to the panel, not the measure |

**Why 960 × 600.** Half of a 1920 screen (side-by-side tiling on KDE and GNOME), and the usable
height of a 1366 × 768 laptop. With Concierge's 252 sidebar the centre is 700 and the timeline 652
(about 80 characters of 14 px Inter) with a full composer. 960 × 540 is §6 Q4.

### 3.4 Board

Five columns (Backlog, In progress, In review, Done, Canceled) on the content panel: `sunken` wells
with `radius.lg`, 12 apart, 16 padding, full height (drop targets). Headers 36 (13/600 name, 12
count). Cards 80 on an 88 pitch in a `uniform_list` per column: line 1 the mark and the name (13/500,
the whole width, so names don't truncate while stats have room); line 2 the last line; line 3 the
project on the left and `+412 −38 · 1m` on the right. Lines 2 and 3 start where the name does, past
the mark; on a card under 260 wide they start under the mark. A **Needs you card has a 1 px border
in the needs colour**; nothing else changes a card's frame. Toolbar: filter field, project facet, freshness
stamp, Refresh, and the one primary (New workspace).

Expanded columns share the width with a minimum of 212. When they don't all fit, Canceled collapses
first, then Done, to 132 wide wells with name and count (still drop targets; click expands). The
expanded count n is the largest with n × 212 + (5 − n) × 132 + 48 ≤ panel inner width − 32, never
fewer than 3; when even three don't fit, the board scrolls sideways inside the panel.

| Window | Panel inner | Expanded | Column | Behaviour |
| --- | --- | --- | --- | --- |
| 960 | 700 | 3 | 212 | Done and Canceled past the edge; the board scrolls sideways |
| 1280 | 1020 | 3 | 225 | Done and Canceled collapsed |
| 1440 | 1180 | 5 | 220 | |
| 1920 | 1660 | 5 | 316 | |
| 2560 | 2300 | 5 | 444 | |

Keyboard: arrows move the selection; ⌥← / ⌥→ move the card between columns, ⌥↑ / ⌥↓ reorder;
Enter opens; the menu key or ⇧F10 opens the card menu. The order inside a column is the user's.

### 3.5 Sidebar contents

Top, as Concierge's: a raised **New workspace** button (flex, + icon, ⌘N) and a raised search
button that filters workspaces. Then **Board**, **History**, **Needs you** (bell, count in needs
text 600, ⌘J; hidden at 0). Then the Projects, virtualized:

- Project header, 28: chevron, name 13/600, workspace count 12 secondary only while folded over
  at least one Workspace; +. On hover, Repository settings (gear) and Create Workspace from…
  (link) sit before the + on the hover fill, which fades in over the name's end and the count.
- Pinned group above the projects; the pin glyph shows on hover only. A pinned row names its
  Project on line 2, where other rows have the branch, which moves to the tooltip. The Project's
  14 avatar sits in the mark's column and stays there while the row is busy. A Project whose forge
  is decided carries that forge's icon as a badge in the avatar's bottom-right corner, on a round
  plate 58% of the avatar's side in theme colors. When the worktree is
  missing, the Project's name stays before the error, in at most half of the line.
- Workspace row, 44, Concierge's row shape (`rounded_md`, 7% selected, 4.2% hover), laid out as
  Ensemblr 0.2's: line 1 the mark, the name on one line (13/500, 600 selected; unread is the accent
  dot after it), change stats right (12, the diff's green and red, `tnum`); line 2 the branch (12
  secondary) indented to the name, then the Environment's chip. While a Run script or a Shell's
  program runs in the dock, a 12 glyph in the meta ink sits before the chip: the Run tab's play
  triangle, else the Terminal tab's prompt. What runs is in its tooltip and in the name's, which
  stays in reach when the pin and menu cover the glyph. The agent's last line is in the
  name's tooltip. Under the pointer the pin and menu cover the ends of both lines on the row's fill.
- Footer, 40, no rule (Concierge's): the health mark and one phrase naming the worst problem
  ("Ready", "Daemon not running", "Claude Code not signed in"), then Settings and Help. A click on
  the phrase opens a popover with the daemon and each Harness. While the app has more than one
  Environment a globe sits beside the health mark; it opens a popover of every Environment, This
  Machine first, and wears a badge only for one that needs an update. The Compute queue panel sits
  above the footer while jobs run.

### 3.6 Concierge cues kept, and where Ensemblr departs

Kept as they are: the frame plugin, blur and opaque fallback, the dialog dim, the inset 0.78 panel,
warm neutrals, the desktop's font or Inter / SF Pro / JetBrains Mono, rem 15, line height 1.45, radii, the title band's
height and traffic lights, Linux window controls, raised buttons on the chrome, the sidebar width,
28 px nav rows, the 40 px footer, keycaps, the composer and attention card shapes.

Departs, with the reason: chrome tint floors and a darker secondary (worst-case contrast, §2.2); no
brand colour on ring, caret, selection or links (blue means needs-you, amber is Concierge's);
two-line 44 px workspace rows (name and change stats, then the branch, as 0.2's; the mark says what
each agent is doing); the right panel, dock
and board inside the panel; deeper status hues than Concierge's (3:1 on blurred chrome).

### 3.7 Changes to ADR 0116's starting frame (reasons for the phase file)

1. "Dashboard" is labelled **Board** (the glossary forbids Dashboard for the Board).
2. Settings and Help move to the sidebar footer; the top holds New workspace, search, Board,
   History and Needs you (Concierge's sidebar shape; destinations top, utilities bottom).
3. A **Needs you** row joins the nav: the most frequent job one click or one chord away.
4. The **dock spans the centre and the right panel** (0.2 had it lower right): an 80-column TUI at
   13 px mono needs about 640 px.
5. Phase 7's "the chrome blurs what's behind the window, as Concierge does" stands, **with the tint
   floor** of §2.2.

---

## 4. Components

States use the tokens above; "focused" adds the ring (§4.2) to whatever the state draws. Disabled
controls keep `disabled` labels and say why in a tooltip; a command with no handler shows disabled,
never hidden (ADR 0116). All labels go through the strings module (ADR 0115).

### 4.1 Inventory

| Component | Phase | Default | Hover | Pressed | Selected / active | Disabled | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Status mark | 7 | §2.3 | | | | | accessible name: "Needs you: approval" etc. |
| Raised chrome button (Concierge `raised`) | 7 | raised fill + chrome-border edge, 30 tall | fill +0.20 / +0.05 | fill +0.20 / +0.05 | | label `disabled` | New workspace, sidebar search, Open in…, Search |
| Sidebar nav row (28) | 7 | icon 16 secondary, label 13 | 4.2% ink | 10% ink | 7% ink pill, `rounded_md` | n/a | |
| Project header (28) | 7 | §3.5 | 4.2% ink | 10% ink | n/a | n/a | drag to reorder; the header under the pointer shows a 2 px `drag.border` line on the edge the dragged one lands at |
| Workspace row (44) | 7 | §3.5 | 4.2% ink; pin and menu glyphs appear | 10% ink | 7% ink | archived: History only | drag within its project or within the pinned group, with the same landing line; context menu from the command table |
| Chat tab (36) | 8 | mark, label 13 secondary, 96 to 220 wide; a sub-agent's not open: its bot or leaf icon alone, 38 wide (ADR 0160) | hover surface, close × (none on a working sub-agent or an icon alone) | | label ink, 2 px ink underline on the strip's hairline (Concierge's underline `TabBar`) | n/a | unread 600; an Orchestrator's sub-agents follow it, a hairline between groups; overflow into a "N more" menu |
| Panel and dock tabs | 7, 9, 10 | the same tab, no close | | | | | dock tabs 24 tall in the 28 bar; panel tabs stretch up to a 560 panel |
| Floating tab tools (36) | 10 | raised, opaque, `border` edge (`input` in dark), `radius.lg`, `shadow_sm` in both modes; ghost buttons 28, 3 in from the edge so a focus ring fits | each button's own | each button's own | | | the source chip and worktree picker have no outline here; the wheel passes through, a click doesn't (ADR 0291) |
| Button, primary | all | `primary` fill, label 13/500, `theme.radius` | `primary.hover` | `primary.active` | | `secondary` fill, `disabled` label | one per view |
| Button, secondary (inside the panel) | all | surface, `control` border | hover surface | `secondary.active` | `secondary` fill (toggles) | `disabled` label | |
| Button, ghost | all | none | hover fill | pressed fill | 7% ink + ink label | `disabled` label | icon buttons square |
| Button, destructive | 7+ | ghost with failed text | failed tint | | | | only a confirmation dialog fills it red and names the object ("Delete 3 workspaces") |
| Input (30) | 7+ | surface, `control` border | border secondary | | | sunken, `disabled` | ring on focus; errors under the field, from blur on |
| Composer | 8 | Concierge's: `rounded_xl`, `input` border, surface, `shadow_sm`, min 72, max 40% of centre | | | focused: border text (no ring) | replaced by the approval card | pickers are ghost buttons with a chevron; Send is icon-only and turns into Stop while working with nothing to send; a drag of files lights the border in text colour (Concierge uses amber) |
| Approval / question card | 6, 8 | Concierge's `attention_card` (`rounded_xl`, border, surface, `shadow_sm`) with the needs mark | | | | | Allow (primary), Allow for this session, Deny; tool and arguments in `mono` |
| Menu (PopupMenu) | 7+ | raised, `radius.lg`, 200 to 320 wide, items 26 | hover surface | | check column | `disabled` + reason | accelerators right, 12 secondary; `.scrollable(true)` for data menus |
| Command palette (⌘K) | 15 | raised, `radius.lg`, 640 wide (≤ 70% W), top at 15% H; input 44, 14 px; rows 32 | hover surface | | 7% ink row | listed with the reason | groups Commands, Workspaces, Chats, Files; ≤ 10 rows visible, `uniform_list` |
| Toast | 7+ | raised, `radius.lg`, 360 wide, bottom right above the dock bar, 16 from the panel edges, ≤ 3 | | | | | mark, 13/500 title, 12 body, one text action, close; info and finished go after 6 s (paused on hover or focus); failed stays and is announced |
| Dialog | 7+ | raised, `radius.lg`; 440 / 560 / 720; padding 20; title 16/600; the frame dims the window | | | | | Cancel then confirm, right-aligned; Escape cancels; hide open popovers while it is up (`docs/gpui.md` §Dialogs) |
| Status pill (20) | 7+ | §2.3, `rounded_full` | | | | | `flex_none`; one per row |
| Keycap | all | Concierge's `keycap`: mono 11, `rounded_md`, `border` | | | | | ⌘ ⌥ ⇧ on macOS, Ctrl Alt Shift on Linux |
| Board card (80) | 7 | surface, `border`, `rounded_lg`, padding 10 × 12, §3.4 lines | border `control` | | keyboard selection: 7% ink + ring | n/a | Needs you: needs-colour border; dragging: floating shadow and a dashed `control` placeholder; tracker issues (phase 14) show the key in `mono.small` instead of a mark |
| Board column well | 7 | sunken, `radius.lg` | | | drop target: `drop_target.background` | | collapsed: 132 wide, name and count |
| Empty state | all | the frame and header stay; one sentence in secondary and one text-button action | | | | | "No projects yet. Open project…"; "Nothing in review."; a column shows a 38 tall dashed box with one sentence |
| Loading | all | the final layout with flat `skeleton` bars at real text heights | | | | | no shimmer; no layout shift |
| Error in a block | all | failed mark, one sentence with when it was last good, Retry | | | | | never a window-wide banner; announced |
| Tooltip | all | raised, 12 text, ≤ 280 wide, no arrow | | | | | |
| Failure row | 8 | failed mark, one sentence, disclosure for the provider's text, the recoveries that kind earns | | | | | rate limits count down in `tnum` |

### 4.2 Keyboard focus ring

- 2 px `ring` (ink), 1 px gap where there is room; radius = the element's + 3.
- In virtualized lists the ring is drawn inside the row (inset `BoxShadow`, spread 2, blur 0) so
  neighbours can't clip it.
- Keyboard focus only; verify gpui-component's Buttons don't ring on pointer clicks (§6 Q11).
- F6 / ⇧F6 cycle sidebar, centre (composer), right panel, dock; each remembers its last focus. ⌘J
  jumps to the oldest Needs you session and focuses its approval card or composer.

### 4.3 Escape closes the nearest layer

Top first; Escape closes the first open one and stops: (1) composer autocomplete (`@`, `/`, `#`) via
`capture_action`; (2) a menu or popover; (3) the palette or shortcut reference; (4) a dialog (as
Cancel); (5) a board drag (the card goes back); (6) a find bar in the timeline, diff or terminal;
(7) Settings, back to the previous view; (8) History's ticked rows, which it unticks. With nothing
open it does nothing: it never clears the composer or stops an agent. A focused terminal gets Escape itself unless a layer above it is open.

---

## 5. Taste-skill review

`lint.mjs --app` and `inspect.mjs --app` on an HTML mock of these tokens (workspace view and board,
light and dark, Linux and Mac chromes) at 960, 1280, 1440, 1920 and 2560, plus screenshots read by
eye. The revision-2 mock puts a black terminal, a white browser and a teal photo behind the window
and blurs them at 40 px, so the worst case shows.

**Revision 1, three rounds** (findings and fixes still hold): FAIL overflow at 960 (title band) →
narrow rules; FAIL edge text → 16 px region padding; hero-void under a short session →
bottom-anchored timeline; by eye: a second status mark on the PR pill, `+188 −0`, pickers without
chevrons, a truncated footer, waiting cards lost on the board → each fixed (§2.3, §2.4, §4.1, §3.5,
§3.4); board overflow at 1280 → expanded-column count from the board's own width.

**Revision 2, two rounds:**

| Finding | Fix |
| --- | --- |
| lint WARN `glass`: backdrop blur | Kept on purpose (user's request, Concierge's family trait); contrast guaranteed by the tint floor (§2.2) |
| lint WARN `shadow`: composer at rest | Concierge's `shadow_sm` on the composer; the skill allows a composer's shadow |
| lint WARN `mono`: keycaps | Concierge's keycaps are mono; kept for the sibling look |
| FAIL `edge-text` at 960 on the board: with the 252 sidebar and the panel inset, the third column was cut at the window edge | column minimum 212 (was 224), so three columns fit the 700 panel exactly (§3.4) |
| By eye: at 1440 five 220 px columns truncated names ("the-new-ense…") while stats had room | stats moved to line 3 beside the time; names take line 1 whole |
| By eye: light chrome over a black terminal reads mid-grey and Concierge's muted grey went faint on it | darker secondary and the tint floor (§2.1, §2.2) |

Round 2 result: **0 FAIL** in every view. Remaining warnings, defended: `no-data-hue` (the marks
read as a chart; a screen carries hue only while something needs you); `panel-void` / `hero-void` /
`blank-gap` (a short sample session and nearly empty board wells, which stay full height as drop
targets); `heavy-borders` (the needs-colour border on waiting cards is the point, and the other two
are the simulated desktop); `tiny-text` on the board (12 px card meta; dense end of the skill's range,
nothing under 11).

App critique questions on the round-2 screenshots: the workspace view's biggest block is the
timeline ("what is this agent doing"); the board's question ("what waits on me") is answered by the
bordered cards and the Needs you row; every region shares the window's edges; colour appears only on
status, diff counts and the primary; the mock's panel totals are computed from its rows; zeros print,
missing stats are a dash; every swatch is the mark itself.

---

## 6. Open questions, with recommended defaults

1. **Share Concierge's chrome code, don't copy it.** Settled in phase 7 (its Q1): `window_frame`,
   `background_blur` and the dialog dim were already in `ensemblr-ui`; phase 7 adds
   the title band (`title_bar.rs`) and the content panel and raised controls (`chrome.rs`) there,
   and Concierge draws through them with the same pixels. `ensemblr-desktop` holds only the tray,
   open at login and the single instance.
2. **Concierge's own chrome fails the worst case** (muted text 2.4:1 light and 1.5:1 dark on its
   0.70 / 0.60 chrome; dark primary text 3.8:1 over a white window). **Default:** raise Concierge to
   the same floors when the code moves (a Concierge issue, out of TSC-312's scope).
3. **Tint floor values.** 0.88 / 0.90 keep 4.5:1 for 12 px secondary text over any window; the blur
   shows less than in Concierge. **Default: those floors**; a lower tint would need a larger minimum
   text size on the chrome.
4. **Minimum window 960 × 600 or 960 × 540** (quarter tile on 1080p). **Default: 960 × 600.**
5. **The dock spans centre and right panel.** **Default: span.**
6. **Density.** One density in v1 (44 px two-line rows). **Default: one.**
7. **Reduce motion source.** **Default:** an Appearance setting System / On / Off; System reads
   macOS's `accessibilityDisplayShouldReduceMotion` and the XDG portal's
   `org.gnome.desktop.interface enable-animations`, else Off.
8. **The Ensemblr mark** in the title band (Concierge shows its `brand_mark`). It isn't designed.
   **Default:** an ink glyph drawn from the product's own object (a worktree's branching), never a
   letter in a square; blue stays off it.
9. **Control borders at 1.4:1** (Concierge's `input.border`) fail WCAG 1.4.11's 3:1. **Default:**
   keep for v1 (inputs also have labels, fills and a 15:1 ring); add "Increase contrast" with
   phase 15, which would apply to both apps.
10. **Syntax and terminal colours.** v1 keeps gpui-component's default `highlight` per mode, as
    Concierge does. **Default:** phase 9 builds the 16 ANSI colours from §2.5's sets, checked with
    the same script.
11. **gpui-component's ring on pointer clicks.** **Default:** check in phase 7's first snapshot.
12. **Phase 7's goal line** ("designed fresh in Concierge's visual language") now matches this
    revision; ADR 0116 calls Concierge a baseline. **Default:** keep the line and point it at this
    file.
13. **An ADR?** Yes: the family baseline, blur with tint floors, blue for needs-you, status shapes
    and the minimum window cut across phases 7 to 15. Adopted as ADR 0119.

This file is `docs/plan/ensemblr/design-language.md`, referenced from phases 7 to 15; phase 7's
`design/shell.md` covers only the shell.

---

## 7. ADR 0119

The decision this file serves is `docs/adr/0119-ensemblr-wears-concierges-frame-and-its-one-colour-means-an-agent-needs-you.md`:
Concierge's look as the family baseline with its code shared in `ensemblr-ui`, blur with tint
floors, blue only for needs you, state as a shape first, working marks in step (30 fps, ADR 0161), and the
960 × 600 minimum window.
