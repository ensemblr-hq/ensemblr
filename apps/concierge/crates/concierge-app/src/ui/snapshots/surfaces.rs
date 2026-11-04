//! What the `surface-*` scenes share: the Main window with the sample
//! Tasks, Projects and Automations, and the pointer, driven the way a
//! person drives it, so each menu, popover and dialog opens from its own
//! button or row with the app's own anchoring.

use std::path::Path;

use gpui::{
    AnyWindowHandle, AppContext as _, Entity, HeadlessAppContext, InputEvent, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point, px, size,
};
use gpui_component::{Theme, ThemeMode};

use concierge_client::{TaskInfo, TaskState};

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
        .open_window(size(px(1280.), px(height)), |window, cx| {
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
        image.save(path).unwrap();
    }

    /// Attaches the open Task's view to `task`, with the sample history.
    pub(super) fn attach(&mut self, task: TaskInfo) {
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
                        history: history(),
                        state: Box::new(TaskState {
                            task,
                            last_entry: None,
                            partial: None,
                            prompts: Vec::new(),
                            questions: Vec::new(),
                            options: super::composer::options(),
                            context_window: None,
                            subagents: Vec::new(),
                            held: Vec::new(),
                            waiting: Vec::new(),
                            sharing: concierge_client::Sharing::default(),
                            typing: Vec::new(),
                        }),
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

    /// Moves the pointer to `(x, y)`, in the window's pixels.
    pub(super) fn hover(&mut self, x: f32, y: f32) {
        self.dispatch(MouseMoveEvent {
            position: Point::new(px(x), px(y)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        });
        self.redraw();
    }

    /// Clicks `button` at `(x, y)`, the pointer moving there first.
    pub(super) fn press(&mut self, x: f32, y: f32, button: MouseButton) {
        self.hover(x, y);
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
    }

    /// A left click at `(x, y)`.
    pub(super) fn click(&mut self, x: f32, y: f32) {
        self.press(x, y, MouseButton::Left);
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
        image.save(path).unwrap();
    }
}

/// Renders each of `scenes` in light and dark through `render`.
pub(super) fn render_each<S: Copy>(
    scenes: &[(S, &str)],
    render: impl Fn(S, ThemeMode, &Path),
) {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    for &(scene, name) in scenes {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
