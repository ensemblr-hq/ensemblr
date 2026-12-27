//! UI integration tests: the real views in a headless window.

use app::HomeView;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Bounds, TestAppContext, WindowBounds, WindowOptions, px, size};

#[gpui_kit::test]
async fn the_main_window_opens_and_draws_the_home_view(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let (handle, _view) = cx
        .update(|cx| {
            let bounds = Bounds::new(Default::default(), size(px(800.), px(600.)));
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| HomeView),
            )
        })
        .await
        .expect("open the test window");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let home = window.find("home");
        assert!(home.visible());
        assert_eq!(home.bounds().size.width, px(800.));
    })
    .expect("read the test window");
}
