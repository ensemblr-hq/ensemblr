//! A Project's Connectors, in a dialog from its menu in the sidebar, for
//! a change without leaving the Task open beside it. The Project screen's
//! Connectors tab lists the same Connectors inline (`ui::project_view`).

use concierge_client::ConnectorScope;
use concierge_core::ProjectId;
use ensemblr_ui::dialog::{self, Kind, Size};
use gpui::{
    AppContext as _, Entity, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Window, px,
};
use gpui_component::v_flex;

use super::{ConnectorList, Place, scrolling_list};
use crate::model::connectors::PROJECT_LINE;
use crate::state::app::AppState;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::ui::settings::parts::note;
use crate::words::tr_with;

/// How tall the list gets before it scrolls.
const LIST_HEIGHT: f32 = 460.;

/// Opens the dialog for the Project `project`, called `name`. It reads the
/// Connectors as it opens; each change goes out at once.
pub(crate) fn open_project_connectors(
    project: ProjectId,
    name: &str,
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
    name: &str,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let list = cx.new(|cx| ConnectorList::new(model, Place::Project, cx));
    let title: SharedString = tr_with("connectors-project-title", &[("name", name.into())]).into();
    dialog::open(
        Kind::Info,
        Size::Large,
        window,
        cx,
        move |dialog, window, cx| {
            let body = dialog.child(v_flex().gap_3().child(note(PROJECT_LINE, cx)).child(
                scrolling_list(
                    "project-connectors",
                    px(LIST_HEIGHT),
                    list.clone().into_any_element(),
                    window,
                    cx,
                ),
            ));
            (title.clone(), body)
        },
    );
}
