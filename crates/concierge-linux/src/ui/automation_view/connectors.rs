//! The Automation editor's Connectors: what each Run gets, Connector by
//! Connector, with Other Connectors to limit a Run to a few. A change to a
//! saved Automation goes out at once, apart from Save; a new one's wait
//! for its first Save.

use gpui::{AnyElement, App, IntoElement, ParentElement as _, Styled as _};
use gpui_component::v_flex;

use super::AutomationView;
use crate::model::connectors::AUTOMATION_LINE;
use crate::ui::settings::parts::{note, section};

/// What a new Automation's list says about when its choices count.
const UNSAVED_NOTE: &str = "These go with the Automation when you save it.";

impl AutomationView {
    pub(super) fn connectors_section(&self, saved: bool, cx: &App) -> AnyElement {
        let body = v_flex()
            .gap_2()
            .child(self.connectors.clone())
            .children((!saved).then(|| note(UNSAVED_NOTE, cx)));
        section("Connectors", Some(AUTOMATION_LINE), body, cx).into_any_element()
    }
}
