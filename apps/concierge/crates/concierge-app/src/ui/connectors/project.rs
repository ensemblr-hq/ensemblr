//! A Project's Connectors, in a dialog from its menu in the sidebar, for
//! a change without leaving the Task open beside it. The Project screen's
//! Connectors tab lists the same Connectors inline (`ui::project_view`).

use concierge_client::ConnectorScope;
use concierge_core::ProjectId;
use gpui::{
    AppContext as _, Entity, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Window, px,
};
use gpui_component::WindowExt as _;
use gpui_component::v_flex;

use super::{ConnectorList, Place, scrolling_list};
use crate::model::connectors::PROJECT_LINE;
use crate::state::app::AppState;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::ui::settings::parts::note;

/// How wide the dialog is.
const WIDTH: f32 = 680.;

/// How tall the list gets before it scrolls.
const LIST_HEIGHT: f32 = 460.;

/// Opens the dialog for the Project `project`, called `name`. It reads the
/// Connectors as it opens; each change goes out at once.
pub(crate) fn open_project_connectors(
    project: ProjectId,
    name: SharedString,
    app: Entity<AppState>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let target = Target::Scope(ConnectorScope::Project { project });
    let model = cx.new(|cx| ConnectorsModel::new(app, target, cx));
    show_project_connectors(model, name, window, cx);
}

/// Opens the dialog for `model`'s Project, called `name`.
pub(crate) fn show_project_connectors(
    model: Entity<ConnectorsModel>,
    name: SharedString,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let list = cx.new(|cx| ConnectorList::new(model, Place::Project, cx));
    window.open_dialog(cx, move |dialog, window, cx| {
        dialog
            .width(px(WIDTH))
            .title(format!("Connectors for “{name}”"))
            .child(
                v_flex()
                    .gap_3()
                    .child(note(PROJECT_LINE, cx))
                    .child(scrolling_list(
                        "project-connectors",
                        px(LIST_HEIGHT),
                        list.clone().into_any_element(),
                        window,
                        cx,
                    )),
            )
    });
}
