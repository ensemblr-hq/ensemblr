//! A Project's Connectors, in a dialog from its menu in the sidebar, for
//! a change without leaving the Task open beside it. The Project screen's
//! Connectors tab lists the same Connectors inline (`ui::project_view`).

use concierge_client::ConnectorScope;
use concierge_core::ProjectId;
use ensemblr_ui::dialog::{self, Dialog, Size};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, px,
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
    let title = tr_with("connectors-project-title", &[("name", name.into())]).into();
    let view = cx.new(|_| ProjectConnectors { list, title });
    dialog::open_view(Size::Large, &view, window, cx);
}

/// The dialog of a Project's Connectors.
struct ProjectConnectors {
    list: Entity<ConnectorList>,
    title: SharedString,
}

impl Render for ProjectConnectors {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(note(PROJECT_LINE, cx))
            .child(scrolling_list(
                "project-connectors",
                px(LIST_HEIGHT),
                self.list.clone().into_any_element(),
                window,
                cx,
            ))
    }
}

impl Dialog for ProjectConnectors {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.title.clone())
    }
}
