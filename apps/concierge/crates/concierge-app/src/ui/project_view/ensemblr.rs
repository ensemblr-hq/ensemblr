//! The Ensemblr tab (ADR 0186): what this Project's Tasks get of the
//! Ensemblr Bridge, and the Ensemblr Projects they reach through it, picked
//! in the shared multi-select field from the Projects Ensemblr has on this
//! computer. Ensemblr's e leads the tab's label, in Ensemblr's blue while
//! the Project's Tasks reach its links. The tab isn't there while Ensemblr
//! was never run here.

use concierge_client::EnsemblrState;
use concierge_core::ConnectorSetting;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
};
use gpui::{SharedString, Styled as _, div};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _};

use super::ProjectView;
use crate::model::connectors::ensemblr::links::{PROJECT_LINE, SECTION_TITLE};
use crate::model::connectors::ensemblr::{OFF_UNLESS, TITLE, bridge_info};
use crate::model::connectors::warning;
use crate::ui::connectors::{alerts, ensemblr_mark, setting_picker, warning_line};
use crate::ui::settings::parts::{group, note, row, section};

/// The line under "For this Project's Tasks".
const SETTING_LINE: &str = "What every Task in this Project gets, unless the Task changes it. A \
     Task also needs a linked Ensemblr Project below.";

impl ProjectView {
    /// Whether the app shows no part of the Bridge: Ensemblr was never run
    /// on this computer.
    pub(super) fn ensemblr_hidden(&self, cx: &App) -> bool {
        self.ensemblr_links.read(cx).is_hidden(cx)
    }

    /// The e before the Ensemblr tab's label: in the label's ink, or in
    /// Ensemblr's blue while the Project's Tasks reach its links: Ensemblr
    /// runs, the Project links one and its setting isn't Off.
    pub(super) fn ensemblr_tab_mark(&self, active: bool, cx: &App) -> Icon {
        let links = self.ensemblr_links.read(cx);
        let running = links.state(cx) == Some(EnsemblrState::Running);
        let on = self
            .model
            .read(cx)
            .connectors()
            .read(cx)
            .shown()
            .is_some_and(|report| {
                bridge_info(&report).is_some_and(|info| info.effective != ConnectorSetting::Off)
            });
        let lit = running && on && !links.own(cx).is_empty();
        let ink = if active {
            cx.theme().foreground
        } else {
            cx.theme().muted_foreground
        };
        ensemblr_mark(lit, ink, cx).small()
    }

    /// The Ensemblr tab's sections: the Project's setting for the Bridge,
    /// then the Ensemblr Projects it links.
    pub(super) fn ensemblr_sections(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let field = div()
            .px_4()
            .py_3()
            .child(self.ensemblr_field.clone())
            .into_any_element();
        let linked = (!self.ensemblr_hidden(cx)).then(|| {
            section(
                SECTION_TITLE,
                Some(PROJECT_LINE),
                group(vec![field], cx),
                cx,
            )
            .into_any_element()
        });
        self.setting_section(cx).into_iter().chain(linked).collect()
    }

    /// The Project's setting for the Ensemblr Connector, with the warning
    /// while it isn't Off.
    fn setting_section(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let model = self.model.read(cx).connectors();
        let read = model.read(cx);
        let body = read.shown().and_then(|report| {
            let info = bridge_info(&report)?;
            let picker = setting_picker(
                model,
                &report,
                info,
                SharedString::from("project-ensemblr-setting"),
                read.is_locked(cx),
            );
            let below = match warning(info, info.effective) {
                Some(text) => div()
                    .debug_selector(|| "ensemblr-warning".to_owned())
                    .child(warning_line(text, cx))
                    .into_any_element(),
                None => note(OFF_UNLESS, cx).into_any_element(),
            };
            let rows = vec![row(TITLE, None, picker.into_any_element(), Some(below), cx)];
            Some(
                section(
                    "For this Project's Tasks",
                    Some(SETTING_LINE),
                    group(rows, cx),
                    cx,
                )
                .into_any_element(),
            )
        });
        alerts(model, cx).into_iter().chain(body).collect()
    }
}
