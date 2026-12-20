//! Integrations: dictation and its speech model (ADR 0142), and phase 14's
//! Linear and Infisical accounts, whose body phase 14 brings here (phase
//! 15 §1.2, Builder C hosts it).

use gpui::{AnyView, App, Context, Entity, IntoElement, Render, Subscription, Window};

use super::pane::PaneContext;
use super::row::form::{Form, pane_view, stack};
use crate::model::settings::Pane;
use crate::model::settings::panes::GroupId;
use crate::state::app::AppState;
use crate::state::dictation::DictationModel;

/// The pane.
///
/// `context` is what every pane reads, `window` the window it opens in and
/// `cx` the app. Returns the pane's view. As the pane opens it reads
/// Linear's custom script file again, which may have changed since the pane
/// last showed, and asks where the speech model is now.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    pane_view(context, window, cx, |config, window, cx| {
        let mut subscriptions = vec![cx.observe(&app, |_, _, cx| cx.notify())];
        app.update(cx, AppState::refresh_linear_script);
        let dictation = crate::state::dictation::dictation(cx);
        if let Some(dictation) = &dictation {
            dictation.update(cx, DictationModel::refresh);
            subscriptions.push(cx.observe(dictation, |_, _, cx| cx.notify()));
        }
        IntegrationsPane {
            form: Form::new(Pane::Integrations, config, window, cx),
            app,
            dictation,
            _subscriptions: subscriptions,
        }
    })
}

/// Integrations, while it shows.
struct IntegrationsPane {
    form: Form,
    app: Entity<AppState>,
    dictation: Option<Entity<DictationModel>>,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for IntegrationsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IntegrationsPane").finish_non_exhaustive()
    }
}

impl Render for IntegrationsPane {
    /// Renders the pane using `window` and `cx`; returns its element.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut sections = vec![super::dictation::group(
            &self.form,
            self.dictation.as_ref(),
            window,
            cx,
        )];
        sections.extend(self.form.groups(&[GroupId::Dictation], window, cx));
        sections.extend(crate::ui::integrations::secrets::sections(
            &self.app, window, cx,
        ));
        sections.push(crate::ui::integrations::linear::settings::section(
            &self.app, None, cx,
        ));
        sections.push(crate::ui::integrations::kaneo::section(&self.app, cx));
        stack(sections)
    }
}
