//! Integrations: dictation, and phase 14's Linear and Infisical accounts,
//! whose body phase 14 brings here (phase 15 §1.2, Builder C hosts it).

use ensemblr_ui::settings_parts::{group, section};
use gpui::{
    AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div,
};
use gpui_component::ActiveTheme as _;

use super::pane::{Blank, PaneContext};
use super::row::form::{Form, config_of, stack};
use crate::model::settings::Pane;
use crate::strings::settings_rows as words;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = context;
    let Some(config) = config_of(cx) else {
        return Blank::view(cx);
    };
    cx.new(|cx| IntegrationsPane {
        form: Form::new(Pane::Integrations, config, window, cx),
    })
    .into()
}

/// Integrations, while it shows.
struct IntegrationsPane {
    form: Form,
}

impl std::fmt::Debug for IntegrationsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IntegrationsPane").finish_non_exhaustive()
    }
}

impl Render for IntegrationsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut sections = self.form.groups(&[], window, cx);
        // Phase 14's Linear and Infisical bodies go in this slot.
        let accounts = div()
            .px_3()
            .py_2p5()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(words::ACCOUNTS_LATER);
        sections.push(
            section(
                words::ACCOUNTS,
                None,
                group(vec![accounts.into_any_element()], cx),
                cx,
            )
            .into_any_element(),
        );
        stack(sections)
    }
}
