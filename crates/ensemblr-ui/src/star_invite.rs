//! The invite to star the repository on GitHub: one dialog, the same in both
//! apps, that a user answers once (ADR 0286). Each app keeps the [`ROUND`]
//! its user last answered and opens the invite while [`due`] says so.

use gpui::{
    AnyElement, App, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Task, Window, div, px, rgb,
};
use gpui_component::{Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::dialog::{self, Dialog, Size};
use crate::settings_parts::{card, note};
use crate::space;
use crate::type_ramp::TypeRamp as _;
use crate::words::{tr, tr_with};

/// The repository both apps are built in.
pub const REPOSITORY: &str = "https://github.com/ensemblr-hq/ensemblr";

/// The repository as the dialog names it.
const REPOSITORY_NAME: &str = "ensemblr-hq/ensemblr";

/// Which round of asking this build is in. Raise it by one in a release to
/// ask everybody once more, those who starred or declined included; left
/// alone, nobody who answered is asked again.
pub const ROUND: u32 = 1;

/// The side of the asking app's logo.
pub const LOGO: f32 = 36.;

/// The gold GitHub fills a given star with. Both themes keep it: the star is
/// an ornament, and the words beside it say the same.
const STAR_GOLD: u32 = 0x00e3_b341;

/// Whether a user whose last answer was in round `answered` (0 for never) is
/// to be asked in this build's [`ROUND`]. Returns false for a later round
/// too, which a newer build that was rolled back left behind.
#[must_use]
pub const fn due(answered: u32) -> bool {
    answered < ROUND
}

/// Draws the asking app's logo, [`LOGO`] big.
type Logo = Box<dyn Fn() -> AnyElement>;

/// What either answer does.
type Answered = Box<dyn FnOnce(&mut App)>;

/// The invite's view.
struct StarInvite {
    /// The app that asks, by name.
    app: &'static str,
    logo: Logo,
    /// Taken by the first answer.
    answered: Option<Answered>,
}

/// Opens the invite in the middle of `window`, asking for `app`, the asking
/// app's name, whose logo `logo` draws [`LOGO`] big. Starring opens
/// [`REPOSITORY`] in the browser. Calls `answered` once with `cx`, whether the
/// user stars or declines; a window that closes under the invite is no answer.
pub fn open(
    app: &'static str,
    logo: impl Fn() -> AnyElement + 'static,
    answered: impl FnOnce(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let invite = cx.new(|_| StarInvite {
        app,
        logo: Box::new(logo),
        answered: Some(Box::new(answered)),
    });
    dialog::open(Size::Small, &invite, window, cx);
}

impl StarInvite {
    /// Tells the app, through `cx`, that the user answered.
    fn answer(&mut self, cx: &mut App) {
        if let Some(answered) = self.answered.take() {
            answered(cx);
        }
    }
}

impl Render for StarInvite {
    /// Draws why a star helps, then the repository it goes to, with `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .debug_selector(|| "star-invite".to_owned())
            .gap(px(space::CARD))
            .child(
                div()
                    .text_body()
                    .child(tr_with("ui-star-body", &[("app", self.app.into())])),
            )
            .child(repository((self.logo)(), cx))
    }
}

/// The repository's card, drawn with the theme `cx` holds: the asking app's
/// `logo`, the repository's name, whose home it is, and a gold star.
fn repository(logo: AnyElement, cx: &App) -> impl IntoElement {
    card(
        h_flex()
            .px(px(space::CARD))
            .py(px(space::STACK))
            .gap(px(space::STACK))
            .child(logo)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(REPOSITORY_NAME),
                    )
                    .child(note(tr("ui-star-about"), cx)),
            )
            .child(
                Icon::new(IconName::StarFill)
                    .large()
                    .flex_none()
                    .text_color(rgb(STAR_GOLD)),
            ),
        cx,
    )
}

impl Dialog for StarInvite {
    /// Names the asking app. Returns the title in the language on screen.
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(tr_with("ui-star-title", &[("app", self.app.into())]).into())
    }

    /// Returns the words of the button that opens the repository.
    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(tr("ui-star-ok").into())
    }

    /// Returns the words that turn the invite down for good.
    fn decline(&self, _cx: &Context<'_, Self>) -> SharedString {
        tr("ui-star-decline").into()
    }

    /// Opens the repository in the browser and tells the app so through `cx`.
    /// Returns `Ok(true)`, which closes the invite.
    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        cx.open_url(REPOSITORY);
        self.answer(cx);
        Task::ready(Ok(true))
    }

    /// Takes leaving the invite, however the user did, as the answer no and
    /// tells the app through `cx`.
    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        self.answer(cx);
    }
}

#[cfg(test)]
mod tests;
