//! About uses Concierge's Settings layout with Ensemblr's identity and facts.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{
    code, fact, fact_in, fact_label_width, group, note, section, sections,
};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::trade_mark;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, ClipboardItem, Context, Image, ImageFormat,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Task, Window, div, img, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use super::pane::PaneContext;
use super::row::form::config_of;
use crate::strings::{appearance as words_a, settings_rows as words, tray};

/// How this program was installed.
fn install() -> words::Install {
    let exe = std::env::current_exe().unwrap_or_default();
    if std::env::var_os("APPIMAGE").is_some() {
        words::Install::AppImage
    } else if exe.starts_with("/nix/store") {
        words::Install::Nix
    } else if exe.to_string_lossy().contains(".app/Contents/MacOS") {
        words::Install::MacApp
    } else {
        words::Install::Source
    }
}

static ICON: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../../../../../../packaging/linux/ensemblr-icons/256.png").to_vec(),
    ))
});

const COPIED_FOR: Duration = Duration::from_secs(2);
const CREATOR: &str = "Philipp Soldunov";
/// The creator's profile and the source, as (shown, link). Ensemblr's source
/// lives in the Concierge repository (ADR 0102).
const LINKS: [(&str, &str); 2] = [
    ("github.com/psoldunov", "https://github.com/psoldunov"),
    (
        "ensemblr-hq/ensemblr",
        "https://github.com/ensemblr-hq/ensemblr",
    ),
];
const BUILT_ON: [(&str, &str); 3] = [
    ("GPUI", "Apache-2.0"),
    ("gpui-component", "Apache-2.0"),
    ("whisper.cpp (dictation)", "MIT"),
];
const CRATE_LICENSES: &str = "Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, MIT, MPL-2.0, Unicode-3.0, Zlib, 0BSD, CC0-1.0, CDLA-Permissive-2.0, Unlicense";

pub(super) fn pane(_: &PaneContext, _: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| {
        let pane = AboutPane {
            daemon: None,
            copied: false,
            clearing: None,
        };
        if let Some(config) = config_of(cx).filter(|config| config.read(cx).connected()) {
            let asked = config.update(cx, |config, cx| config.daemon_version(cx));
            cx.spawn(async move |this, cx| {
                let version = match asked.await {
                    Ok(version) => version,
                    Err(error) => {
                        tracing::warn!(%error, "couldn't read About's background service version");
                        words_a::UNAVAILABLE.to_string()
                    }
                };
                let _gone = this.update(cx, |pane: &mut AboutPane, cx| {
                    pane.daemon = Some(version);
                    cx.notify();
                });
            })
            .detach();
        }
        pane
    })
    .into()
}

struct AboutPane {
    daemon: Option<String>,
    copied: bool,
    clearing: Option<Task<()>>,
}

/// Build inputs set by the package, with the ordinary build as fallback.
/// `english` picks the kind's word for the report About copies, which stays
/// English whatever language is on screen.
fn build_in(english: bool) -> String {
    match option_env!("ENSEMBLR_GIT_COMMIT").filter(|commit| !commit.trim().is_empty()) {
        Some(commit) => {
            let short: String = commit.trim().chars().take(12).collect();
            match option_env!("ENSEMBLR_BUILD_DATE").filter(|date| !date.trim().is_empty()) {
                Some(date) => format!("{short} {}", date.trim()),
                None => short,
            }
        }
        None if english => words::build_english(cfg!(debug_assertions)).to_owned(),
        None => words::build(cfg!(debug_assertions)).to_owned(),
    }
}

/// The build, in the language on screen.
fn build() -> String {
    build_in(false)
}

/// The text About copies for a bug report: always English, whatever language
/// is on screen. `daemon` is the background service's version, if known.
fn version_report(daemon: Option<&str>) -> String {
    let mut text = format!(
        "{} {}\nBuild: {}\nInstalled: {}\nApp id: {}",
        tray::APP_NAME,
        env!("CARGO_PKG_VERSION"),
        build_in(true),
        words::installed_english(install()),
        crate::app::window::APP_ID,
    );
    if let Some(daemon) = daemon {
        text.push_str("\nBackground service: ");
        text.push_str(daemon);
    }
    text
}

impl AboutPane {
    /// The report the Copy button puts on the clipboard.
    fn version_info(&self) -> String {
        version_report(self.daemon.as_deref())
    }

    fn copy_version(&mut self, cx: &mut Context<'_, Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(self.version_info()));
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

    /// The details table: every label in one column as wide as the widest label
    /// in the language on screen, so the values line up. The links get a row of
    /// their own, so they keep their width and don't stretch across the column
    /// with centred labels.
    ///
    /// `window` measures the labels, `cx` is the app. Returns the table's group.
    fn facts(&self, window: &Window, cx: &App) -> impl IntoElement {
        let labels: Vec<SharedString> = [
            words_a::BUILD,
            words_a::INSTALLED,
            words_a::CREATOR,
            words_a::APP_ID,
            words_a::BACKGROUND_SERVICE,
            words_a::LICENSE,
            trade_mark::LABEL,
        ]
        .into_iter()
        .map(SharedString::from)
        .collect();
        let width = fact_label_width(&labels, window);
        let links = LINKS.iter().enumerate().map(|(index, &(shown, link))| {
            Button::new(("about-link", index))
                .link()
                .label(shown)
                .tip(Tip::code(link))
                .on_click(move |_, _, cx| cx.open_url(link))
        });
        let mut rows = vec![
            fact_in(width, words_a::BUILD, SharedString::from(build()), cx),
            fact_in(width, words_a::INSTALLED, words::installed(install()), cx),
            fact_in(
                width,
                words_a::CREATOR,
                v_flex()
                    .gap_1()
                    .child(CREATOR)
                    .child(h_flex().flex_wrap().gap_x_3().gap_y_1().children(links)),
                cx,
            ),
            fact_in(
                width,
                words_a::APP_ID,
                code(crate::app::window::APP_ID, cx),
                cx,
            ),
        ];
        rows.extend(self.daemon.as_ref().map(|version| {
            fact_in(
                width,
                words_a::BACKGROUND_SERVICE,
                SharedString::from(version.clone()),
                cx,
            )
        }));
        rows.push(fact_in(width, words_a::LICENSE, "Apache-2.0", cx));
        rows.push(fact_in(width, trade_mark::LABEL, trade_mark::notice(), cx));
        group(rows, cx)
    }
}

impl Render for AboutPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut credits: Vec<AnyElement> = BUILT_ON
            .iter()
            .map(|(name, license)| fact(*name, *license, cx))
            .collect();
        credits.push(fact(words_a::RUST_CRATES, CRATE_LICENSES, cx));
        sections()
            .text_color(cx.theme().foreground)
            .child(
                h_flex()
                    .px_4()
                    .gap_4()
                    .child(img(ICON.clone()).flex_none().size(px(56.)))
                    .child(
                        v_flex()
                            .gap_1()
                            .child(div().text_title().child(tray::APP_NAME))
                            .child(note(words_a::version(env!("CARGO_PKG_VERSION")), cx)),
                    ),
            )
            .child(self.facts(window, cx))
            .child(section(
                words_a::OPEN_SOURCE.get(),
                None,
                group(credits, cx),
                cx,
            ))
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        Button::new("about-copy-version")
                            .debug_selector(|| "about-copy-version".to_owned())
                            .dense()
                            .outline()
                            .icon(if self.copied {
                                IconName::Check
                            } else {
                                IconName::Copy
                            })
                            .label(words_a::COPY_VERSION_INFO)
                            .on_click(cx.listener(|this, _, _, cx| this.copy_version(cx))),
                    )
                    .children(self.copied.then(|| note(words_a::COPIED, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_lang::Language;

    use super::version_report;

    #[test]
    fn the_copied_version_report_stays_english_in_another_language() {
        let _language = ensemblr_lang::serial();
        let english = version_report(Some("1.0"));
        ensemblr_lang::set(Language::German);
        assert_eq!(version_report(Some("1.0")), english);
        assert!(english.contains("\nBuild: ") && english.contains("\nInstalled: "));
    }
}
