//! Integrations: dictation, and phase 14's Linear and Infisical accounts,
//! whose body phase 14 brings here (phase 15 §1.2, Builder C hosts it).

use gpui::{AnyView, App, Context, Entity, IntoElement, Render, Subscription, Window};

use super::pane::PaneContext;
use super::row::form::{Form, pane_view, stack};
use crate::model::settings::Pane;
use crate::state::app::AppState;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    pane_view(window, cx, |config, window, cx| {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        IntegrationsPane {
            form: Form::new(Pane::Integrations, config, window, cx),
            app,
            _app: subscription,
        }
    })
}

/// Integrations, while it shows.
struct IntegrationsPane {
    form: Form,
    app: Entity<AppState>,
    _app: Subscription,
}

impl std::fmt::Debug for IntegrationsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IntegrationsPane").finish_non_exhaustive()
    }
}

impl Render for IntegrationsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut sections = self.form.groups(&[], window, cx);
        sections.extend(crate::ui::integrations::secrets::sections(
            &self.app, window, cx,
        ));
        sections.push(crate::ui::integrations::linear::settings::section(
            &self.app, None, cx,
        ));
        stack(sections)
    }
}
