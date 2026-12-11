//! You → Git: GitHub and GitLab as equals (their CLI, who is signed in and
//! how), then branch prefixes, naming, archive, merge, push and commits
//! (phase 15 §1.2, Builder C).

use gpui::{AnyView, App, AppContext as _, Context, IntoElement, Render, Window};

use super::forges::forges;
use super::pane::{Blank, PaneContext};
use super::row::form::{Form, stack};
use crate::model::settings::Pane;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let Some(config) = context.config.clone() else {
        return Blank::view(cx);
    };
    cx.new(|cx| GitPane {
        form: Form::new(Pane::Git, config, window, cx),
        _report: crate::state::prefs::Prefs::get(cx)
            .map(|prefs| prefs.onboarding.clone())
            .map(|onboarding| cx.observe(&onboarding, |_, _, cx| cx.notify())),
    })
    .into()
}

/// Git, while it shows.
struct GitPane {
    form: Form,
    /// The checks' report: it changes as an Install or a Sign-in goes on.
    _report: Option<gpui::Subscription>,
}

impl std::fmt::Debug for GitPane {
    /// Names the pane and leaves out its form and subscription.
    ///
    /// # Arguments
    ///
    /// * `f`: the formatter written to.
    ///
    /// # Returns
    ///
    /// The formatter's result.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitPane").finish_non_exhaustive()
    }
}

impl Render for GitPane {
    /// The forges first, when this computer's are the ones shown (another
    /// Environment's CLIs are its daemon's to report), then the form's groups.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let own = !self.form.config().read(cx).is_elsewhere();
        let mut sections = Vec::new();
        if own {
            sections.push(forges(own, cx));
        }
        sections.extend(self.form.groups(&[], window, cx));
        stack(sections)
    }
}
