//! The About pane of Settings: the version and build, how Concierge was
//! installed, who made it, its license and the open source software it is
//! built on (ADR 0040). Where there is no tray icon to quit from, Quit is
//! at its foot.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Task, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::parts::sections;
use super::parts::{code, fact, group, note, section};
use crate::model::about::{BUILT_ON, CRATE_LICENSES, CREATOR, LICENSE, LINKS, VERSION};
use crate::model::shortcuts::Command;
use crate::model::status::Tray;
use crate::state::app::AppState;
use crate::state::diagnostics::{COPIED_FOR, version_info};
use crate::state::shortcuts;
use crate::ui::parts::{brand_mark, muted};

/// How large the mark is.
const MARK_SIZE: f32 = 56.;

/// The pane.
pub(crate) struct AboutPane {
    app: Entity<AppState>,
    /// The version info was copied a moment ago.
    copied: bool,
    clearing: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl AboutPane {
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, |_, _, cx| cx.notify())];
        Self {
            app,
            copied: false,
            clearing: None,
            _subscriptions: subscriptions,
        }
    }

    /// Puts the version info on the clipboard and says so for a moment.
    fn copy_version(&mut self, cx: &mut Context<'_, Self>) {
        let text = version_info(self.app.read(cx)).text();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = true;
        self.clearing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _gone = this.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// The mark, the name and the version.
    fn title(cx: &App) -> impl IntoElement {
        h_flex()
            .px_4()
            .gap_4()
            .child(brand_mark(px(MARK_SIZE)))
            .child(
                v_flex()
                    .gap_1()
                    .child(div().text_title().child("Concierge"))
                    .child(muted(format!("Version {VERSION}"), cx)),
            )
    }

    fn facts(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let info = version_info(self.app.read(cx));
        let links: Vec<AnyElement> = LINKS
            .iter()
            .enumerate()
            .map(|(index, (shown, link))| {
                Button::new(("about-link", index))
                    .link()
                    .label(*shown)
                    .tip(Tip::code(*link))
                    .on_click(move |_, _, cx| cx.open_url(link))
                    .into_any_element()
            })
            .collect();
        let mut rows = vec![
            fact("Build", info.build.text(), cx),
            fact("Installed", info.install.text(), cx),
            fact(
                "Creator",
                v_flex()
                    .gap_1()
                    .child(CREATOR)
                    .child(h_flex().flex_wrap().gap_x_3().gap_y_1().children(links)),
                cx,
            ),
            fact("App id", code(info.app_id, cx), cx),
        ];
        rows.extend(
            info.daemon
                .map(|daemon| fact("Background service", daemon, cx)),
        );
        rows.push(fact("License", LICENSE, cx));
        group(rows, cx)
    }

    fn built_on(cx: &App) -> impl IntoElement {
        let mut rows: Vec<AnyElement> = BUILT_ON
            .iter()
            .map(|(name, license)| fact(*name, *license, cx))
            .collect();
        // The licenses, not each crate: deny.toml keeps every crate to them.
        rows.push(fact("Rust crates", CRATE_LICENSES.join(", "), cx));
        section("Open source software", None, group(rows, cx), cx)
    }
}

impl Render for AboutPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // Without a tray icon, nothing else in the Main window quits.
        let show_quit = !matches!(self.app.read(cx).tray(), Tray::Shown);
        sections()
            .text_color(cx.theme().foreground)
            .child(Self::title(cx))
            .child(self.facts(cx))
            .child(Self::built_on(cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_x_3()
                    .gap_y_2()
                    .child(
                        Button::new("copy-version")
                            .dense()
                            .outline()
                            .icon(if self.copied {
                                IconName::Check
                            } else {
                                IconName::Copy
                            })
                            .label("Copy version info")
                            .on_click(cx.listener(|this, _, _, cx| this.copy_version(cx))),
                    )
                    .children(self.copied.then(|| note("Copied", cx)))
                    .child(div().flex_1())
                    .children(show_quit.then(|| {
                        // On macOS Quit's shortcut only closes the windows
                        // (ADR 0063), so the button names no keys there.
                        let tooltip = (!cfg!(target_os = "macos")).then(|| {
                            format!("Quit Concierge ({})", shortcuts::keys(Command::Quit, cx))
                        });
                        Button::new("settings-quit")
                            .dense()
                            .outline()
                            .label("Quit Concierge")
                            .when_some(tooltip, Button::tooltip)
                            .on_click(|_, _, cx| cx.quit())
                    })),
            )
    }
}
