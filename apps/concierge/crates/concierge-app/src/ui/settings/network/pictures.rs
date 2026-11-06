//! The Pictures section of Settings' Network pane: *Load images from the
//! web* (ADR 0132). The daemon fetches them; the switch only says whether.

use gpui::{AnyElement, App, Entity, IntoElement as _, ParentElement as _, Styled as _};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, v_flex};

use super::super::parts::{alert, dimmable_row, group, section};
use crate::model::status::Connection;
use crate::state::media::MediaSettingsModel;

/// What the switch's row says under its label.
const LOAD_FROM_WEB_LINE: &str = "Show the pictures an answer links to. Concierge fetches each \
     one once, over a secure connection and without cookies, and keeps it with its Task. While \
     this is off, each picture waits for you to choose Load image.";

/// What the section says under its heading.
const PICTURES_LINE: &str = "Pictures in answers come from your Folders, a Task's files and \
     the web.";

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
                "Load images from the web",
                Some(LOAD_FROM_WEB_LINE.into()),
                switch.into_any_element(),
                None,
                usable,
                cx,
            )],
            cx,
        ));
    Some(section("Pictures", Some(PICTURES_LINE), body, cx).into_any_element())
}
