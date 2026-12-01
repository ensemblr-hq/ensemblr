//! What the `surface-*` scenes share: the Main window with the sample
//! Tasks, Projects and Automations, and the pointer, driven the way a
//! person drives it, so each menu, popover and dialog opens from its own
//! button or row with the app's own anchoring.

use std::path::{Path, PathBuf};

use gpui::{
    AnyWindowHandle, AppContext as _, Entity, HeadlessAppContext, InputEvent, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point, px, size,
};
use gpui_component::{Theme, ThemeMode, WindowExt as _};
use image::RgbaImage;

use concierge_client::{Entry, TaskInfo};

use super::{HEIGHT, automations, headless_app, history, projects};
use crate::state::app::AppState;
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

/// The Main window a scene opened, with what it needs kept alive.
pub(super) struct Opened {
    pub(super) cx: HeadlessAppContext,
    pub(super) app: Entity<AppState>,
    pub(super) main: Entity<MainWindow>,
    pub(super) window: AnyWindowHandle,
    _runtime: tokio::runtime::Runtime,
}

/// Opens the Main window at 1280 by [`HEIGHT`] in `mode`, after `prepare`
/// has filled the app: the sample Projects and Automations are already in.
pub(super) fn open_main(
    mode: ThemeMode,
    prepare: impl FnOnce(&mut AppState, &mut gpui::Context<'_, AppState>),
) -> Opened {
    open_main_at(mode, HEIGHT, prepare)
}

/// [`open_main`] with a window `height` tall, for a surface below the fold.
pub(super) fn open_main_at(
    mode: ThemeMode,
    height: f32,
    prepare: impl FnOnce(&mut AppState, &mut gpui::Context<'_, AppState>),
) -> Opened {
    open_main_size(mode, (1280., height), prepare)
}

/// Opens the prepared Main window in `mode` at the requested width and height.
pub(super) fn open_main_size(
    mode: ThemeMode,
    (width, height): (f32, f32),
    prepare: impl FnOnce(&mut AppState, &mut gpui::Context<'_, AppState>),
) -> Opened {
    let (mut cx, app, runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            app.automations_loaded(automations(), cx);
            prepare(app, cx);
        });
    });
    let mut main = None;
    let window: AnyWindowHandle = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap()
        .into();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let main = main.unwrap();
    let mut opened = Opened {
        cx,
        app,
        main,
        window,
        _runtime: runtime,
    };
    opened.redraw();
    opened
}

impl Opened {
    /// Keeps a window another scene file opened.
    pub(super) fn new(
        cx: HeadlessAppContext,
        app: Entity<AppState>,
        main: Entity<MainWindow>,
        window: AnyWindowHandle,
        runtime: tokio::runtime::Runtime,
    ) -> Self {
        Self {
            cx,
            app,
            main,
            window,
            _runtime: runtime,
        }
    }

    /// Writes what the window shows to `path` after one more frame, as the
    /// scenes that open their windows through this always have.
    pub(super) fn shoot(mut self, path: &Path) {
        let main = self.main.clone();
        self.cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
        self.cx.run_until_parked();
        let image = self.cx.capture_screenshot(self.window).unwrap();
        super::save(&image, path);
    }

    /// Attaches the open Task's view to `task`, with the sample history.
    pub(super) fn attach(&mut self, task: TaskInfo) {
        self.attach_with(task, history());
    }

    /// Attaches the open Task's view to `task`, with `history`.
    pub(super) fn attach_with(&mut self, task: TaskInfo, history: Vec<Entry>) {
        let main = self.main.clone();
        self.cx.update(|cx| {
            let model = main
                .read(cx)
                .task_view()
                .map(|view| view.read(cx).model().clone())
                .unwrap();
            model.update(cx, |model, cx| {
                model.receive(
                    TaskFeed::Attached {
                        history,
                        state: Box::new(super::task_state(task)),
                    },
                    cx,
                );
            });
        });
        self.redraw();
    }

    /// Draws the window again, so the pointer finds what is on screen now.
    pub(super) fn redraw(&mut self) {
        for _ in 0..2 {
            let main = self.main.clone();
            self.cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
            self.cx.run_until_parked();
        }
    }

    fn dispatch(&mut self, event: impl InputEvent) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_event(event.to_platform_input(), cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// What the window shows now.
    fn frame(&mut self) -> RgbaImage {
        self.cx.capture_screenshot(self.window).unwrap()
    }

    /// Panics, naming the scene and the point, when the window shows
    /// `before` still: the control the scene aims at has moved away.
    fn changed(&mut self, before: &RgbaImage, what: &str, x: f32, y: f32) {
        let after = self.frame();
        if after != *before {
            return;
        }
        let missed = missed(&after);
        panic!(
            "{}: the {what} at ({x}, {y}) changed nothing on screen; has its control moved? \
             The window is in {}",
            super::scene(),
            missed.display(),
        );
    }

    fn move_to(&mut self, x: f32, y: f32) {
        self.dispatch(MouseMoveEvent {
            position: Point::new(px(x), px(y)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        self.redraw();
    }

    /// Moves the pointer to `(x, y)`, in the window's pixels, to open a
    /// submenu or show a row's buttons; panics when nothing changes.
    pub(super) fn hover(&mut self, x: f32, y: f32) {
        let before = self.frame();
        self.move_to(x, y);
        self.changed(&before, "hover", x, y);
    }

    /// [`Self::hover`] over the middle of the control probed as `name`,
    /// which moves with the window's chrome where a fixed point would miss
    /// it; panics when nothing is probed so or the hover changes nothing.
    ///
    /// # Parameters
    /// - `name`: the probe's name.
    pub(super) fn hover_probed(&mut self, name: &str) {
        let (x, y) = centre_of(name);
        self.hover(x, y);
    }

    /// Clicks `button` at `(x, y)`, the pointer moving there first; panics
    /// when the click changes nothing on screen.
    pub(super) fn press(&mut self, x: f32, y: f32, button: MouseButton) {
        self.press_seen(x, y, button);
    }

    /// [`Self::press`], answering what the window showed before it.
    fn press_seen(&mut self, x: f32, y: f32, button: MouseButton) -> RgbaImage {
        self.move_to(x, y);
        let before = self.frame();
        let position = Point::new(px(x), px(y));
        self.dispatch(MouseDownEvent {
            position,
            modifiers: Modifiers::default(),
            button,
            click_count: 1,
            first_mouse: false,
        });
        self.dispatch(MouseUpEvent {
            position,
            modifiers: Modifiers::default(),
            button,
            click_count: 1,
        });
        self.redraw();
        self.changed(&before, "press", x, y);
        before
    }

    /// A left click at `(x, y)` that must open a dialog, as gpui-component's
    /// Root holds it; panics when none is open after it.
    pub(super) fn click_for_dialog(&mut self, x: f32, y: f32) {
        let before = self.press_seen(x, y, MouseButton::Left);
        let open = self
            .cx
            .update_window(self.window, |_, window, cx| window.has_active_dialog(cx))
            .unwrap();
        if !open {
            let missed = missed(&before);
            panic!(
                "{}: the click at ({x}, {y}) opened no dialog; has its button moved? \
                 The window before it is in {}",
                super::scene(),
                missed.display(),
            );
        }
    }

    /// A left click at `(x, y)`.
    pub(super) fn click(&mut self, x: f32, y: f32) {
        self.press(x, y, MouseButton::Left);
    }

    /// A left click on the middle of the control probed as `name`, which
    /// moves with its language's words where a fixed point would miss it.
    pub(super) fn click_probed(&mut self, name: &str) {
        let (x, y) = centre_of(name);
        self.click(x, y);
    }

    /// [`Self::click_for_dialog`] on the control probed as `name`.
    pub(super) fn click_probed_for_dialog(&mut self, name: &str) {
        let (x, y) = centre_of(name);
        self.click_for_dialog(x, y);
    }

    /// A right click at `(x, y)`.
    pub(super) fn right_click(&mut self, x: f32, y: f32) {
        self.press(x, y, MouseButton::Right);
    }

    /// Runs `open` in the window, for dialogs the app opens from code.
    pub(super) fn in_window<R>(
        &mut self,
        open: impl FnOnce(&Entity<MainWindow>, &mut gpui::Window, &mut gpui::App) -> R,
    ) -> R {
        let main = self.main.clone();
        let opened = self
            .cx
            .update_window(self.window, |_, window, cx| open(&main, window, cx))
            .unwrap();
        self.redraw();
        opened
    }

    /// Writes what the window shows to `path`.
    pub(super) fn save(mut self, path: &Path) {
        self.redraw();
        let image = self.cx.capture_screenshot(self.window).unwrap();
        super::save(&image, path);
    }
}

/// Writes `frame` beside the scenes as `<scene>-missed.png`, so a scene
/// whose press missed shows where its controls are.
fn missed(frame: &RgbaImage) -> PathBuf {
    let path = super::directory().join(format!("{}-missed.png", super::scene()));
    frame.save(&path).unwrap();
    path
}

/// The name of the topmost element on screen whose probe starts with
/// `prefix`, for controls probed by an id the scene doesn't know.
///
/// # Panics
///
/// When nothing on screen is probed so, naming the scene.
pub(super) fn topmost_probed(prefix: &str) -> gpui::SharedString {
    ensemblr_ui::probe::names()
        .into_iter()
        .filter(|name| name.starts_with(prefix))
        .filter_map(|name| {
            ensemblr_ui::probe::bounds(&name).map(|bounds| (f32::from(bounds.origin.y), name))
        })
        .min_by(|(a, _), (b, _)| a.total_cmp(b))
        .map_or_else(
            || {
                panic!(
                    "{}: nothing on screen is probed as {prefix:?}…",
                    super::scene()
                )
            },
            |(_, name)| name,
        )
}

/// The middle of the element probed as `name`, in the window's pixels.
///
/// # Panics
///
/// When nothing on screen is probed so, naming the scene.
fn centre_of(name: &str) -> (f32, f32) {
    let bounds = ensemblr_ui::probe::bounds(name).unwrap_or_else(|| {
        panic!(
            "{}: nothing on screen is probed as {name:?}",
            super::scene()
        )
    });
    let centre = bounds.center();
    (f32::from(centre.x), f32::from(centre.y))
}
