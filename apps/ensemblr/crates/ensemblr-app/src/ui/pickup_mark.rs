//! The mark of a Workspace a pickup started, the same on a Board card and in
//! a sidebar row.

use ensemblr_client::WorkspaceSummary;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};

use crate::strings::board as words;

/// The widest the pickup's name gets beside the mark.
const NAME_WIDEST: f32 = 96.;

/// The `repeat` mark of a Workspace a pickup started, with its tooltip.
///
/// # Parameters
/// - `summary`: the Workspace.
/// - `surface`: where it is drawn, the start of the element's id.
/// - `named`: whether the pickup's name stands beside the icon.
/// - `cx`: the app context, for the theme.
///
/// # Returns
/// The mark, or `None` when no pickup started the Workspace.
pub(crate) fn mark(
    summary: &WorkspaceSummary,
    surface: &str,
    named: bool,
    cx: &App,
) -> Option<AnyElement> {
    let pickup = summary.pickup.as_ref()?;
    let name: SharedString = pickup.automation.as_str().to_owned().into();
    let id = format!("{surface}-pickup-{}", summary.id);
    Some(
        h_flex()
            .id(ElementId::from(SharedString::from(id.clone())))
            .probe(id)
            .flex_none()
            .gap_1()
            .text_color(cx.theme().muted_foreground)
            .tip(words::pickup_tip(&name))
            .child(Icon::default().path("icons/repeat.svg").xsmall())
            .when(named, |mark| {
                mark.child(div().max_w(px(NAME_WIDEST)).truncate().child(name))
            })
            .into_any_element(),
    )
}
