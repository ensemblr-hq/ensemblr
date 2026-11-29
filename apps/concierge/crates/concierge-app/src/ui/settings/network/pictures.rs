//! The Pictures section of Settings' Network pane: *Load images from the
//! web* (ADR 0132). The daemon fetches them; the switch only says whether.

use gpui::{AnyElement, App, Entity, IntoElement as _, ParentElement as _, Styled as _};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, v_flex};

use super::super::parts::{alert, dimmable_row, group, section};
use crate::model::status::Connection;
use crate::state::media::MediaSettingsModel;
use crate::words::msg;
use ensemblr_lang::Msg;

/// What the switch's row says under its label.
const LOAD_FROM_WEB_LINE: Msg = msg("settings-network-pictures-load-line");

/// What the section says under its heading.
const PICTURES_LINE: Msg = msg("settings-network-pictures-line");

/// The section, or nothing until the daemon has said what the setting is.
pub(super) fn pictures(model: &Entity<MediaSettingsModel>, cx: &App) -> Option<AnyElement> {
    let read = model.read(cx);
    let shown = read.shown()?;
    let app = read.app().read(cx);
    let usable = *app.connection() == Connection::Ready && !read.saving();
    let problem = read.problem().map(str::to_owned);
    let entity = model.clone();
    let switch = Switch::new("load-images-from-the-web")
        .checked(shown.load_from_web)
        .disabled(!usable)
        .on_click(move |on, _, cx| entity.update(cx, |model, cx| model.set(*on, cx)));
    let body = v_flex()
        .gap_3()
        .children(
            problem.map(|problem| alert(IconName::CircleAlert, cx.theme().danger, problem, cx)),
        )
        .child(group(
            vec![dimmable_row(
                msg("settings-network-pictures-load"),
                Some(LOAD_FROM_WEB_LINE.into()),
                switch.into_any_element(),
                None,
                usable,
                cx,
            )],
            cx,
        ));
    Some(
        section(
            msg("settings-network-pictures-title").get(),
            Some(PICTURES_LINE.get()),
            body,
            cx,
        )
        .into_any_element(),
    )
}
