//! The Connectors tab's Ensemblr Projects: the ones every Task in the
//! Project reaches through the Ensemblr Bridge, picked from the Projects
//! Ensemblr has on this computer. It shows nothing while Ensemblr was never
//! run here.

use gpui::{AnyElement, Context, IntoElement as _};

use super::ProjectView;
use crate::model::connectors::ensemblr::links::{PROJECT_LINE, SECTION_TITLE};
use crate::ui::connectors::ensemblr_links::{Frame, link_picker};
use crate::ui::settings::parts::section;

impl ProjectView {
    /// The Connectors tab's sections: the Connectors, then the Ensemblr
    /// Projects while the app shows the Bridge.
    pub(super) fn connectors_sections(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let linked = link_picker(&self.ensemblr_links, Frame::Group, cx).map(|picker| {
            section(SECTION_TITLE, Some(PROJECT_LINE), picker, cx).into_any_element()
        });
        std::iter::once(self.connectors_section(cx))
            .chain(linked)
            .collect()
    }
}
