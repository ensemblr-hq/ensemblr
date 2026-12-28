//! The General pane of Settings: whether the app opens at login (ADR 0081).
//! The switch shows what the system's own list of what starts at login
//! says. Where something else decides, System Settings or another
//! installation, it is greyed out and a note says where to change it
//! instead. Where a Nix configuration decides (ADR 0143), the row shows
//! what it is behind a lock, with no switch at all.

use ensemblr_ui::parts::Dense as _;
use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div,
};
use gpui_component::button::Button;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, v_flex};

use super::dictation::dictation_section;
use super::language::language_section;
use super::parts::sections;
use super::parts::{alert, dimmable_row, group, note_with_code, section};
use crate::model::open_at_login::{DecidedBy, MANAGED_BY_NIX, elsewhere};
use crate::state::open_at_login::OpenAtLoginModel;
use crate::ui::parts::muted;
use crate::words::msg;
use ensemblr_lang::Msg;
use ensemblr_ui::settings_parts::locked_value;

/// What the Open at login row says.
const OPEN_AT_LOGIN: Msg = msg("settings-general-open-at-login-description");

/// What opening at login does, under the section's heading.
const STARTUP_LINE: Msg = if cfg!(target_os = "macos") {
    msg("settings-general-startup-line-macos")
} else {
    msg("settings-general-startup-line-other")
};

/// What the pane says while the system hasn't answered yet.
const CHECKING: Msg = msg("settings-general-checking");

/// The pane.
pub(crate) struct GeneralPane {
    model: Entity<OpenAtLoginModel>,
    app: Entity<crate::state::app::AppState>,
    _subscriptions: Vec<Subscription>,
}

impl GeneralPane {
    /// Follows open-at-login and the local app's update controller for this pane.
    pub(crate) fn new(
        model: Entity<OpenAtLoginModel>,
        app: Entity<crate::state::app::AppState>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut subscriptions = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe(&app, |_, _, cx| cx.notify()),
        ];
        if let Some(dictation) = crate::state::dictation::dictation(cx) {
            subscriptions.push(cx.observe(&dictation, |_, _, cx| cx.notify()));
        }
        Self {
            model,
            app,
            _subscriptions: subscriptions,
        }
    }

    /// The Open at login row, or why it couldn't be read.
    fn startup(&self, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let Some(shown) = model.shown() else {
            return match model.problem() {
                Some(problem) => self.unreadable(problem, cx),
                None => muted(CHECKING, cx).into_any_element(),
            };
        };
        let by_nix = shown.decided_by == DecidedBy::Nix;
        let switchable = shown.switchable();
        let control = if by_nix {
            locked_value(
                if shown.on {
                    msg("settings-general-on")
                } else {
                    msg("settings-general-off")
                },
                cx,
            )
        } else {
            let entity = self.model.clone();
            Switch::new("open-at-login")
                .checked(shown.on)
                .disabled(!switchable || model.changing())
                .on_click(move |on, _, cx| entity.update(cx, |model, cx| model.set(*on, cx)))
                .into_any_element()
        };
        let description = if by_nix {
            MANAGED_BY_NIX
        } else {
            OPEN_AT_LOGIN
        };
        let elsewhere = elsewhere(shown).map(|text| note_with_code(&text, cx).into_any_element());
        group(
            vec![dimmable_row(
                msg("settings-general-open-at-login"),
                Some(description.into()),
                control,
                elsewhere,
                switchable || by_nix,
                cx,
            )],
            cx,
        )
        .into_any_element()
    }

    /// Why the system's list couldn't be read, and a way to try again.
    fn unreadable(&self, problem: &str, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.clone();
        let retry = Button::new("reload-open-at-login")
            .dense()
            .outline()
            .label(msg("settings-general-try-again"))
            .on_click(move |_, _, cx| model.update(cx, OpenAtLoginModel::load));
        v_flex()
            .gap_3()
            .child(alert(
                IconName::CircleAlert,
                cx.theme().danger,
                problem.to_owned(),
                cx,
            ))
            .child(div().child(retry))
            .into_any_element()
    }
}

impl Render for GeneralPane {
    /// Shows General sections using the latest local status for each preference.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let problem = model.shown().and(model.problem()).map(str::to_owned);
        sections()
            .text_color(cx.theme().foreground)
            .children(
                problem.map(|problem| alert(IconName::CircleAlert, cx.theme().danger, problem, cx)),
            )
            .child(section(
                msg("settings-general-startup").get(),
                Some(STARTUP_LINE.get()),
                self.startup(cx),
                cx,
            ))
            .child(language_section(cx))
            .children(dictation_section(cx))
            .child(ensemblr_ui::updates::settings_with(
                self.app.read(cx).updates(),
                false,
                cx,
                dimmable_row,
            ))
    }
}
