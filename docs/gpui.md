# GPUI notes

Quirks of GPUI and gpui-component met while building the Linux UI, and how
the code works around them. Versions: `gpui-kit` and `gpui-component` 0.9.1,
with both apps running on the `gpui-fast` 0.1.14 core (ADR 0015, 0151), on
KWin 6.7.5 under Wayland. Recheck an entry when either is bumped; most of
them are details of one release.

## Windows and the root

`gpui::open_window` (gpui-kit's, not GPUI's own `App::open_window`) wraps the
view in `gpui::base::Root`. Every Root plugin registered at that point
joins in. gpui-component registers one in `gpui_component::init`, and it:

- sets the window's rem size to `Theme::font_size`,
- sets the root surface's font, text colour and an opaque
  `tokens.background`,
- wraps the surface in `window_border()` when the window draws its own
  decorations.

`window_border` rounds its frame by the theme's `window_radius`, square by
default, and draws it in the theme's `window_border` colour. On Linux it
adds a 20 px padding for its shadow. With an opaque window background that
padding shows as a black band around the window.

Plugins run in the order they were registered, and the registry is never
reset. `crates/ensemblr-ui/src/window_frame.rs` uses that to replace
the border: a plugin registered before `gpui_component::init` takes the
surface of a window that asked for it, and one registered after it drops
`window_border`'s wrapper and draws its own frame. A plugin can't be
unregistered, and gpui-component's plugin type is private.

Inside a `RootPlugin`'s hooks you can't read the `Root` entity: they run
inside `Root::render`, while it is being updated. Decide per window from
state you set beforehand. The frame keys a global on the window id, set
while the view is built. The plugin's own `Render::render` runs later, when
the Root's layers lay out, so it can read the Root and what hangs off it,
such as `window.has_active_dialog`.

## Dialogs

gpui-component lays a dialog out inside the client inset, but the backdrop
under it comes from gpui-base's dialog host: a `deferred` `anchored` at the
surface's origin, as large as the whole surface. It paints the theme's
`overlay` over the shadow band and over the frame's rounded corners. The
theme sets `overlay` transparent, so the backdrop still catches clicks and
Escape but paints nothing, and the frame's plugin layer dims the window's
own shape while a dialog is open. Sheets read the same colour, so a sheet
opens without a dim.

A dialog enters with `DialogEntrance::SlideDown` unless told otherwise:
for 250 ms its top is its resting top times the fade's progress, so it
drops in from the window's top and climbs back up as it closes. Anything
that measures the dialog as it draws measures it on the move. `dialog::place`
centres a dialog on the height it measured, so under the slide every frame
moved the centre the dialog was sliding to: it jittered in and out, and
showed above its place before it settled (gpui-component 0.9.1). Every
dialog opens with `DialogEntrance::Fade` instead, which draws it where it
rests from the first frame, at opacity 0 on that frame, so the frame that
measures it never shows.

Layout snaps what it draws to the device's pixel grid (half a logical
pixel at scale 2), so a dialog whose centred top fell between two pixels
measured a pixel taller or shorter by turns, and moved a pixel on every
redraw after it settled: a caret's blink or a hover was enough.
`dialog::place` rounds the top to the grid before it lays the dialog out.

`has_active_dialog` turns false as the exit
begins, while the dialog is still fading out, so the frame's dim and
shadow follow the dialog's own fade (`dialog::fade`) rather than that
flag. Snapshot tests reduce motion, which skips every entrance; a test of
the motion advances the test clock between draws.

A `Popover` paints above the dialog layer. A dialog opened from a button
inside an open popover, such as the question before removing something,
comes up behind the popover's panel, which covers its buttons. Hide the
popover while a dialog is up: give a controlled one `open && !dialog_up`,
with `dialog_up` read from `window.has_active_dialog(cx)` in the view's
`render`. The Task header does this for its Collaborators and Publish
panels (`apps/concierge/crates/concierge-app/src/ui/task_view/header.rs`). The view still
holds the panel as open, so it comes back when the dialog closes and shows
how the request went.

A dialog draws in Ensemblr's Main window without an overlay of its own: the
window's `Root` draws the dialog layer after the content.

Both apps open and close dialogs only through `ensemblr_ui::dialog` (ADR
0266), because the library's own calls act by position (gpui-component
0.9.1):

- `window.close_dialog` closes the newest dialog, whichever it is, so a late
  answer closes a question that opened over the one it was for. The module
  keeps its own stack per window and closes a dialog only from the top.
- `on_ok` and `on_cancel` returning `true` close the newest too. The module
  returns `false` from both and closes by itself.
- The host binds Enter to `Confirm` before key-down. Its `on_ok` must
  propagate so a focused control can receive key-down and click on release.
  Tests of buttons send both down and up; `simulate_keystrokes` sends down only.
- DialogBody > Input unbinds only `input::Enter`. Capture consumes held Enter
  before controls arm; fresh presses dispatch that action synchronously to
  the focused handle. Input processing and body handlers run first, preserving
  multiline editing and Link, Reply and attachment actions. Only a passed
  action defaults to submission in the body bubble.
- Default Enter belongs to dialog focus or the exact initial list focus,
  or a field that passes its action on. The bubble checks the current focus
  still belongs to that body, including actions dispatched through an old
  field handle after focus moved elsewhere. Only an idle ready Primary or a
  titleless search result submits. A body button or row owns its keyboard
  click; a radio chooses on key-down. Cancel leaves, and a focused submit
  button can activate any ready variant on release. Held presses are consumed
  over both body and footer, including when a fresh press opened another dialog.
  Covered openings consume Enter, and native/footer callbacks defer against
  their own opening identity rather than looking up whichever dialog is newest.
  An open pick menu handles Confirm before body key-down; its choice consumes
  the press, so releasing Enter cannot activate the dialog's submit button.

## Rounded corners

Content masks are rectangles. `rounded_*` plus `overflow_hidden` rounds the
element's own background and border, but its children still paint into the
corners. Anything that touches a rounded corner must be transparent or
round its own corners. The Main window keeps the title bar and sidebar
transparent and insets the content panel, so only the frame paints at the
window's corners. Zed rounds its windows the same way.

## Shadows

A drop shadow (`BoxShadow { inset: false }`) reaches 3 × `blur_radius` past
its rectangle: the shader treats the blur as a standard deviation. GPUI
doesn't paint past the window surface, so a shadow that reaches further
than the client inset ends in a hard line. Keep
`3 × blur + offset + spread` inside the inset.

A drop shadow also fills the area under its element. Behind an opaque
background you never see that. Behind a translucent one it darkens
everything.

CSS reads a blur as twice the deviation, so a recipe copied from CSS paints
twice as wide in GPUI.

Stock GPUI bands soft shadows, dark ones worst. The surface and gpui-fast's
layer tiles are 8-bit `BGRA8Unorm` and GPUI doesn't dither, so 0.4 black
over the dark page's `#1b1a19` falls through about 11 levels, some of them
20 px wide at a 32 px blur. The shader's four samples across the blur stay
within about 1% of the exact Gaussian, so they aren't the cause, and no
recipe fixes it: stacked small blurs sum to the same gradient. Both apps
build GPUI's renderers from `vendor/` with a dithered shadow shader
(ADR 0167), so shadows with a blur get one level of noise and no bands.
After a GPUI bump, check that `[patch.crates-io]` still applies:
`vendor/README.md` has the steps.

Inset shadows paint after the background, and with `blur_radius: 0` they
draw a crisp ring with antialiased, concentric corners. The frame uses one
as a 1 px rim inside its edge.

## Borders

`border_1`, `border_t_1` and the like only come in whole logical pixels,
and `Styled` has no method for any other width. At a fractional scale a
1 px border lands across two device pixels and looks soft and heavy. For a
hairline, set `style().border_widths` to `px(1. / window.scale_factor())`.

`Styled::border_dashed` dashes a border at its width and colour. The
Board's placeholder and the composer's AFK border use it.

A `div` paints its border after its children, so a child that sits on the
border, such as a resize handle centred on the edge, gets the line drawn
across it. Put the bordered element and the handle side by side in a
positioned parent, the handle last. The dock's top edge does this
(`ensemblr-app/src/ui/main_window.rs`).

## Wayland and KWin

With `WindowDecorations::Client` the surface has an alpha channel whatever
`window_background` says, so transparent pixels show the desktop.

`window.set_client_inset(px)` sets the xdg window geometry: the compositor
treats the inset as shadow, not window. gpui-component's dialogs and sheets
read it back with `window.client_inset()`. Keep calling it while the window
is tiled: clearing it makes the first resize after a restore count the
shadow twice.

KWin sends `tiled_*` only for the edges of a tile that touch the screen. A
window in the top-left quarter is tiled top and left, but not right or
bottom, even with other windows against those edges. So the frame squares
every corner once any edge is tiled, as GTK does. Squaring corner by corner
left the quarter's bottom-right corner round.

KWin 6.7 no longer offers `org_kde_kwin_blur`. It offers
`ext_background_effect_manager_v1`, which GPUI's `Blurred` background now
uses, falling back to the KDE protocol where it is missing. The apps still
ask for the blur themselves, because they need the compositor's
`capabilities` and their own region.
`crates/ensemblr-ui/src/background_blur.rs` binds it on GPUI's own
`wl_display` through `wayland-backend`'s guest mode and attaches the effect
to GPUI's `wl_surface`. Things that matter:

- GPUI's inherent `Window::window_handle()` returns its own
  `AnyWindowHandle` and hides the `raw_window_handle` trait method. Call
  `HasWindowHandle::window_handle(window)` for the raw surface.
- The protocol says the blur region is in surface coordinates. KWin reads
  it from the window geometry's corner, so with a client inset the region
  starts at the frame, not at the surface's origin.
- A region is whole logical pixels. At a fractional scale its edge can't
  follow a rounded corner smoothly: rows that reach past the curve blur a
  staircase of desktop outside the window, and rows inside it leave a
  staircase of sharp desktop inside. Keep the rows inside the curve and
  cover the edge with something nearly opaque.
- Setting a blur region on a destroyed surface is a protocol error, which
  ends GPUI's connection too. Only touch the effect while the window draws.
- Join once per app. A join binds a `wl_registry` and a `wl_compositor`,
  neither of which can be destroyed, so a join per window would leave two
  objects on GPUI's connection every time a window opens.
- The manager reports its `capabilities` when bound and whenever they
  change; KWin drops `blur` while its Blur effect is off.
  `background_blur::available` follows them, and
  `window_frame::see_through` paints the chrome opaque when nothing blurs,
  which is also the case wherever the protocol is missing (GNOME, Sway,
  X11).
- Keep `window_background` at `Transparent`. With `Blurred`, GPUI makes its
  own effect object for the surface, and the protocol allows one per surface
  (`background_effect_exists`). On a compositor with only
  `org_kde_kwin_blur` it blurs the whole square surface.

`WAYLAND_DEBUG=1` traces every request. Run the binary inside
`nix develop`: GPUI loads libwayland with `dlopen`, and outside the shell it
panics with "The wayland library could not be loaded".

## Title bar

gpui-component's `TitleBar` draws square, full-height window controls you
can't restyle, and blends `title_bar` with `background` in a gradient even
when `title_bar` is transparent; override that with `.bg(...)`. The Main
window draws its own title bar
(`apps/concierge/crates/concierge-app/src/ui/main_window/title_bar.rs`), which has to:

- start a move on the first mouse move after a press, not on the press, or
  a double click never arrives,
- maximize on `ClickEvent::click_count() == 2`,
- open the desktop's menu with `window.show_window_menu` on a right press,
- stop a control's press from reaching the bar (`prevent_default` and
  `stop_propagation` on mouse down),
- offer only what `window.window_controls()` says the desktop supports, and
  no controls at all under server-side decorations.

## Tooltips

GPUI's own `.tooltip(..)` lays the tooltip out at its smallest size and
puts it at the pointer. Text that wraps then measures as its longest word,
so a long line comes out as one unbroken line. A tooltip that would pass
the window's right edge flips to the pointer's left. One too wide to fit
there is clamped with `origin - right - window_right` where it means
`origin - (right - window_right)`, so it jumps to x = 0, inside the client
inset, and still runs off the right side. It never accounts for the client
inset.

gpui-component's `Tooltip` sets no width either, and a `Button`'s
`.tooltip(..)` builds one with no way to pass another view: its builder
field has no setter. `Interactivity::tooltip` is public, though, so
`ensemblr_ui::tooltip::Tipped::tip` sets GPUI's tooltip on any
`InteractiveElement`, a `Button`'s base included. The `Tip` it shows
measures its own text, sets an explicit width, and draws its card through
`anchored()` at a position it picks, so GPUI's clamp never runs. gpui-component's
`Clipboard` and `Switch` aren't interactive elements; put the tip on a div
around them.

Tooltips nest: a row with a tip can hold a button with its own. GPUI draws
one tooltip per window, the last registered of those showing:
`prepaint_tooltip` walks `tooltip_requests` in reverse, a parent registers
before its children, and a tip still in its delay registers nothing. On the
button, the row's tip stays until the button's delay ends, then the button's
tip replaces it; leaving the button brings the row's back. The queue's rows
used to rely on this for the command tip; their card (below) gives way to an
action's tip itself (scene `queue-card-action`).
`hoverable_tooltip` exists, but a card drawn through `anchored()` seems to
lay out at zero size, which would leave GPUI no bounds to hit-test for "the
pointer is on the tooltip". That is read from the source, not tried; the
house `Tip` is not hoverable (`gpui-fast` 0.1.14, `elements/div.rs`,
`window.rs`).

A hover card the pointer may enter (the compute queue's job card) can't be a
tooltip, and isn't one. A row is rebuilt every frame by a virtualized list, so
the open card lives in an entity (`state::agent::job_card::JobCard`) that
the rows tell where the pointer is through `on_hover` (`row`, its actions,
the card). The card is drawn by a `canvas` over the hovered row: in its
prepaint, where the row's bounds of *this* frame are known, it lays the card
out with `AnyElement::layout_as_root` to learn its height, places it with
`tooltip::place_beside` (else under or over the row), and hands it to
`window.defer_draw`, which draws it last with no clip. Crossing the gap is
safe because the card is wrapped in an invisible, `occlude`d halo as wide
as the gap; the entity also waits 160 ms before closing, and moves the card
at once when the pointer goes to another row. An element whose row was
scrolled away gets no leave event, so the panel closes the card itself, reading
the open card first and writing only to close it: a write on every frame
makes every reader draw again on the next (gpui-fast retains views).

A headless scene can show a real tooltip: dispatch a `MouseMoveEvent`,
`advance_clock` past the 500 ms delay, and run until parked.

A press hides a tooltip that shows, but not one still waiting out its
500 ms delay (`gpui-fast` 0.1.14, `elements/div.rs`, the `MouseDownEvent` listener of
`register_tooltip_mouse_handlers`). Click within the delay and the tooltip
opens after the click: over the menu or dialog the click opened, with its
words from before it ("Hide the dock" once the dock is hidden), where the
element was. GPUI also re-arms the delay on its own after a redraw, so a
time limit isn't enough: `Tipped::tip` notes where each press on its
element was, in the capture phase, and draws nothing while the pointer is
still there.

## Text selection

gpui-component selects text across the whole window, the way a web page
does. A left press that no control claims starts a selection, and moving
the pointer carries it to the nearest selectable text, even text far from
the press. Buttons and inputs claim their presses with
`GlobalState::suppress_text_selection` in their mouse-down handler; a plain
`div` with `on_click` doesn't. Without a claim, a click on a sidebar row that
moves a pixel selects part of the Task's history.

A window move or resize makes it worse: the compositor keeps the release,
so a selection the press started never ends and follows the pointer until
the next click.

`no_text_selection` in `crates/ensemblr-ui/src/parts.rs` claims every
press on an element and its children. The title bar, the sidebar, the
notices, the Task's header and footer, the Outputs panel and the frame's
resize bands use it, so only the history starts a selection.

The claim has to run before the selection's own listener, which sits on the
`Root` under the view. Listeners fire children first, so a claim works on
anything inside the view or painted over it, and does nothing on a
`RootPlugin::decorate` wrapper such as the frame's outer `div`.

Every left press clears every selection in the window, in the capture
phase, before anything under the pointer hears it; a right press doesn't.
So a context menu's Copy finds nothing selected when it runs. Read
`TextSelection::selected_text` while the menu is built and copy that, as
`apps/concierge/crates/concierge-app/src/ui/task_view/menu.rs` does.

`TextView::markdown(id, text)` keeps its `TextViewState` in element state,
out of reach. To select a message whole (`TextViewState::select_all`), make
the state yourself and draw it with `TextView::new(&state)`;
`apps/concierge/crates/concierge-app/src/state/transcript.rs` keeps one per message.

`SelectableText` can't select all: it paints no selection for a select-all
and copies nothing for one. Its runs also take `document_order` 0 unless
told otherwise, while each selectable `TextView` takes its order from a
counter only gpui-base can read. The order decides which participants a
drag across several of them covers, and from which end, so plain text
between `TextView`s gets the wrong part selected. The user's messages are
`TextView`s too: their text goes in as escaped Markdown paragraphs with a
hard break per line (`ensemblr_ui::markdown::verbatim`), so it shows and
copies exactly as typed.

`Root` binds Ctrl+C to copy the window's selection, trimmed, wherever the
keyboard is. Ctrl+A is bound only in the `TextView` and `Input` contexts,
to `input::SelectAll`. Each `TextView` tracks its own focus, so a click
into a message gives it the keyboard, and the history catches that
`SelectAll` with `capture_action` to select the message under the pointer
instead. Don't give the history a focus handle of its own: GPUI focuses a
`track_focus` element on any left press inside it that no handler
default-prevents, so clicking a tool call's row or an attachment chip would
take the keyboard from the composer.

## Theme

`ThemeConfig` JSON keys don't always match the field names: `link`,
`link.hover`, `link.active`, `drag.border`, `progress.bar.background`,
`slider.background` and `description_list.label.*`. Unknown keys are
ignored without a warning, so check new keys against the `rename`
attributes in gpui-component's `theme/schema.rs`. Colours a config leaves
out fall back to gpui-component's defaults for its mode.

To use your own themes, set `Theme::light_theme` and `Theme::dark_theme`,
then call `Theme::change(mode)`. `Theme::update` alone doesn't reload when
the mode is unchanged. `Theme::sync_system_appearance` goes through
`change`, so it picks them up.

A config without `highlight` keeps whatever syntax theme the last config
had, so switching modes can leave light syntax colours in dark mode. Copy
the registry default's `highlight` into each config.

## Type and sizes

`text_sm`, `text_xs`, `size_4`, `rounded_xl` and the rest are rems, and the
rem is `Theme::font_size`. At 15 px, `text_sm` is 13.1 px and `text_xs` is
11.25 px. Changing the base size moves every one of them.

GPUI's default line height is the golden ratio, 1.618, which makes body
text look stretched. Set `style.text.line_height` on the root.

`items_baseline` doesn't line up text of two sizes. GPUI's text gives Taffy
no baseline, so Taffy aligns the bottoms of the line boxes and the smaller
text sits low. GPUI centres a line's ascent and descent in its line height,
so with one line height for both, the baselines differ by half the
difference in ascent minus descent. Storage's total
(`apps/concierge/crates/concierge-app/src/ui/settings/storage/totals.rs`) sets one line
height and moves the note down by that much, with the metrics from
`cx.text_system()`. On Linux `TextSystem::descent` comes back negative,
which also makes `TextSystem::baseline_offset` wrong there; use the
absolute value.

A button's icon follows the button's size: `.large()` gives 1.5 rem icons
next to 1 rem labels. Small and medium buttons both use `text_sm`; small
buttons and inputs are 1.5 rem tall, medium ones 2 rem.

A `Button` centres what it holds, and the box that holds its label isn't
styled from outside (`content_style` is crate-private); `justify_start` on
the button moves nothing. For a left-aligned label, give the button a
`flex_1` child with the text instead of `label`.

A `Button`'s `label` already cuts itself short with an ellipsis when the
button is narrower than it. Cap the button, `max_w_full()`, rather than
swap the label for a child that truncates: the button takes its accessible
name from `label`, and a child gives it none. Settings' pickers do this.

A `Button` in a plain `div` inside a `v_flex` stretches to the column's
width, and its label sits in the middle of it. Put a lone button that
should sit on the left in an `h_flex` instead, as Settings' Network pane
does for Dismiss.

A `Button` draws a border only for the default and outline variants. A
custom variant (`ButtonCustomVariant`) draws none, and mixes its normal
colour towards black, so it comes out darker than the colour you gave it.
Styles set on the button itself (`.bg`, `.border_1`, `.border_color`) apply
over the variant's normal state, while hover and press still take the
variant's colours.

A `ButtonGroup`'s selected outline button is barely tinted, and in dark
mode it is hard to tell from the rest. The Automation editor's Trigger
kinds keep `.selected(true)` for the toggled state and also set `.bg` and
`.text_color` on the chosen button (`ensemblr_ui::parts::picked_segment`).

`TextView` takes its font size from the surrounding text style. Set
`text_size` on a wrapper to size markdown. `TextView::style(TextViewStyle)` is folded onto
the theme's style rather than replacing it: `heading_font_size` resizes
headings (level 1 is otherwise 2 × `heading_base_font_size`), and `table`
and `table_cell` take a `StyleRefinement`, e.g. a transparent background
for a table on a tinted surface.

Text in a row (`h_flex`) doesn't wrap. A flex child is at least as wide as
its content, so one long line runs past the window's edge. Give the row's
child `min_w_0` to let it shrink and wrap, as a notice in the
timeline does (`crates/ensemblr-ui/src/timeline/draw/notes.rs`). For a
single line cut short, use `truncate`.

Keep `min_w_0` off text inside a column (`v_flex`). When Taffy measures the
column at its min-content width, it hands each child that sets a minimum
width that minimum as its available width. With `min_w_0` that is zero, and
the text wraps at zero width. GPUI's text keeps that size and returns it for
every later unbounded measure. The column's flex basis then comes out as
wide as its other children (zero if it has none), the row's flexible
children take the rest, and
the text wraps in a sliver. A notice with its Open network settings link in
a column under the text did this, wrapping the text to the link's width. Put
`min_w_0` on the column, the row's child, and not on the text inside it.

Fonts load with `cx.text_system().add_fonts(...)` and are named by their
typographic family. Static TTFs are what is known to work. An element's
`font_family("monospace")` goes through fontconfig; use
`cx.theme().mono_font_family` to get the bundled mono.

## Fonts

The first line GPUI shapes in a font it hasn't matched before (a family,
weight and style) costs a frame on Linux. cosmic-text works out the font's
fallback order once, and to do it opens every face installed whose weight
differs from the font's, to see whether it's a variable font that covers it.
That took about 9 ms on the bench's machine and made the frame that opened
the dock 15 to 22 ms long; prewarmed, the dock's worst frame is 6 ms.
`TextSystem::prewarm_fonts` does the matching for the fonts it's given: call
it on the background executor before the font is first drawn, as
`ensemblr-app`'s `ui::terminal::prewarm` does for the terminal font and its
bold and italic. It holds the text system's lock while it runs, so a frame
that shapes text in the meantime waits for it.

## Markdown tables

gpui-base lays a table out one of two ways, chosen in `render_table`
(`text/node.rs`), and neither fits Claude's tables. The default layout
measures the columns but clips what doesn't fit, with no way to scroll to
it. The scrolling layout, which a
`table` style with `overflow.x = Some(Overflow::Scroll)` turns on, won't
let a column shrink below half its widest cell, kept between 160 and
480 px by private constants, and draws no scrollbar: the box scrolls with
a trackpad or Shift+wheel, and with a plain mouse wheel looks cut off.
Its scroll handle is private, so nothing outside can draw one.

So Claude's tables are drawn by Concierge (ADR 0061).
`crates/ensemblr-ui/src/markdown/table.rs` registers a
block parser and a block renderer through `MarkdownExtensions`, and every `TextView` of Claude's text takes them
with `.plugin(markdown::Answer)`. The Question preview takes
`markdown::pane_tables()` instead, which leaves the table on the pane's
surface. A table never grows past the column it sits in (ADR 0135).
Build each `MarkdownExtensions` once and clone it: every new set
gets a new revision, and a `TextView` given one it hasn't seen parses its
text again.

- Column widths come from `model::table::column_widths`: each column's
  floor is its longest word, at most 160 px, and the widest columns wrap
  down to one common width before the narrow ones give anything. A short
  column, its widest cell at most 140 px, keeps its line until the others
  are at their floors. Below the floors the table scrolls. Words are split at whitespace and measured
  with the style the table is drawn in, plus a space; without it a column
  exactly as wide as a word wraps before the space after it, and the next
  line starts with that space. GPUI also breaks after `/`, so a URL wraps
  more readily than we measure.
- A block renderer gets no layout. A `canvas` in the wrapper around the
  table's box records the wrapper's width in the table's keyed state
  (`window.use_keyed_state`, which re-renders the view that drew it on
  `notify`), so the layout is right from the second frame. The snapshots
  draw twice for this.
- The sideways scroll is gpui-base's own recipe: a box with
  `overflow_hidden` and `track_scroll`, and a `ScrollableMask` beside the
  scrolled element, not in it, which takes a sideways swipe or Shift+wheel
  and leaves a plain wheel to the history. `Scrollbar::horizontal` sits in
  a strip left free under the rows and hides at rest like every bar; the
  fade at the right edge says there are more columns.
- The look comes from the theme: `border`, `table_head` and
  `table_head_foreground`, `semantic_tokens().colors.surface` and
  `radius.md`, the values gpui-component gives its own tables.
  `TextViewStyle`'s `table`, `table_head` and `table_cell` no longer do
  anything for Claude's text. The corner behind "Copy table" is filled
  with what the table is on: `surface` for a box, `muted` for the Question
  preview's pane.
- `TextView::markdown` parses a cell as a whole document, so a cell that
  starts with `-`, `# of users`, `1.`, `> 5 ms` or `<br>` would draw as an
  empty list, a heading, a list, a quote or an HTML block. `inline` in
  `crates/ensemblr-ui/src/model/table/inline.rs` escapes the marker at
  the start of a line and unescapes the table's `\|`, so a cell stays inline.
  Three backticks that close on the same line are a code span and are left
  alone.

Every cell is a `TextView` of its own. A view takes its place in the
window's selection order when its paint ends, and a cell's ends before the
message around it, so the cells count as coming before their message, and
a selection that took both would copy them out of order. So the cells
take part in selections only while the pointer rests on the table with no
button held (`TableState::armed`); a drag that started in a cell drops
them once it leaves the table. Selecting in one cell, or from one cell
into another, works, in reading order. A selection of the text around a
table never reaches the cells and copies the whole table in its place, a
line per row and a tab between cells (the node's `text`). A plugin's block
is atomic in gpui-base 0.9.1 (`custom_block_is_selected`, `text/node.rs`),
so a drag from the text into a cell takes the whole table, as a drag over
it does. A drag from a cell out of the table selects nothing: the cells
leave selections when the pointer leaves, and gpui-base drops a selection
once the view holding one of its ends stops taking part
(`endpoint_departed`, `text_selection.rs`). `ui::markdown::tests` pins each case. "Copy table",
in the box's corner while the pointer is over it, copies the table as
Markdown.

Selection scopes (`TextSelectionScopeId`, `.text_selection_scope(...)`)
can't keep the cells apart instead: gpui-component's `Root` makes the
window's scope its dialog's, its sheet's or the default again every time
it renders (`WindowState::prepare`), which undoes any other scope a frame
later.

An absolutely positioned element with no offsets goes where it would have
gone in the flow, after its siblings, not at the parent's top left. A
`canvas` that measures or hit-tests its parent needs `.top_0().left_0()`.

## Markdown code blocks

A code block in Claude's text keeps gpui-base's own block, so it selects
with the text around it and keeps its syntax colours, and gets a header,
its language and "Copy code", from
`crates/ensemblr-ui/src/markdown/verbatim.rs`, through
`TextView::code_block_actions`. That hook draws an element at the block's
`top_2`/`right_2` and tells it nothing else: no hover group, no width. A
`block_parser` taking `Code` over would have to draw the code in a nested
`TextView`, which the window orders before the message, as the table's
cells. So the block's style hides its overflow (`StyleRefinement`'s
`overflow_hidden`), and a `canvas` in the header reads the block's bounds
from `window.content_mask()`, which that hidden overflow sets for its
children: a hitbox of them says when the pointer is over the block, and
their width lays the header out from the next frame. gpui-base wraps code
at the block's width, so hiding the overflow cuts nothing off. The style
also gives the block 32 px of top padding, so the button never covers the
first line.

An element made `invisible()` registers no tab stop, so a button that
shows only on hover is out of the keyboard's reach. "Copy code" stays in
the tab order at `opacity(0.)` instead. `InteractiveElement::in_focus`
won't show it when focused: it applies when an ancestor has focus
(`FocusHandle::within_focused`), not a descendant, so it showed every
button in Ensemblr, whose timeline holds the focus. The block's state
listens with `cx.on_focus_in`/`on_focus_out` on a handle the button's
wrapper tracks, and shows it while the keyboard is on it
(`window.last_input_was_keyboard()`).

## Syntax highlighting

Seen on gpui-component 0.9.1. `crates/ensemblr-ui/src/highlight/grammars.rs`
works around each of these, and its test highlights a sample of every
language and checks the colour of a keyword, a string and a comment.

- `LanguageRegistry::language` looks a name up exactly, then in
  gpui-component's own short alias list (`js`, `ts`, `rs`, `py`, `sh`),
  case-sensitively. ```` ```jsx ````, ```` ```golang ```` and ```` ```tf ````
  stay plain until another name is registered for the same `GrammarConfig`.
- A capture on a node nested in another's overrides it, so a query made of
  two puts its base first: C's before C++'s. On the very same node the
  first match wins (`highlighter.rs`, `match_styles`), and tree-sitter
  returns a pattern rooted at an ancestor before one rooted at the node
  itself, then in query order. So JSX's `(jsx_opening_element (identifier)
  @tag)` beats JavaScript's `(identifier) @variable`, but a pattern that
  corrects a bundled query's capture of the same node goes in front of it.
  Upstream queries that tag comments `@spell` or keywords `@conditional`
  leave them uncoloured that way.
- tree-sitter skips a predicate it doesn't know, and gpui-component runs
  none of its own, so a pattern guarded by Neovim's `#lua-match?` matches
  every node of its shape: CMake coloured every argument as a constant, and
  Zig's bundled query every `//` comment as a doc comment. `grammars`
  rewrites each into `#match?` with the Lua classes spelled out, and its
  test fails on any other predicate a registered query uses that isn't run.
- Some bundled grammars colour little or nothing. TSX gets only
  tree-sitter-typescript's additions to JavaScript's query, and C++ only its
  additions to C's. JavaScript's own query has no JSX tags. Swift, C#,
  GraphQL, Protobuf and CMake have an empty query, and ERB injects
  JavaScript instead of Ruby. `GrammarConfig`'s fields are public, so a
  config can be read from the registry, mended and registered again.
- A grammar crate made by a recent tree-sitter CLI exports
  `HIGHLIGHTS_QUERY` only if `queries/highlights.scm` sat at its root when
  it was packaged (`#[cfg(with_highlights_query)]`). Many keep theirs in a
  subfolder or ship none, and then the constant is missing. Ours live in
  `highlight/grammars/*.scm`.
- tree-sitter's crate links its C runtime (`links = "tree-sitter"`), so the
  workspace holds one tree-sitter. A grammar crate built on
  `tree-sitter-language` works with any of them; one that depends on an
  older `tree-sitter` itself can't be added (Angular's and Clojure's, on
  0.25).

## Markdown pictures and charts

gpui-base draws a Markdown image with `img(url)`, which loads a web
address itself. Its `TextView::image_source` can override that, but
gpui-component's `TextView` doesn't pass it on. So
`crates/ensemblr-ui/src/markdown/rich.rs` takes every picture over with
parsers instead: a paragraph of only pictures, or a lone link, becomes a
block of its own; a picture inside a line of text becomes its alt text
(an inline `MarkdownPlugin`); and raw HTML holding `<img` and its kin
becomes its text.

A `MarkdownExtensions` rebuilt every frame doesn't parse the text again
as long as its parsers keep their count and its `parser_revision` stays
the same: the renderers may capture something new each frame, such as
the app's resolver. A parser that reads a setting needs the setting in
`parser_revision`, or the view keeps the tree it parsed under the old one.

A block renderer that draws Markdown again, as a chart's fallback code
block and its data table do, must not use a plugin whose parser takes
the same block, or it draws itself forever. `rich::Plain` is the plugin
without the rich parsers.

A picture's size comes from `window.use_asset::<ImgResourceLoader>`,
which redraws the view once the file is read, so the preview is given
its exact width and height and never stretches (see "Images").

## Icons

`gpui::assets::IconName` names the whole Lucide catalog, but
`gpui::assets::Assets` only embeds the icons gpui-component's own
`IconName` uses. An `Icon` built from any other name finds no file and draws
nothing, without an error. `gpui::assets::AllAssets` embeds all of them,
close to two thousand. `crates/ensemblr-ui/src/assets.rs` instead
serves the few extra icons the app uses and falls back to `Assets`; add an
icon's SVG there when you use a new one.

## Menus

A `PopupMenu` item's `.checked(true)` draws the check centred on the whole
item, 4 px from its content. On an element item with a second line, that
puts the check between the two lines. `apps/concierge/crates/concierge-app/src/ui/access.rs`
leaves `checked` unset and draws the check beside the item's name itself.
`checked` only draws the icon; it sets nothing for accessibility.

A destructive item (Delete Comment, Delete Repository…) is a
`PopupMenuItem::element` whose label and icon take the danger ink; a plain
item's label has no colour of its own. A ghost `Button`'s `.text_color(..)`
holds at rest but the variant's hover colour replaces it under the pointer,
so a red inline action takes a `ButtonCustomVariant` with the danger
foreground. Both live in `apps/ensemblr/crates/ensemblr-app/src/ui/destructive.rs`.

A submenu row (`PopupMenu::submenu_with_icon`) is a plain label and a
chevron. It takes no second line, no `checked` and no click, so the pick
happens inside the submenu. It does take an icon, drawn in the check column.
Give the rows beside it `Icon::empty()` when they have no icon, so the column
is there on every row: an item with an icon shows the icon instead of its
check. The menu already binds the right arrow to open the selected row's
submenu and the left arrow to go back.

A submenu opens on the right of its menu unless it would run past the
window there, going by the width it was last drawn at, or the menu's own
width before its first draw. `max_w` doesn't decide it. Once a submenu opens
on the left, the arrows swap: the left arrow opens it.

A `PopupMenu` built item by item grows as tall as its rows and doesn't
scroll, so a long one
runs off the bottom of the window and its last rows can't be reached.
`.scrollable(true)` caps it at half the window's height, 450 px at most,
and adds a scrollbar; the arrow keys scroll the selected row into view, and
a submenu still opens beside its row. Set it on every menu whose rows come
from data: models, Projects, Folders, Conflict copies.

`.scrollable(true)` makes the items a scroll box with a scrollbar even when
they fit under that cap, and a menu whose rows come close to it shows a bar
and scrolls a few pixels. Don't call it by hand: `ensemblr_ui::menu_fit::fit`
takes the menu's rows (`Rows { items, separators }`, labels counted as items)
and the window, measures them as gpui-component lays them out (`p_1`, 26 px
items, 6 px separators, 2 px gaps) and turns scrolling on only when they
outgrow its own cap: the window's height less `ensemblr_ui::menu::EDGE`
above and below, 450 px at most. `ensemblr_ui::menu` calls it for every menu
it builds, the Board's Projects and Issues filters among them.

Once a scrolling menu's rows overflow it, they shrink. A plain item
(`PopupMenuItem::new`) has a fixed height of 26 px and shrinks to the
height of its line of text. A submenu row and an element item only set a 26 px
minimum, so they keep it. In a menu that mixes them, the plain items come
out shorter, and only once the list is long enough to scroll. So don't mix
them in a scrolling menu.

Menus built with `ensemblr_ui::menu` can mix them. Every row that carries the
leading slot (`menu::slot`: `Row`, submenus, headings and `Menu::item`) has a
vertical margin that makes the slot and its margin 1.625 rem, one row's
height, so no row's content is shorter than a row and nothing shrinks in a
scrolling menu. `Menu::item_with_icon` and `Menu::tall_item` add no slot: they
forward the caller's item as supplied, icon included. An element item passed
through them holds through gpui-component's own `min_h`, and a one-line one
takes no vertical padding of its own, or it draws taller than a row. Before
that, the title-band menu's File
submenu, which scrolls, drew its plain rows at 21 px (one line of text) next
to a 24.4 px Pull Request row. Seen on gpui-component 0.9.1 at rem 15;
`every_row_kind_keeps_a_rows_height_in_a_menu_that_scrolls` in
`crates/ensemblr-ui/src/menu.rs` measures it. A `PopupMenuItem::new` used
outside `Menu`, with no icon slot, still shrinks.

`DropdownMenu` (`dropdown_menu`, `dropdown_menu_with_anchor`) is implemented
for `Button` only, because it needs `Selectable` and a `div` doesn't have
it. Any element takes `ContextMenuExt::context_menu`, but that opens on a
right click only. A chip that drops a menu on a left click has to hold a
`Button` for it. A Folder chip's leading icon is a ghost `dense` button
for that reason (`mode_button` in
`apps/concierge/crates/concierge-app/src/ui/folder_mode.rs`).

The macOS menu bar (`cx.set_menus`) hands a picked item's action to
`App::dispatch_action`, which dispatches it inside the active window. GPUI
holds that window while a global `cx.on_action` listener runs, and
`window.update` on it fails with the same "window not found" a closed window
gives. A listener that brings the Main window forward from there opens a
second one. `apps/concierge/crates/concierge-app/src/app/menu_bar.rs` runs every item
through `cx.defer`. AppKit enables an item when the window in front or a
global listener handles its action, so with global listeners every item is
always enabled. The key an item shows is read from the keymap when the
menus are set; set them again after the keymap changes.

gpui-component draws a disabled menu item in `muted_foreground`, which in
Ensemblr's theme is close to the ink, so a disabled item barely looks
disabled. Where "unavailable" has to read, dim the item yourself.

## Clicks and drags

A click on a `Button` inside a row that has its own `on_click` runs both
handlers: the button's first, then the row's. gpui-component's `Button`
doesn't stop the click, and neither does a `dropdown_menu` trigger. A
Project row in `apps/concierge/crates/concierge-app/src/ui/main_window/projects.rs` opens
the Project's screen on click, so the box around its buttons takes the click
with `on_click(|_, _, cx| cx.stop_propagation())`. The folder icon at the
start of the row folds the Project's Tasks instead (`fold_button`).

An element can stop a press and still handle its own click: `fold_button`
puts `on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())` and
its own `on_click` on the same `div`. The press then reaches neither the
row's open handler nor its drag start, and the click still arrives. That
works because gpui registers an element's click handling after its own
mouse-down listeners (`elements/div.rs` in `gpui-fast-0.1.14`, the
`mouse_down_listeners` loop, then the click's own mouse-down listener), and
the bubble phase runs listeners in reverse order (`Window::dispatch_mouse_event`
in `window.rs`). The click records its press first, then the stop runs.

gpui-component's `Switch` is controlled. Its `on_click` reports the value
the user asked for, and the switch doesn't move until its owner stores
that value and draws it again. The Automation page's "Enabled" switch shows
the value it asked the daemon for until the answer comes.

Show controls under the pointer by visibility, never by display. A `div`
that is `hidden()` and becomes `flex` through `hover` or `group_hover`
crashes the window the first time the pointer rests on it: prepaint skips
the children of an element whose style says `display: none`, then paint
works the style out again with the pointer inside, finds `display: flex`
and paints children that were never laid out ("must call prepaint before
paint", `element.rs` in `gpui-fast-0.1.14`). Snapshots never hover, so
only a real window shows it. `invisible()` with `group_hover(.., visible)`
lays the children out every frame and only skips painting them. An
invisible element registers no mouse listeners either, so clicks go to
what's under it. Ensemblr's sidebar rows lay their pin and menu glyphs over
the change stats this way (`glyphs` in
`apps/ensemblr/crates/ensemblr-app/src/ui/sidebar/rows.rs`).

Dragging a row and clicking it don't clash on one element: once the pointer
passes the drag threshold the drag starts and the click is dropped. Several
drop targets can nest, a row inside a section: the innermost one under the
pointer takes the drop, because the first `on_drop` to run takes the drag.

A gpui-component `Button` keeps a focus handle for its focus ring and takes
the keyboard focus when clicked, so clicking one blurs the text field beside
it. The box a new Project is named in closes on Blur, so the line under it
that moves the Project to another Account is a plain `div` that stops the
press (`naming_row` in `apps/concierge/crates/concierge-app/src/ui/main_window/projects.rs`).

A `cx.listener` closure runs while GPUI holds its view, so the view it is
handed is the only way in. Reading or updating the same entity again inside
it, as `cx.entity().read(cx)` or a helper that takes the `Entity`, panics
with "cannot read … while it is already being updated". Ensemblr's dock +
did that and crashed on every click (`ui/dock/bar.rs`). A typed
`WindowHandle<Root>::update` holds the window's `Root` the same way, so a
dialog or a notification opened inside it panics too; go through
`AnyWindowHandle::from(handle).update` instead.

## Scrollbars

Every scrollbar takes its mode from gpui-component's theme, and
`ensemblr_ui::scrollbars::init` (run by `theme::init_with`) sets it once
for both apps: `Hover` on every system. The user wants a bar only while
they scroll or point at it, so a Mac set to Show scroll bars: Always, or
Automatically with a mouse plugged in, still hides bars at rest. On
macOS `cx.should_auto_hide_scrollbars()` reads
`NSScroller.preferredScrollerStyle` once and posts no change; on Linux
it is always `false`. gpui-component's `init` runs its own
`sync_scrollbar_appearance`, which maps the two styles to `Scrolling`
and `Hover`; `scrollbars::init` runs after it and sets `Hover` either
way.

- `Scrolling` shows a bar only while its area scrolls. Pointing at the
  bar's strip at the edge keeps a shown bar up but doesn't bring a hidden
  one back. `Hover` does both. Neither mode reacts to the pointer
  elsewhere in the area.
- A bar is drawn over the content and takes no room. Its hit target is
  the 16 px strip at the edge (`Scrollbar::width()`), live whenever the
  bar shows.
- gpui-component sets the hold after the last scroll or hover to 2 s, on
  every theme change (`Theme::sync_base`). `scrollbars` puts its own 1 s
  back through an observer on `gpui::base::Theme`.
- A `.mode(...)` on one bar beats the theme. Set one only where something
  depends on it.
- A `Scrollbar` lays itself out absolute, at its parent's full size, with
  no insets, and takes no styles. taffy puts an absolute box with auto
  insets at its static position. In a block `div`, GPUI's default
  `display`, that is after the in-flow children and inside the padding.
  A bar that draws within its layout bounds (`viewport_from_layout`) then
  starts at the pane's bottom edge and sticks out past its right edge by
  the left padding, under whatever paints after the pane. Ensemblr's
  Projects sidebar drew its bar below the list, under the content panel.
  Bars that take their bounds from the scroll handle, as Concierge's do,
  are unaffected. `ensemblr_ui::scrollbars::pane_edge` puts the bar alone
  in a `div().absolute().inset_0()` with no padding, so it covers the
  pane exactly (gpui-kit 0.9.1, taffy 0.15).

## Lists

A list that must scroll inside a box of capped height can't use
gpui-component's `overflow_y_scrollbar()`: it wraps the scrolled area in a
`size_full` box, which an auto-height parent such as a popover doesn't
bound, so the list grows to its full height and the cap only clips it.
Give a plain `div` an id, `max_h`, `overflow_y_scroll()` and
`track_scroll` with a `ScrollHandle`, and lay `Scrollbar::vertical` over it
in a `relative` parent (`scrolling_list` in
`crates/ensemblr-ui/src/connectors.rs`).

A frame on gpui-component's scroller scrolls away. `overflow_*_scrollbar()`
makes its element the content that scrolls (`h_auto().min_h_full()`) and
lifts only its size and flex onto the box that stays put, so the element's
border, background, corners and shadow move with the text. A framed box as
tall as its pane loses its top and bottom edges once it scrolls. Put the
frame on a plain box and the scroller inside it (`reading` in
`apps/concierge/crates/concierge-app/src/ui/automation_view/prompt.rs`).
`ensemblr_ui::source_scan::framed_scrollers` finds a chain that does both,
and a test on each side of the workspace runs it.

`MessageScrollerState` keeps no data, only row heights. `splice` replaces
a range of rows and keeps the scroll anchor, so the Task view compares the
rows it shows with the new ones and splices only the range that changed
(`model::rows::History`). `remeasure_items` is for a row whose content grew
in place, such as the answer streaming in.

The scroller's row wrapper pads every row but the last, 32 px
(`pb_8`) unless `with_row_style` says otherwise. The Task's history sets it
to 0 and lets the shared timeline space its rows (see Timeline below). A
line down the side of several rows, like the guide beside a turn's opened
steps, breaks at any pad between them.

GPUI draws the whole window again on each frame something in it animates,
such as a spinner or text fading in. While Claude works that is every
frame, so a frame's cost must not grow with the Task. A scrolling `div`
lays out and paints all its children, those out of view too: at about
90 µs for a file row with an id, a tooltip and a menu, the Outputs panel of
a Task with 1,000 files took close to 100 ms a frame. A list that can grow
long has to build only the rows in view. GPUI's `list` with a `ListState`
does that for rows of any height, as the history does; it counts a row it
hasn't drawn yet as 0 px, so its scrollbar is only right once every row has
been seen. `uniform_list` measures one row and takes every row to be as
tall, so its scrollbar is right from the start; the Outputs panel uses it
(`apps/concierge/crates/concierge-app/src/ui/outputs.rs`). Work out what the rows show
when the model changes, not in `render`. When only the answer streaming in
grew, the Task view skips even that (`Timeline::revision`).

To let rows scroll under something that floats over a list's top, give the
list room there. In a `uniform_list` and in a scrolled `div` that is top
padding: rows are drawn in it as they scroll by, and `scroll_to_item` keeps
its row below it. A `list` starts at the row its scroll position names and
draws nothing above it, so with top padding a row vanishes as it leaves the
padding's foot. Put the room in the first row instead and call
`remeasure_items(0..1)` when it changes. Ensemblr's right panel does both
(`apps/ensemblr/crates/ensemblr-app/src/ui/review/checks.rs`, ADR 0291).

A `list` with `ListAlignment::Bottom` keeps the rows in view where they are
when older rows are spliced in above them, so a page of history can arrive
while the user reads. Its `ListScrollEvent` reports the rows that were in
view before the scroll, not after it, so paging driven by it reacts one
wheel event late. Ensemblr's timeline
(`apps/ensemblr/crates/ensemblr-app/src/ui/chat/timeline.rs`) accepts that.

## Timeline

A Markdown link in gpui-base's `TextView` is underlined in the theme's
`link` ink at rest, and the pointer changes over it; nothing else changes
on hover. A drag that starts on a link selects and opens nothing. The
user's prompts get their links this way, as escaped Markdown with a hard
break per line, because a code block has no links
(`ensemblr_ui::markdown::verbatim`).

`ensemblr_ui::timeline` (ADR 0131) draws a chat's rows. Each app keeps its
own list and hands `Column::row` the row at an index with the line before
it, which sets the room above it (`timeline::spacing`). Moving Concierge's
history onto it met these:

- `MessageScroller` pads each row 32 px unless its row style says
  otherwise, which put 32 px between lines meant to stack flush. Set
  `with_row_style(StyleRefinement::default().pb(px(0.)))`.
- `ElementId` converts from `(&str, usize)` and has no conversion from
  `(&str, SharedString)`, so a line keyed by text builds each id as one
  string, `kind-key` (`frame::element_id`).
- A callback gets an `AnyElement`, which takes no listeners. Concierge's
  file menu needs a stateful element, so its `wrap_file` callback puts the
  element in a `div` with an id and adds the menu to that.
- A selection across messages, and Select All on one, need the app's own
  `TextViewState`s. The module asks the app for a line's text
  (`Actions::text`) and draws a `TextView` of its own only when the app
  has none.
- Under Concierge's preset a call's duration shows on hover. It is drawn
  at opacity 0 and raised to 1 by `group_hover` on the line, so the
  ledger's right edge stays put when it appears.

## Cached views

A view embedded with `.cached(..)` is laid out from its own style and never
measured, so a view as tall as its content, such as a composer, gets no
height as a cached child in a column. Ensemblr's chat tabs
(`apps/ensemblr/crates/ensemblr-app/src/ui/chat/view.rs`) cache the composer over
the whole centre instead. It draws at its bottom from a root with no
listeners and reports its height through a `canvas`; the timeline keeps
that much padding under its last row.

A cached view made during a render, as Ensemblr's chat tabs make the
composer and the timeline view in theirs, can stop drawing its own
changes. Seen on gpui-pre 0.3.8, where a view's cache recorded the entities
its render read that weren't read earlier in the frame, and making the view
counted as a read. In gpui-fast 0.1.14 each view records everything its own
render reads (`AccessedEntities` in its `src/app/entity_map.rs`), so the cause
looks gone. That comes from reading the code: nobody has taken the workaround
out and tried. On 0.3.8, the cache left the view out. The window redraws for an
entity's notify only when the last frame read that entity, and a frame
that reuses the cache doesn't read it. After any later frame that reuses
the cache, such as the timeline drawing a streamed line, the view's
`cx.notify()` draws nothing until a click or a key refreshes the window.
Notify the new views once more from `cx.defer`, which runs after the
frame, so they draw again in a clean frame and their caches record them
(`make_views` in `apps/ensemblr/crates/ensemblr-app/src/ui/chat/view.rs`).
`window.on_next_frame` doesn't help: in tests its callback never runs.

GPUI refreshes the whole window when the input modality changes from the
pointer to the keyboard. The first keystroke after a click draws every
cached view once. The keys after it draw only the view that changed.

## gpui-kit 0.9.1 and gpui-fast

gpui-kit and gpui-component 0.9.1 sit on gpui-pre 0.3.12 and run on the
`gpui-fast` 0.1.14 core (ADR 0151). What broke in the move, and what
retained mode asks of a view:

- A keystroke is a `&'static str`, and `Keystroke::parse` and
  `KeyBinding::new` reject `secondary-`, which needs an OS to resolve.
  `KeyBinding::load` takes `cx: &App` as its last argument and reads the
  platform's keyboard mapper and OS from it, so building a binding needs a
  context. `ensemblr_ui::keys::binding` does it and returns `None` for a
  chord that doesn't parse. A test that parses a chord with `secondary-`
  uses `Keystroke::parse_with_os`. A chord parsed without one was dropped
  silently, and only a test noticed.
- `ScrollWheelEvent` is `ScrollEvent`, with a `source` field: build one
  with `..Default::default()`. `on_scroll_wheel` is `on_scroll` and
  `PlatformInput::ScrollWheel` is `PlatformInput::Scroll`.
- `ThemeConfig` is `#[non_exhaustive]`. Build one from its default and set
  fields; a struct literal doesn't compile outside gpui-component.
- A submenu opens on the side its drawn width fits, measured against the
  viewport. Before its first draw it uses the menu's own width. `max_w` no
  longer decides it.
- Retained mode: a view that hasn't changed isn't rendered at all, so
  anything its render reads that GPUI doesn't track has to notify it.
  Writing a global doesn't schedule a frame; notifying an entity does. The
  clock is an entity for that reason (`ensemblr_ui::clock::tick`, ten
  seconds), and a view that shows the time calls `clock::watch(cx)` as it
  renders, which `now_ms(cx)` does. A `canvas` in prepaint reads what it
  would write and writes only when the value differs: a write on every
  frame, including `cx.global_mut` and `Entity::update` while the window
  draws, counts as a change and builds every reader again on the next
  frame. The timeline's rail watch lives in the parent view, not in the
  rail. Run with
  `GPUI_VIEW_RETENTION=0` to tell a stale view from any other bug.
- A scroll box at its end doesn't move for a wheel on gpui-fast, where
  stock GPUI added the wheel to its offset and clamped it at layout. So a
  handler can't tell whether the box moved by subtracting the wheel's
  distance: `nested_scroll::Contain::watch` notes the offset before the
  handlers run, and `wheel` compares against it.
- A test that draws a frame where nothing changed gets the last frame
  back: no row renders and no measuring canvas prepaints. Notify the view
  first, as a real change would, or keep what the last frame measured.
- gpui-base 0.9 restyled Markdown. Three of the changes are single values,
  and every style we build sets them back to 0.7's.
  `ensemblr_ui::markdown::text_style` keeps 1 rem between paragraphs (0.9
  uses 0.75). `code_box` keeps a code block's `p_3`, no border, and the
  line height of the text around it; 0.9 pads the block 16 by 14 px,
  borders it and sets its lines at 1.6 times the code's size. A refinement
  can't inherit a line height, so the caller names its type-ramp step.
  `TextView::inline_code_style` with `markdown::inline_code` keeps 2 px on
  each side of inline code (0.9 uses 4). Headings (their gaps and line
  heights), list markers (now a muted, right-aligned column) and block
  quotes were redrawn as well. gpui-component's `TextViewStyle` passes
  only a heading's size through to gpui-base, so those keep 0.9's look. A
  `TextView` given no style gets all of 0.9's.
- A menu row is `1.625rem` tall with `0.5rem` of padding (0.7: 26 px and
  8 px), so at our 15 px rem a row is 24.4 px. No setting changes it.
  `menu_fit::ITEM` still counts 26 px, which errs toward scrolling.
- Text wraps at Unicode line-break opportunities (`icu_segmenter`). A path
  breaks after a `/` or a `-`.

gpui-fast moves a scrolled layer only while nothing else changes:

- An entity updated inside a wheel event's dispatch, notified or not, counts
  as a change, and the rows are painted again. A scroll handler reads its
  entity and updates it only when something drawn changes; the timeline notes
  its rows in view in a `RefCell`. A notify deferred until after the event,
  as gpui-component's `MessageScrollerState` does it, measured no different.
- A layer is made after consecutive frames that scrolled. A redraw between
  two wheel events, one for every row scrolled past, say, keeps it from being
  made (the prompt rail did this).
- An entity updated while a row draws counts as a change of every view that
  read it before. The timeline kept its parsed texts behind
  `Entity::update`, so its view rendered every row in view on each frame. A
  cache a row fills as it draws sits in a `RefCell` its entity is read for
  (`SessionTimeline::text`).
- Selectable text costs a fling some of its moved frames. gpui-base 0.9.1
  numbers a window's texts by a frame that painted all of them. When a new
  one joins while the layer holds others unpainted, it calls
  `window.refresh()` (`finish_registrations`, `text_selection.rs`; 0.12.0
  does the same), and the next frame paints the rows in view again. Holding
  only those, the layer misses the top row of the next frame if the wheel
  went up past a whole row, and paints them once more (`end_list`,
  `fast/layers/lists.rs`). A fling of 60 wheel events through real answers
  moves the rows in 28 of its 104 frames, and in 83 of 94 when no text can
  be selected.
- A test counts `layer_frames_composited` and `layer_frames_repainted` in
  `Window::layout_stats`. A list's layer that was painted again counts as
  composited too, so the frames moved are the first less the second. A
  test window draws by itself after an event, so draw only if
  `layout_stats().frames` didn't move. Reduce motion where a bounce or a
  fade is on screen: they run on the wall clock, and the counts then
  differ from run to run. Scroll with `TouchPhase::Started` too, a swipe
  with the fingers down: after any other wheel event gpui-fast holds hover
  still for 100 ms of the wall clock only (`hover_freeze.rs`), and a frame
  drawn later than that paints its rows again.

## Clamped text

`line_clamp(n)` cuts text with no mark unless the element also has
`text_ellipsis()`. A scan in each app fails on one without it
(`ensemblr_ui::source_scan::clamps_without_ellipsis`).

GPUI picks where the text ends by adding up character widths in the element's
own font (`truncate_wrapped_line`), so a `StyledText` run with a heavier weight
or another face wraps sooner than it counted and pushes the ellipsis out of
the box. Highlight with colour and background only. In Inter, semibold matches
hid the ellipsis in 417 of 624 excerpts, by up to 107 px. The test platform
gives every font the same widths, so a `#[gpui::test]` can't catch this.

## Rows wider than their pane

A `Button` doesn't shrink, so a row of them wider than its pane runs past
it and paints over whatever is beside it. To keep one line, put the buttons
in a `flex_none` row inside a `min_w_0` box that scrolls sideways, as the
Task header does (`apps/concierge/crates/concierge-app/src/ui/task_view/header.rs`). The menus
and popovers they open aren't clipped by it, because `deferred` draws with
no content mask.

Scroll it with GPUI's own `overflow_x_scroll`, not gpui-component's
`overflow_x_scrollbar()`. GPUI turns an ordinary wheel's vertical turn into
a sideways scroll when only `x` scrolls, but the `Scrollable` wrapper calls
`lock_scroll_axis()`, which stops that. A mouse with no sideways wheel then
can't reach what is cut off. Leave the scrollbar off a strip of buttons,
too: its track is 16 px tall, and while it shows it covers the buttons'
lower edge and takes their clicks to jump the scroll.

To let buttons drop under a line of text instead, as the recovery buttons of
a message that wasn't sent do (`crates/ensemblr-ui/src/timeline/draw/notes.rs`),
`flex_wrap` the row, keep the buttons together in a `flex_none` group, and
give the text `flex_grow_1`, a minimum width above zero and its natural
basis. The buttons wrap when the text's one-line width and theirs don't fit,
and Taffy never measures the text at its narrowest.

## Measuring

An element can't ask its own size while it renders. To lay a view out by
its width, as `crates/ensemblr-ui/src/question.rs` does, give it a
`canvas` child with `absolute().top_0().left_0().size_full()` whose prepaint
stores the bounds on the view and notifies when they changed; the next frame
uses them. An absolute child fills the box inside its parent's border, so
add the border back for the parent's own size.

To size a window to content that scrolls, measure the content, not the
scroll area: put the canvas in a `relative` column inside the scrolling
one. The scroll area is as tall as the window gives it; the column inside
is as tall as its content. `apps/concierge/crates/concierge-app/src/ui/quick_panel.rs`
fits the Quick panel to Claude's Questions this way.

A scroll area with a tracked `ScrollHandle` needs no canvas. Once its parent's
children are prepainted (`on_children_prepainted`), `handle.bounds()` is how
much shows and `handle.bounds_for_item(0)` is its first child, so the window's
height plus the difference is the height that shows it all. That takes no sum
of paddings, which are in rems. `concierge-app`'s `ui/computer_use.rs` sizes
the Computer use question this way. Give the window that height on its next
frame (`Window::on_next_frame`), and remember what you asked for: a compositor
that refuses never takes the new size. A test window only moves its bounds, so
a test drives the resize with `Window::simulate_next_frame` and then
`simulate_resize(window.bounds().size)`.

On Wayland, a resize made during a window's first draw is lost. GPUI draws in
`open_window`, before the compositor's first configure, and that configure
sets the size the window opened with again. Next-frame callbacks run after it.

On Linux `Window::resize` keeps the top edge: X11 changes only the size, and a
layer surface anchored to the top stays there. An X11 display's `bounds()` are
the whole X screen, every monitor together, so a height capped by them can
still reach past one monitor. The Computer use question also has a fixed limit
of its own for that.

`Window::refresh` does nothing while the window draws, so a canvas can't
call it from its prepaint to have the next frame use what it measured.
Defer a notify of the view being drawn instead:
`let view = window.current_view(); cx.defer(move |cx| cx.notify(view))`.
That also redraws a `.cached` view, and a row of a `list`, which lays out
the rows in view on every frame. The shared timeline's file grid measures
its column this way (`Column::width_probe`).

Keep the `top_0().left_0()`. An absolute canvas without insets sits where it
would in the flow, after its siblings, so a canvas after a row's content
reports the row's bottom as its top. The rail's probe
(`crates/ensemblr-ui/src/timeline/rail/probe.rs`) read every row one row low
until it pinned its canvases.

A virtual list's scroll position stays inside its `ListState`, and
gpui-component's `MessageScrollerState` doesn't expose it. To know which row
is at the top, measure: a canvas before the list notes the viewport, a
canvas in each row the list lays out notes the row, and whatever reads them
renders after the list, or notifies itself from its own prepaint when they
moved on. The rail does this.

## Images

`img(path)` loads through the app's asset cache, keyed by the path, and
keeps the decoded picture until the app ends. A file that changes keeps
showing its first picture, and every picture is held at full size.
`apps/concierge/crates/concierge-app/src/state/previews.rs` decodes pictures itself,
scales them down, and passes an `Arc<RenderImage>` to `img`. A
`RenderImage` holds BGRA frames: swap the red and blue bytes of an
`image::RgbaImage` before wrapping it in an `image::Frame`.
`RenderImage::new` takes a `Vec` of frames as well as a `SmallVec`.

`SvgRenderer::render_parsed` with `SvgSize::Size` scales to the width it
is given and keeps the SVG's shape, up to 8192 pixels a side.

`svg()` and `Icon` paint an SVG as an alpha mask in one colour, so a
coloured SVG goes through `img`. `img("icons/x.svg")` rasterizes it at
twice the SVG's own size whatever the display's scale, and the GPU
resamples that to the element's size without mipmaps: a 32 px icon drawn
at 14 px on a 1x display comes out ragged. `ensemblr_ui::file_icon`
rasterizes each icon at its side times `window.scale_factor()` in device
pixels with `cx.svg_renderer()`, keeps the `Arc<RenderImage>` per icon and
side (the sprite atlas is keyed by the image's id, so a new image every
frame would fill it), and hands it to `img(ImageSource::Custom(..))`.
`paint_image` honours an element's `opacity`.

Corner radii set on an `img` round the picture itself. A box with rounded
corners and `overflow_hidden` doesn't clip a picture inside it, as
"Rounded corners" says.

An `img` takes its aspect ratio from the picture unless it's given one,
and taffy lays a leaf out at least its width over that ratio tall, whatever
its height says. So a picture taller than its box stretches the `img` past
the box, and `ObjectFit::Cover` fills the stretched box, over whatever lies
under it. `min_h_0` doesn't help, and neither would `max_h`: the leaf takes
the larger height after clamping. `crates/ensemblr-ui/src/timeline/draw/tiles.rs`
gives each tile's `img` its box's shape with `aspect_ratio`, so its width over
the ratio never comes out taller than the box, and shows the whole picture
with `ObjectFit::Contain`.

## Text fields

`TextareaState` handles Up, Down, Enter, Tab and Escape itself, through the
`Input` key context's actions (`MoveUp`, `MoveDown`, `Enter`,
`IndentInline`, `Escape`). To take one of those keys while a popup is open,
register `capture_action` for it on an element around the `Textarea` and
call `cx.stop_propagation()`. Capture listeners run from the root down, so
they get the key before the field does. When the popup is closed, leave the
action alone and the field gets it as before.
`apps/concierge/crates/concierge-app/src/ui/composer.rs` does this for the "/" and "@"
popup and for a recording.

A key goes to the actions its bindings name first, and only then to
`on_key_down` listeners, which see it whether or not an action ran unless
that action stopped it. Letters and digits typed into a field have no
binding, so a parent's `on_key_down` sees them too: a view with
single-key shortcuts and a field inside it, such as
`crates/ensemblr-ui/src/question.rs`, ignores its shortcuts while the
field has the keyboard and takes Up, Down, Enter and Escape from the field
with `capture_action`. A key handled by an action may also have moved the
focus by the time the listeners run, so don't handle the same key in both.

`Input::appearance(false)` drops the border and background but keeps the
size's horizontal padding. Styles set on the `Input` itself refine its
root after that, so `.px_0()` lines a borderless field's text up with the
labels around it.

`InputEvent::Blur` and `InputEvent::Focus` come from the field itself, so a
form can tell when the user leaves a field without a focus handle of its
own; the Automation editor shows a field's error from then on.
`.border_color` on an `Input` or `Textarea` colours its border, and the
focus ring still draws over it while the field has the keyboard.

`InputEvent::Change` fires only when the text changes, not when the cursor
moves. To follow the cursor, `cx.observe` the state entity, which notifies
on every move, and read `cursor()`, a byte offset.

`set_value` emits no `InputEvent::Change`, so a field kept in step with a
model, such as the Network pane's host fields, can set it from the model
without the change coming back. A field made after its model already
holds text takes it with `default_value`.

`set_value` on a multi-line field puts the cursor at the start and clears
undo. `replace_all` keeps undo but also puts the cursor at the start, so
call `set_cursor_position` after it. Its `Position` counts lines and
characters, not bytes. `insert` types at the cursor and keeps undo.

With `submit_on_enter(true)`, plain Enter and `secondary-enter` (Ctrl+Enter
on Linux) emit `PressEnter` without inserting a line; only Shift+Enter adds
one. With `submit_on_enter(false)`, every Enter adds a line and then emits
`PressEnter`. The composers set it to `false` and decide in a
`capture_action` for `Enter`: the send key's Enter sends and stops
propagation, and any other Enter falls through to the field, which adds
the line.

`EditorState` is the code editor: line numbers, folding, soft wrap and
search, in the theme's mono font. It highlights a language only when
gpui-component is built with that language's `tree-sitter-*` feature, so
`concierge-app` turns on `tree-sitter-markdown` for the Automation's
prompt. Its `auto_close` is on by default and pairs brackets and quotes as
they are typed, which gets in the way of prose; the prompt turns it off.

An `Input` keeps its padding whatever it draws. A box made invisible with
`.border_color(transparent_black())` and `.bg(transparent_black())` keeps
the text where the framed box has it, so the Automation's name sits
unframed in the header and gets its frame back with the keyboard, without
moving. Its text starts 11 px inside the box at the medium size: 10 px of
padding and the border.

`Textarea::token` and `Input::token` install their renderer into the
field's state, not into the element of one frame, and the state keeps it.
A renderer that holds the field's `Entity`, or an entity that owns the
field, is a cycle that never drops. Ensemblr's composer leaked that way:
each chat tab left behind kept its composer and its timeline, still
subscribed and still parsing what streamed in. Hold them with
`WeakEntity` in the renderer
(`apps/ensemblr/crates/ensemblr-app/src/ui/chat/composer/parts.rs`).

## Tabs

`TabBar::on_click` gets the index of the tab clicked and ignores the tabs'
own `on_click`. A `Tab`'s `suffix` sits after its label, where the
Automation screen puts its dots. The underline variant draws the line
under the whole bar, and its indicator slides to the selected tab.

## Shortcuts

A key press goes to the keystroke interceptors
(`App::intercept_keystrokes`) first, then to the actions bound to it, and
only then to `on_key_down` listeners. A listener on a focused element never
sees a keystroke a binding took, so a recorder built on `on_key_down` would
quit the app when the user records Ctrl+Q. The Hotkeys pane
(`apps/concierge/crates/concierge-app/src/ui/settings/hotkeys.rs`) intercepts instead and
calls `cx.stop_propagation()` on the keystrokes it takes, so GPUI dispatches
nothing and types nothing. An interceptor sees the keys of every window;
compare `window.window_handle()`.

A binding without a context outranks the same key bound in a context: a
key bound with `None` wins over the `Input` context's binding while a text
field has focus. Settings warns when a shortcut takes a key text fields
use.

`cx.clear_key_bindings()` drops gpui-component's bindings too, and the
keymap has no way to remove one binding. To move an action to other keys
at run time, bind `Unbind("namespace::Action")` on the old keys, then bind
the action on the new ones. `Unbind` only takes that action off those keys
and leaves other bindings on them alone. A binding added after an `Unbind`
outranks it, so moving back to the old keys works. The keymap grows by two
bindings per change. `apps/concierge/crates/concierge-app/src/state/shortcuts.rs` does
this.

A key goes up the path from the focused element. With nothing focused, or
with a focused element the last frame didn't draw, only the window's root
element gets it, and that is gpui-base's `Root`, not the view inside it.
The Main window's own `on_key_down`, which takes Esc out of Settings,
sees the key only while something inside the window has the keyboard. That
is why opening Settings again gives Settings the keyboard.

A global action handler (`cx.on_action`) runs while GPUI holds the window
the key went to, so `window_handle.update` fails inside it. When the work
needs the window, as focusing a field does, defer it with `cx.defer`.

A key bound in a context works only while the keyboard is inside an
element with that `key_context`. The Automation screen binds Ctrl+S and
Ctrl+1 to Ctrl+4 in its own context and tracks a focus handle of its own:
it takes the keyboard when it opens and when a tab is chosen, so the keys
work while no field has it.

On macOS, `gpui-fast-macos` 0.1.14's `handle_key_event` gives a key with a
printable `key_char` and no Ctrl, Fn or Cmd to the keymap before the text
field. The exceptions are text being composed and an IME input source
(Japanese, Chinese, Korean) with a field that prefers it. So the composer's
⌥⇧P and ⌥⇧A, bound in its key context, should win over the "∏" the field
would type. This comes from reading the source; nobody has tried it on a
Mac yet.

`KeyBinding::new` panics on a keystroke it can't parse.
`KeyBinding::load(keys, Box::new(action), None, false, None, cx)`
returns the error instead.

## Focus

A `Button` doesn't take the keyboard when clicked, and neither does
anything without a focus handle: the keyboard stays where it was. To notice
a click elsewhere, as the shortcut recorder does to give up, use
`on_mouse_down_out` on the element. `cx.on_blur` notices the keyboard
moving away.

gpui-component's `open_dialog` focuses the dialog's own handle as it opens
(0.9.1, `root.rs`), and remembers what had the keyboard to give it back on
close. A field focused before the call loses the keyboard at once, and
typing goes nowhere until it is clicked; the dialog also remembers that
field, which is gone when it closes. Open first, then focus the field in a
`window.defer`, as `ensemblr_ui::dialog` does with `Dialog::first`: a menu
the dialog came from gives the keyboard back to what it interrupted as it
closes, after the item ran, and the deferred focus lands after that too.

Tab visits stops in the order they were painted, so controls painted last to
lie on top of something come after it. `tab_index` can't move them, as its
numbers count for the whole window. A `tab_group()` can: its stops come after
every ungrouped stop whose `tab_index` is the group's own or lower. Ensemblr's
right panel makes its content a group, so the tools floating over it come
first, and the dock a second one, so it still comes after the content
(ADR 0291).

Focus listeners such as `on_blur` fire only in the active window: GPUI
compares focus paths only while the window is active. A test window isn't
active until `window.activate_window()`, so a test of a blur activates it
first.

## Radios

gpui-component's `RadioGroup` makes every radio a Tab stop and has no
arrow keys. A `Radio` stops its mouse-down's default, so a click focuses
neither the radio nor the element around it. Settings' radios
(`crates/ensemblr-ui/src/settings_parts/choices.rs`) don't use
`RadioGroup`. Each radio has `tab_stop(false)`, the list around them is the
one Tab stop. The arrow keys move a focus index (skipping disabled radios,
wrapping) and the focused radio draws the ring with
`ThemeStyled::focus_ring_style` while the list has the keyboard; the index
starts from the checked radio each time the list gets the keyboard. Space or
Enter chooses the focused radio and a click chooses at once, so arrowing
past Full access or Auto doesn't open its confirmation.

A `Radio` makes the text column beside its indicator as wide as the whole
radio and doesn't shrink it, so a long line under the label runs past the
radio by the indicator plus the gap. Give the radio `pr_6()` to keep the text
inside (gpui-component 0.9.1).

## Clipboard

On Linux `read_from_clipboard` gives text or a picture, never both and
never files. Wayland reads the text when the clipboard has any and a
picture otherwise. X11 reads a picture first. Neither reads `text/uri-list`,
so `ClipboardEntry::ExternalPaths` stays empty and files a file manager
copied arrive as their paths in plain text. `apps/concierge/crates/concierge-app/src/clipboard.rs`
reads the file list itself (ADR 0035).

`Textarea::on_paste` hands its hook the item GPUI read, and skips the hook
when the read is empty, which is what a clipboard holding only a file list
reads as. To decide about a paste yourself, `capture_action` `Paste` on an
element around the field, as for the keys above. To let the field paste
after all, from a later task, call `dispatch_action(&Paste, ...)` on its
focus handle while your capture listener lets that one through:
`apps/concierge/crates/concierge-app/src/ui/paste.rs` does this. The field's own paste
does more than `insert` (one undo step, a line per cursor), so send it on
rather than inserting the text yourself.

For an icon button that copies a value, use gpui-component's `Clipboard`.
It shows a check mark for two seconds after a copy and keeps that state in
the element. A button with a label, or one that builds its text on click,
keeps a `copied` flag of its own for `COPIED_FOR` and shows
`IconName::Check` while it's set. The button under Claude's answer and
Settings' Copy diagnostics work this way.

## Checking the look

`just ui-snapshots` renders both apps' scenes offscreen at 2× in light and
dark to `target/ui-snapshots/`, Ensemblr's under `ensemblr/` at five sizes
with Linux and Mac chrome. `just ui-snapshots-fast` renders each shot once
and splits the run across processes. Neither needs a running daemon.
Headless windows report server-side decorations, so a scene shows no rounded
frame or window controls unless the app draws them itself, and no blur.

A headless window draws again only when a view in it notifies.
`Theme::change(mode, None, cx)` and `cx.refresh_windows()` don't draw it on
their own, so a scene that changes nothing after switching to dark keeps its
first, light frame. Notify the window's root view after the switch, as
`apps/concierge/crates/concierge-app/src/ui/snapshots.rs` does. The automation scenes were
captured light in both modes until that was added.

A headless window keeps laying out at the size it opened with after
`window.resize`, while the screenshot takes the new size: the rest comes out
black. Open a scene's window at the size the view grows to.

Previews are made on the background executor. The timeline scenes in
`apps/concierge/crates/concierge-app/src/ui/snapshots/timeline.rs` draw once to ask for
them, wait, and save a later frame.

## The UI font on Linux

- `.SystemUIFont` is not the desktop's font on Linux: gpui-fast-linux 0.1.14
  hands the text system the fixed name "IBM Plex Sans" for it. The UI sets
  the desktop's own family instead, which `theme::use_desktop_ui_font` reads
  from Plasma's `kdeglobals`, GNOME's `font-name` or fontconfig's
  `sans-serif`, and only when `text_system().all_font_names()` has it.
- gpui-component's `Root` sets only `font_family`, so glyph fallback comes from
  the window surface's text style: the Frame plugin sets
  `font_fallbacks` to the bundled Inter (Latin, Cyrillic, Greek) whenever the
  UI font isn't Inter. gpui-fast's cosmic-text system honours that chain.
- Snapshots and tests call `theme::init_with` only, so they always render in
  Inter, never in the machine's font.

## macOS

The app runs on macOS with the same views (ADR 0063). What GPUI does there
that Linux code doesn't expect:

- `.SystemUIFont` is SF Pro: GPUI's macOS text system resolves it to
  `.AppleSystemUIFont`. `crates/ensemblr-ui/src/theme.rs` sets it as
  the UI family on macOS and bundles only JetBrains Mono there.
- `gpui::layer_shell` and `WindowKind::LayerShell` exist only on Linux with
  Wayland, so shared code can't name their types.
  `apps/concierge/crates/concierge-app/src/ui/overlay.rs` describes an overlay with its own
  `Keyboard` and converts it on Linux.
- `WindowBackgroundAppearance::Blurred` draws no blur on macOS 27: GPUI
  strips the tint from its `NSVisualEffectView` by hiding layers, and the
  blur goes with them, leaving the window merely transparent.
  `crates/ensemblr-ui/src/background_blur.rs` keeps windows `Transparent` and asks the window
  server for the blur with `CGSSetWindowBackgroundBlurRadius`, as GPUI did
  before. It reports no blur while Reduce transparency is on.
- GPUI's Metal pipelines composite a fill over what is under it, as Linux's
  wgpu renderer does: the destination's blend factor is one minus the source
  alpha, for the alpha too (`build_pipeline_state` in
  `vendor/gpui-fast-apple-0.1.14/src/metal_renderer.rs`, and the same in
  `gpui-pre-apple` 0.3.12). A translucent fill on the translucent chrome
  needs no correction for macOS. Earlier releases added the two alphas, so
  the content panel came out opaque there.
- A `WindowKind::PopUp` window is a non-activating `NSPanel` at the pop-up
  level that already joins every Space and floats over full-screen apps.
  With `focus: true` it becomes key without activating the app, which is
  what the Quick panel wants.
- `window.resize` keeps a window's bottom edge, because AppKit counts up from
  the bottom, so a panel that grows grows upwards. `overlay::resize` sets
  the frame from the top through `objc2` instead.
- Setting an `NSWindow`'s frame while GPUI is updating the app, in `render`
  or an observer, loses the new size. AppKit reports it to GPUI while the
  frame changes, and GPUI's resize callback can't borrow the app then: it
  logs "RefCell already borrowed" and drops it. GPUI goes on laying the
  window out at its old size, and a transparent window shows the desktop
  below that (THE-304). `overlay::resize` sets the frame from a task, as
  GPUI's own `window.resize` does with `setContentSize:`.
- Every display's `bounds()` has its origin at `(0, 0)`. Pick a display by
  `display_id` and place the window relative to it. Its id is the screen's
  `NSScreenNumber`, which is how `overlay.rs` finds the screen under the
  pointer.
- `window.activate_window()` only orders the window front. Call
  `cx.activate(true)` first, or the Main window opens behind the app the user
  is in.
- A transparent title bar with `app_owns_titlebar_drag` leaves dragging and
  double clicks to the app. Call `window.titlebar_double_click()`, which
  follows the system setting, rather than `zoom_window()`.
- The Mac platform must be created on the main thread, and the test harness
  runs each test on a thread of its own, so on macOS `just ui-snapshots` runs
  each app's main-thread runner (`--ui-snapshots`, feature `ui-snapshots`)
  instead of the ignored test.
