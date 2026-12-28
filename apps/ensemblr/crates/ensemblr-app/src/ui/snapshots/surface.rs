//! What the `surface-*`, `focus-ring-*` and `hover-*` scenes share: a
//! scene builds its window from fixtures, then drives it the way a person
//! would, finding the control by the name it was probed under
//! (`ensemblr_ui::probe`), and clicking, right-clicking, hovering or
//! typing. Every step must change what the window shows, or the scene
//! panics with its name: the control has moved, or nothing opened.

use std::time::Duration;

use ensemblr_ui::probe;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{
    AnyView, AnyWindowHandle, App, Bounds, HeadlessAppContext, InputEvent, Keystroke, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta,
    ScrollEvent, TouchPhase, Window, px,
};
use gpui_component::WindowExt as _;

use super::{Chromes, Scene};

/// How a surface scene drives its window once it has drawn.
pub(super) type Act = fn(&mut Driver<'_>);

/// How a surface scene builds its view from fixtures.
pub(super) type Build = fn(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView;

/// A scene that opens a surface by input after it builds.
pub(super) struct Surface {
    /// Its name, the start of each file's.
    pub(super) name: &'static str,
    /// The sizes it is rendered at.
    pub(super) sizes: &'static [(&'static str, f32, f32)],
    /// The chromes it is rendered in.
    pub(super) chromes: Chromes,
    /// Builds its view from fixtures, as a [`Scene`]'s.
    pub(super) build: fn(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView,
    /// What a person does to open the surface.
    pub(super) act: Option<Act>,
}

impl Surface {
    /// A scene called `name` at every size in both chromes, which `build`
    /// makes and `act` then opens.
    pub(super) fn both(name: &'static str, build: Build, act: Option<Act>) -> Self {
        Self {
            name,
            sizes: &SIZES,
            chromes: Chromes::Both,
            build,
            act,
        }
    }
}

impl From<Scene> for Surface {
    fn from(scene: Scene) -> Self {
        Self {
            name: scene.name,
            sizes: scene.sizes,
            chromes: scene.chromes,
            build: scene.build,
            act: None,
        }
    }
}

/// A window being driven, for one shot.
pub(super) struct Driver<'a> {
    name: &'a str,
    cx: &'a mut HeadlessAppContext,
    window: AnyWindowHandle,
}

impl<'a> Driver<'a> {
    /// Drives `window` for the shot `name`.
    pub(super) fn new(
        name: &'a str,
        cx: &'a mut HeadlessAppContext,
        window: AnyWindowHandle,
    ) -> Self {
        let mut driver = Self { name, cx, window };
        driver.settle();
        driver
    }

    /// Draws the window again until nothing is left to run.
    fn settle(&mut self) {
        for _ in 0..3 {
            let _gone = self
                .cx
                .update_window(self.window, |_, window, _| window.refresh());
            self.cx.run_until_parked();
        }
    }

    /// What the window shows now.
    fn frame(&mut self) -> Vec<u8> {
        let name = self.name;
        self.cx
            .capture_screenshot(self.window)
            .unwrap_or_else(|error| panic!("{name}: couldn't capture the window: {error}"))
            .into_raw()
    }

    fn dispatch(&mut self, event: impl InputEvent) {
        let name = self.name;
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_event(event.to_platform_input(), cx);
            })
            .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
        self.settle();
    }

    /// Clicks the control probed as `name`, or `fallback` where a narrow
    /// layout folds it into another (the Board's Filters menu).
    pub(super) fn click_or(&mut self, name: &str, fallback: &str) {
        let target = if probe::bounds(name).is_some() {
            name
        } else {
            fallback
        };
        self.click(target);
    }

    /// Where the control probed as `probe` is; panics, naming the scene and
    /// what was probed, when it isn't on screen.
    pub(super) fn find(&self, name: &str) -> Bounds<Pixels> {
        probe::bounds(name).unwrap_or_else(|| {
            panic!(
                "{}: nothing on screen is probed as {name:?}; probed: {:?}",
                self.name,
                probe::names()
            )
        })
    }

    /// The centre of the control probed as `name`.
    fn centre(&self, name: &str) -> Point<Pixels> {
        self.find(name).center()
    }

    /// Runs `step`, then panics, naming `what`, when the window looks the
    /// same as before it.
    fn changing(&mut self, what: &str, step: impl FnOnce(&mut Self)) {
        let before = self.frame();
        step(self);
        let after = self.frame();
        assert!(
            after != before,
            "{}: {what} changed nothing on screen; has its control moved?",
            self.name
        );
    }

    fn move_to(&mut self, at: Point<Pixels>) {
        self.dispatch(MouseMoveEvent {
            position: at,
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
    }

    fn down(&mut self, at: Point<Pixels>, button: MouseButton) {
        self.dispatch(MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button,
            click_count: 1,
            first_mouse: false,
        });
    }

    fn up(&mut self, at: Point<Pixels>, button: MouseButton) {
        self.dispatch(MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button,
            click_count: 1,
        });
    }

    fn press_at(&mut self, what: &str, at: Point<Pixels>, button: MouseButton) {
        let name = self.name;
        let viewport = self
            .cx
            .update_window(self.window, |_, window, _| window.viewport_size())
            .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
        assert!(
            Bounds::new(Point::default(), viewport).contains(&at),
            "{name}: {what} lands at {at:?}, outside the {viewport:?} window; scroll to it first"
        );
        self.move_to(at);
        self.changing(what, |driver| {
            driver.down(at, button);
            driver.up(at, button);
        });
    }

    /// Clicks the control probed as `name`.
    pub(super) fn click(&mut self, name: &str) {
        let at = self.centre(name);
        self.press_at(&format!("a click on {name:?}"), at, MouseButton::Left);
    }

    /// Gives the keyboard to the element probed as `name` by a click on
    /// it, which may change nothing on screen: a card that holds the
    /// keyboard without a ring of its own.
    pub(super) fn focus_by_click(&mut self, name: &str) {
        let at = self.centre(name);
        self.move_to(at);
        self.down(at, MouseButton::Left);
        self.up(at, MouseButton::Left);
    }

    /// Right-clicks the control probed as `name`.
    pub(super) fn right_click(&mut self, name: &str) {
        let at = self.centre(name);
        self.press_at(
            &format!("a right click on {name:?}"),
            at,
            MouseButton::Right,
        );
    }

    /// Where item `row` of the menu probed as `menu` is, with
    /// `separators` separators above it: a gpui-component menu's items are
    /// 26 px with 2 px between, inside 4 px of padding, and a separator
    /// takes 7 px.
    fn menu_item(&self, menu: &str, row: u16, separators: u16) -> Point<Pixels> {
        let origin = self.find(menu).origin;
        let y = 4. + 28. * f32::from(row) + 7. * f32::from(separators) + 13.;
        Point::new(origin.x + px(40.), origin.y + px(y))
    }

    /// Clicks item `row` of the menu probed as `menu`, as
    /// [`Self::menu_item`] counts.
    pub(super) fn click_item(&mut self, menu: &str, row: u16, separators: u16) {
        let at = self.menu_item(menu, row, separators);
        self.press_at(
            &format!("a click on item {row} of {menu:?}"),
            at,
            MouseButton::Left,
        );
    }

    /// Clicks the last item of the menu probed as `menu`, counted from its
    /// bottom edge: a long menu's rows drift from [`Self::menu_item`]'s
    /// pitch by a pixel or so each, and a click at the end would miss.
    pub(super) fn click_last_item(&mut self, menu: &str) {
        let area = self.find(menu);
        // The menu's padding, then half an item.
        let at = Point::new(area.origin.x + px(40.), area.bottom() - px(4. + 13.));
        self.press_at(
            &format!("a click on the last item of {menu:?}"),
            at,
            MouseButton::Left,
        );
    }

    /// Moves the pointer onto item `row` of the menu probed as `menu`, to
    /// open its submenu.
    pub(super) fn hover_item(&mut self, menu: &str, row: u16, separators: u16) {
        let at = self.menu_item(menu, row, separators);
        self.changing(
            &format!("the pointer over item {row} of {menu:?}"),
            |driver| {
                driver.move_to(at);
            },
        );
    }

    /// Clicks `drop` px below the bottom edge of the control probed as
    /// `name`, at its middle: an item of the menu it dropped down.
    pub(super) fn click_below(&mut self, name: &str, drop: f32) {
        self.press_by_bottom(name, drop, MouseButton::Left);
    }

    /// Right-clicks `rise` px above the bottom edge of the control probed as
    /// `name`, at its middle: the last line of a list kept at its end.
    pub(super) fn right_click_above_bottom(&mut self, name: &str, rise: f32) {
        self.press_by_bottom(name, -rise, MouseButton::Right);
    }

    /// Right-clicks `drop` px below the top edge of the control probed as
    /// `name`, at its middle: a line near a list's start, where a short
    /// list on a tall window leaves its middle empty.
    pub(super) fn right_click_below_top(&mut self, name: &str, drop: f32) {
        let bounds = self.find(name);
        let at = Point::new(bounds.center().x, bounds.top() + px(drop));
        self.press_at(
            &format!("a right click near the top of {name:?}"),
            at,
            MouseButton::Right,
        );
    }

    /// Presses `button` `down` px below the bottom edge of the control
    /// probed as `name` (above it when negative), at its middle.
    fn press_by_bottom(&mut self, name: &str, down: f32, button: MouseButton) {
        let bounds = self.find(name);
        let at = Point::new(bounds.center().x, bounds.bottom() + px(down));
        self.press_at(&format!("a {button:?} press by {name:?}"), at, button);
    }

    /// Turns the wheel at `at` by `dy`, the pointer moved there first; a
    /// negative `dy` scrolls down.
    fn wheel(&mut self, at: Point<Pixels>, dy: Pixels) {
        self.move_to(at);
        self.dispatch(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(Point::new(px(0.), dy)),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
    }

    /// Scrolls the list under the control probed as `name` down by `by`
    /// px, as a wheel would, to bring what is below the fold on a small
    /// window into view; it may change nothing where everything fits.
    pub(super) fn scroll_down(&mut self, name: &str, by: f32) {
        let at = self.centre(name);
        self.wheel(at, px(-by));
    }

    /// Scrolls down by `by` px at `x`, `y` px from the top left corner of the
    /// control probed as `name`: a submenu beside it, which has no probe.
    pub(super) fn scroll_beside(&mut self, name: &str, x: f32, y: f32, by: f32) {
        let at = self.find(name).origin + Point::new(px(x), px(y));
        self.changing(&format!("the wheel beside {name:?}"), |driver| {
            driver.wheel(at, px(-by));
        });
    }

    /// Moves the pointer to `x`, `y` px from the top left corner of the
    /// control probed as `name`: a submenu's row beside it, to open the next.
    pub(super) fn hover_beside(&mut self, name: &str, x: f32, y: f32) {
        let at = self.find(name).origin + Point::new(px(x), px(y));
        self.changing(&format!("the pointer beside {name:?}"), |driver| {
            driver.move_to(at);
        });
    }

    /// Turns the wheel over `area` by its own height, toward its top.
    fn page_up(&mut self, area: Bounds<Pixels>) {
        let at = area.center();
        self.wheel(at, area.size.height);
    }

    /// Turns the wheel over the list probed as `list` until the control
    /// probed as `name` lies wholly inside it, as a person scrolls to a
    /// control below or above the fold on a small window; changes nothing
    /// where it already shows. A list lays out only the rows it shows, so a
    /// control far above the fold isn't drawn yet: it pages upward until it
    /// is.
    pub(super) fn scroll_into_view(&mut self, name: &str, list: &str) {
        const MARGIN: f32 = 16.;
        for _ in 0..20 {
            let area = self.find(list);
            let Some(target) = probe::bounds(name) else {
                self.page_up(area);
                continue;
            };
            let by = if target.top() < area.top() {
                area.top() - target.top() + px(MARGIN)
            } else if target.bottom() > area.bottom() {
                area.bottom() - target.bottom() - px(MARGIN)
            } else {
                return;
            };
            let at = area.center();
            self.wheel(at, by);
        }
        panic!(
            "{}: scrolling {list:?} never brought {name:?} into view",
            self.name
        );
    }

    /// Turns the wheel over `list` once, so the control probed as `name`
    /// starts the window, as far as the list lets it: a section taller than
    /// the window then shows its top, which [`Self::scroll_into_view`] would
    /// swing between its two edges.
    pub(super) fn scroll_to_top(&mut self, name: &str, list: &str) {
        const MARGIN: f32 = 16.;
        for _ in 0..20 {
            let area = self.find(list);
            let Some(target) = probe::bounds(name) else {
                self.page_up(area);
                continue;
            };
            let at = area.center();
            self.wheel(at, area.top() - target.top() + px(MARGIN));
            return;
        }
        panic!("{}: scrolling {list:?} never drew {name:?}", self.name);
    }

    /// Moves the pointer onto the control probed as `name`.
    pub(super) fn hover(&mut self, name: &str) {
        let at = self.centre(name);
        self.changing(&format!("the pointer over {name:?}"), |driver| {
            driver.move_to(at);
        });
    }

    /// Moves the pointer onto the control probed as `name`, for a scene in
    /// which that is meant to change nothing: the row it comes from stays as
    /// it was.
    pub(super) fn move_onto(&mut self, name: &str) {
        let at = self.centre(name);
        self.move_to(at);
    }

    /// Holds the left button down on the control probed as `name`, for its
    /// pressed look.
    pub(super) fn hold(&mut self, name: &str) {
        let at = self.centre(name);
        self.move_to(at);
        self.changing(&format!("a press held on {name:?}"), |driver| {
            driver.down(at, MouseButton::Left);
        });
    }

    /// Moves the pointer `x`, `y` px from the top left corner of the control
    /// probed as `name` with the link key held, so a terminal underlines the
    /// link there.
    pub(super) fn hover_link(&mut self, name: &str, x: f32, y: f32) {
        let at = self.find(name).origin + Point::new(px(x), px(y));
        self.changing(&format!("the pointer on a link in {name:?}"), |driver| {
            driver.dispatch(MouseMoveEvent {
                position: at,
                pressed_button: None,
                modifiers: Modifiers {
                    platform: cfg!(target_os = "macos"),
                    control: !cfg!(target_os = "macos"),
                    ..Modifiers::default()
                },
            });
        });
    }

    /// Lets `millis` of the simulated clock pass, for what shows after a
    /// delay: a tooltip.
    pub(super) fn wait(&mut self, millis: u64) {
        self.changing(&format!("waiting {millis} ms"), |driver| {
            driver.cx.advance_clock(Duration::from_millis(millis));
            driver.settle();
        });
    }

    /// Types `keys`, space-separated keystrokes as GPUI writes them
    /// (`down`, `enter`, `cmd-k`, `a`); the window must change by the end.
    pub(super) fn keys(&mut self, keys: &'static str) {
        self.changing(&format!("the keys {keys:?}"), |driver| {
            for key in keys.split_whitespace() {
                driver.press(key);
            }
        });
    }

    /// Presses Tab until the keyboard ring is on the control probed as
    /// `name`; panics when a round of Tab never reaches it.
    pub(super) fn tab_to(&mut self, name: &str) {
        let name_of_scene = self.name;
        for _ in 0..200 {
            probe::clear();
            self.press("tab");
            let target = self.find(name);
            if probe::bounds(ensemblr_ui::focus::RING)
                .is_some_and(|ring| target.contains(&ring.center()))
            {
                return;
            }
        }
        panic!("{name_of_scene}: Tab never put the ring on {name:?}");
    }

    /// Presses Tab past the Settings list, whose rows carry the app's ring,
    /// into the pane, `stops` controls deep. A button draws the component
    /// library's ring, which no probe names, so the pane is found by leaving
    /// the list twice: the first unringed stop is the list's own repository
    /// picker, the second the pane's first control. Panics when Tab never
    /// leaves it twice.
    pub(super) fn tab_into_pane(&mut self, stops: usize) {
        let (mut listed, mut exits) = (false, 0);
        for _ in 0..200 {
            probe::clear();
            self.press("tab");
            let ringed = probe::bounds(ensemblr_ui::focus::RING).is_some();
            exits += u8::from(listed && !ringed);
            if exits == 2 {
                for _ in 1..stops {
                    self.press("tab");
                }
                return;
            }
            listed = ringed;
        }
        panic!("{}: Tab never left the list", self.name);
    }

    /// Types one keystroke, `key`, as GPUI writes it.
    fn press(&mut self, key: &'static str) {
        let name = self.name;
        let keystroke = Keystroke::parse(key)
            .unwrap_or_else(|error| panic!("{name}: {key:?} isn't a keystroke: {error}"));
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
            })
            .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
        self.settle();
    }

    /// Runs `step` in the window, for what the app raises from code (a
    /// toast); the window must change.
    pub(super) fn in_window(&mut self, what: &str, step: impl FnOnce(&mut Window, &mut App)) {
        let name = self.name;
        self.changing(what, |driver| {
            driver
                .cx
                .update_window(driver.window, |_, window, cx| step(window, cx))
                .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
            driver.settle();
        });
    }

    /// Panics unless a dialog is open.
    pub(super) fn expect_dialog(&mut self) {
        let open = self
            .cx
            .update_window(self.window, |_, window, cx| window.has_active_dialog(cx))
            .unwrap_or(false);
        assert!(open, "{}: no dialog opened", self.name);
    }
}
