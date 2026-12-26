//! The About pane of Settings: the version and build, how Concierge was
//! installed, who made it, its license and the open source software it is
//! built on (ADR 0040). Where there is no tray icon to quit from, Quit is
//! at its foot.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::trade_mark;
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
use crate::model::about::{
    BUILT_ON, CRATE_LICENSES, CREATOR, LICENSE, LINKS, VERSION, install_words,
};
use crate::model::shortcuts::Command;
use crate::model::status::Tray;
use crate::state::app::AppState;
use crate::state::diagnostics::{COPIED_FOR, version_info};
use crate::state::shortcuts;
use crate::ui::parts::{brand_mark, muted};
use crate::words::{msg, tr_with};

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
                    .child(muted(
                        tr_with("settings-about-version", &[("version", VERSION.into())]),
                        cx,
                    )),
            )
    }

    /// The build, install, creator, app id, service, license and trade mark rows.
    ///
    /// `cx` is the pane's context. Returns the rows' group.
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
            fact(msg("settings-about-build"), info.build.text(), cx),
            fact(
                msg("settings-about-installed"),
                install_words(info.install),
                cx,
            ),
            fact(
                msg("settings-about-creator"),
                v_flex()
                    .gap_1()
                    .child(CREATOR)
                    .child(h_flex().flex_wrap().gap_x_3().gap_y_1().children(links)),
                cx,
            ),
            fact(msg("settings-about-app-id"), code(info.app_id, cx), cx),
        ];
        rows.extend(
            info.daemon
                .map(|daemon| fact(msg("settings-about-background-service"), daemon, cx)),
        );
        rows.push(fact(msg("settings-about-license"), LICENSE, cx));
        rows.push(fact(trade_mark::LABEL, trade_mark::notice(), cx));
        group(rows, cx)
    }

    /// The open source software section: each part with its license, and the
    /// licenses of the Rust crates, which deny.toml keeps to a fixed list.
    fn built_on(cx: &App) -> impl IntoElement {
        let mut rows: Vec<AnyElement> = BUILT_ON
            .iter()
            .map(|(name, license)| fact(*name, *license, cx))
            .collect();
        rows.push(fact(
            msg("settings-about-rust-crates"),
            CRATE_LICENSES.join(", "),
            cx,
        ));
        section(
            msg("settings-about-open-source").get(),
            None,
            group(rows, cx),
            cx,
        )
    }
}

impl Render for AboutPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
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
                            .label(msg("settings-about-copy-version"))
                            .on_click(cx.listener(|this, _, _, cx| this.copy_version(cx))),
                    )
                    .children(
                        self.copied
                            .then(|| note(msg("settings-about-copied").get(), cx)),
                    )
                    .child(div().flex_1())
                    .children(show_quit.then(|| {
                        // On macOS Quit's shortcut only closes the windows
                        // (ADR 0063), so the button names no keys there.
                        let tooltip = (!cfg!(target_os = "macos")).then(|| {
                            tr_with(
                                "settings-about-quit-tooltip",
                                &[(
                                    "keys",
                                    shortcuts::keys(Command::Quit, cx).to_string().into(),
                                )],
                            )
                        });
                        Button::new("settings-quit")
                            .dense()
                            .outline()
                            .label(msg("settings-about-quit"))
                            .when_some(tooltip, Button::tooltip)
                            .on_click(|_, _, cx| crate::app::quit_explicit(cx))
                    })),
            )
    }
}
