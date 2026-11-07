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

use super::parts::sections;
use super::parts::{alert, dimmable_row, group, note_with_code, section};
use crate::model::open_at_login::{DecidedBy, MANAGED_BY_NIX};
use crate::state::open_at_login::OpenAtLoginModel;
use crate::ui::parts::muted;
use ensemblr_ui::settings_parts::locked_value;

/// What the Open at login row says.
const OPEN_AT_LOGIN: &str = "Start Concierge when you log in.";

/// What opening at login does, under the section's heading.
const STARTUP_LINE: &str = if cfg!(target_os = "macos") {
    "Concierge starts in the menu bar when you log in, with no window open. \
     Automations run at login either way."
} else {
    "Concierge starts in the tray when you log in, with no window open. \
     Automations run at login either way."
};

/// What the pane says while the system hasn't answered yet.
const CHECKING: &str = "Checking what starts at login…";

/// The pane.
pub(crate) struct GeneralPane {
    model: Entity<OpenAtLoginModel>,
    _subscriptions: Vec<Subscription>,
}

impl GeneralPane {
    pub(crate) fn new(model: Entity<OpenAtLoginModel>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&model, |_, _, cx| cx.notify())];
        Self {
            model,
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
            locked_value(if shown.on { "On" } else { "Off" }, cx)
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
        let elsewhere = shown
            .elsewhere()
            .map(|text| note_with_code(&text, cx).into_any_element());
        group(
            vec![dimmable_row(
                "Open at login",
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
            .label("Try again")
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        // Before the first answer, a failed read shows in the row's place.
        let problem = model.shown().and(model.problem()).map(str::to_owned);
        sections()
            .text_color(cx.theme().foreground)
            .children(
                problem.map(|problem| alert(IconName::CircleAlert, cx.theme().danger, problem, cx)),
            )
            .child(section("Startup", Some(STARTUP_LINE), self.startup(cx), cx))
    }
}
