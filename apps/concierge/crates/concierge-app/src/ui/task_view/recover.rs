//! What the buttons of a refused message, a failed turn and a failed agent do
//! in the Task view, and the sign-in a failure shows in place of its button.

use std::rc::Rc;

use concierge_core::Harness;
use ensemblr_ui::timeline::Id;
use ensemblr_ui::timeline::actions::OnChoice;
use gpui::{AnyElement, App, Context, Entity, SharedString, WeakEntity, Window};
use gpui_component::message_scroller::MessageScrollerState;

use crate::model::failure::{CONTINUE, Way};
use crate::model::fix::{Fix, sign_in_method};
use crate::model::rows::Row;
use crate::model::selection::SettingsSection;
use crate::model::timeline::Item;
use crate::state::app::AppState;
use crate::ui::fix::{Look, fix_view};
use crate::ui::task_view::TaskView;
use crate::ui::task_view::lines::prompts::{RETRY, TAKE_BACK, WITHOUT_UNMAPPED};

/// What a press on one of a row's recoveries does: a refused message's Retry,
/// Send without it and Edit, or a failure's ways on.
pub(super) fn recover(view: WeakEntity<TaskView>) -> OnChoice {
    Rc::new(
        move |id: &Id, choice: &SharedString, window: &mut Window, cx: &mut App| {
            let _gone = view.update(cx, |view, cx| {
                match view.history.rows().get(id.source).cloned() {
                    Some(Row::Pending { id: pending, .. }) => view.resolve(pending, choice, cx),
                    Some(Row::Item { item, .. } | Row::SubagentEnd { item, .. }) => {
                        if let Some(way) = Way::of_id(choice) {
                            view.follow_way(way, item, window, cx);
                        }
                    }
                    _ => {}
                }
            });
        },
    )
}

/// Takes `way` on from a failure of `harness`, where the whole app does it:
/// its sign-in, its provider's status page and Diagnostics. Any other way is
/// the view's own, and does nothing here.
pub(crate) fn follow_in_app(way: Way, harness: Harness, app: &Entity<AppState>, cx: &mut App) {
    match way {
        Way::SignIn => app.update(cx, |app, cx| {
            app.sign_in_harness(harness, sign_in_method(harness), cx);
        }),
        Way::StatusPage => {
            if let Some(page) = ensemblr_ui::failures::status_page(harness) {
                cx.open_url(page);
            }
        }
        Way::Diagnostics => app.update(cx, |app, cx| {
            app.show_settings_section(SettingsSection::Diagnostics, cx);
        }),
        Way::Continue | Way::NewChat | Way::SwitchModel => {}
    }
}

/// The sign-in the daemon runs, or last ran, for the Harness whose failure
/// `view` shows in the line `id`, as Diagnostics shows it. `None` when it says
/// nothing of one.
pub(super) fn sign_in(view: &Entity<TaskView>, id: &Id, cx: &App) -> Option<AnyElement> {
    let this = view.read(cx);
    let (Row::Item { item, .. } | Row::SubagentEnd { item, .. }) =
        this.history.rows().get(id.source)?
    else {
        return None;
    };
    let harness = this.harness_at(*item, cx);
    let entity = this.model.read(cx).app();
    let app = entity.read(cx);
    let fix = app
        .fix_for(harness)
        .filter(|fix| matches!(fix, Fix::SignIn { .. } | Fix::SigningIn { .. }))?;
    let look = Look {
        primary: false,
        small: true,
    };
    Some(fix_view(
        &fix,
        app.details_open(harness),
        app.is_fixing(harness),
        look,
        entity,
        cx,
    ))
}

impl TaskView {
    /// The Harness that did the work at the history's item `item`: an agent's
    /// own, or the Task's.
    pub(super) fn harness_at(&self, item: usize, cx: &App) -> Harness {
        let model = self.model.read(cx);
        match model.timeline().items().get(item) {
            Some(Item::Tool(call)) => call.agent.as_ref().map(|agent| agent.harness),
            _ => None,
        }
        .unwrap_or_else(|| model.harness())
    }

    /// Does what `choice` says with the refused message `pending`.
    fn resolve(&self, pending: u64, choice: &str, cx: &mut Context<'_, Self>) {
        self.model.update(cx, |model, cx| match choice {
            RETRY => {
                model.resend(pending, cx);
            }
            WITHOUT_UNMAPPED => {
                model.resend_without_unmapped(pending, cx);
            }
            TAKE_BACK => model.take_back(pending, cx),
            _ => {}
        });
    }

    /// Takes `way` on from the failure at the history's item `item`.
    fn follow_way(
        &mut self,
        way: Way,
        item: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let app = self.model.read(cx).app().clone();
        match way {
            Way::Continue => self.send_continue(cx),
            Way::NewChat => app.update(cx, AppState::new_chat),
            Way::SwitchModel => self
                .composer
                .update(cx, |composer, cx| composer.open_picker(window, cx)),
            Way::SignIn | Way::StatusPage | Way::Diagnostics => {
                follow_in_app(way, self.harness_at(item, cx), &app, cx);
            }
        }
    }

    /// Sends the message that picks a stopped turn up again, and scrolls to it
    /// when it went.
    pub(super) fn send_continue(&self, cx: &mut Context<'_, Self>) {
        let went = self
            .model
            .update(cx, |task, cx| task.send_unboxed(CONTINUE.to_owned(), cx));
        if went {
            self.rows.update(cx, MessageScrollerState::scroll_to_end);
        }
    }
}
