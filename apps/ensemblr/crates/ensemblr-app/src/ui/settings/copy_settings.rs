//! "Copy settings to…" (phase 19 §7.2): a dialog naming the source, the
//! Environments it can go to, how many values will be written and which are
//! left because they belong to one computer. Confirm runs
//! `across::copy_settings`.

use std::rc::Rc;

use ensemblr_client::across;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::settings_parts::choices::RadioFocus;
use ensemblr_ui::settings_parts::{alert, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Task, Window, div,
};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, IconName, WindowExt as _, v_flex};

use super::header::Editing;
use crate::state::app::AppState;
use crate::state::environments::copy::{CopyPlan, plan};
use crate::state::environments::list::Choice;
use crate::strings::copy as words;
use crate::ui::environments::targets::{self, Route};

/// Opens the dialog for the Environment Settings names, or this computer's.
/// `None` while there is nowhere to copy to.
pub(crate) fn open(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<CopyView>> {
    let editing = cx.try_global::<Editing>().and_then(|editing| editing.0);
    let choices = app.read(cx).environment_choices();
    let from = super::header::editing(&choices, editing)?.clone();
    let targets: Vec<Choice> = app.read(cx).copy_targets(from.id);
    if targets.is_empty() {
        return None;
    }
    let view = cx.new(|cx| CopyView::new(app.clone(), from, targets, cx));
    dialog::open(Size::Medium, &view, window, cx);
    Some(view)
}

/// What the dialog holds.
pub(crate) struct CopyView {
    route: Route,
    plan: Option<Result<CopyPlan, ()>>,
    focus: RadioFocus,
}

impl CopyView {
    pub(crate) fn new(
        app: Entity<AppState>,
        from: Choice,
        targets: Vec<Choice>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let view = Self {
            route: Route::new(app, from, targets),
            plan: None,
            focus: RadioFocus::new(cx),
        };
        view.ask_plan(cx);
        view
    }

    fn ask_plan(&self, cx: &mut Context<'_, Self>) {
        let app = self.route.app.read(cx);
        let (Some(client), Some(ssh)) = (
            app.client_for(self.route.from.id).cloned(),
            app.ssh_places(),
        ) else {
            return;
        };
        let running = ssh.io.run(async move { plan(&client).await });
        cx.spawn(async move |this, cx| {
            let result = match running.await {
                Some(Ok(plan)) => Ok(plan),
                Some(Err(error)) => {
                    tracing::warn!(%error, "couldn't count the settings to copy");
                    Err(())
                }
                None => Err(()),
            };
            let _gone = this.update(cx, |this, cx| {
                this.plan = Some(result);
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows `plan` without asking, for fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn plan_is(&mut self, plan: CopyPlan, cx: &mut Context<'_, Self>) {
        self.plan = Some(Ok(plan));
        cx.notify();
    }

    fn target(&self) -> Option<&Choice> {
        self.route
            .targets
            .iter()
            .find(|target| Some(target.id) == self.route.selected)
    }

    /// How many settings the plan would write, once it is counted.
    fn count(&self) -> Option<usize> {
        match &self.plan {
            Some(Ok(plan)) => Some(plan.count),
            _ => None,
        }
    }
}

impl Render for CopyView {
    /// The dialog's body, redrawn in `window` from the view in `cx`.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let pick: targets::OnPick = Rc::new(move |id, cx| {
            let _gone = this.update(cx, |this, cx| {
                this.route.selected = Some(id);
                cx.notify();
            });
        });
        let target_name = self.target().map(|target| target.name.clone());
        let summary = match (&self.plan, &target_name) {
            (Some(Ok(plan)), Some(to)) => {
                let mut lines = vec![note(words::will_write(plan.count, to), cx)];
                if !plan.left_out.is_empty() {
                    lines.push(note(words::left_out(&plan.left_out), cx));
                }
                lines.push(note(
                    crate::strings::automation_machines::COPY_NOTE.get(),
                    cx,
                ));
                v_flex().gap_1().children(lines).into_any_element()
            }
            (Some(Err(())), _) => alert(
                IconName::TriangleAlert,
                ensemblr_ui::theme::hues(cx).failed,
                words::PLAN_FAILED,
                cx,
            ),
            _ => note(words::PLANNING, cx).into_any_element(),
        };
        v_flex()
            .debug_selector(|| "environment-copy-settings".to_owned())
            .gap_4()
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::settings_body(&self.route.from.name)),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(words::COPY_TO),
                    )
                    .child(targets::list(
                        "copy-settings-to",
                        &self.route,
                        &self.focus,
                        dialog::working(cx.entity_id()),
                        &pick,
                        window,
                        cx,
                    )),
            )
            .child(summary)
    }
}

impl Dialog for CopyView {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::SETTINGS_TITLE.into())
    }

    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let label = if dialog::working(cx.entity_id()) {
            words::COPYING.get().to_owned()
        } else {
            self.count().map_or_else(
                || words::SETTINGS_OK_PLAIN.get().to_owned(),
                words::settings_ok,
            )
        };
        Some(label.into())
    }

    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        self.target().is_some() && self.count().is_some_and(|count| count > 0)
    }

    /// Copies the settings to the picked target.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let Some(target) = self.target().cloned() else {
            return Task::ready(Ok(false));
        };
        let (from, to, ssh) = {
            let app = self.route.app.read(cx);
            (
                app.client_for(self.route.from.id).cloned(),
                app.client_for(target.id).cloned(),
                app.ssh_places(),
            )
        };
        let (Some(from), Some(to), Some(ssh)) = (from, to, ssh) else {
            return Task::ready(Ok(false));
        };
        let running = ssh
            .io
            .run(async move { across::copy_settings(&from, &to).await });
        let handle = window.window_handle();
        cx.spawn(async move |_, cx| match running.await {
            Some(Ok(done)) => {
                let text = words::settings_copied(done.count, &target.name);
                let _closed = handle.update(cx, |_, window, cx| {
                    window.push_notification(Notification::info(text), cx);
                });
                Ok(true)
            }
            Some(Err(error)) => Err(error.to_string().into()),
            None => Err(words::PLAN_FAILED.into()),
        })
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::SshTarget;
    use ensemblr_core::EnvironmentId;
    use gpui::TestAppContext;

    use super::*;
    use crate::model::Connection;
    use crate::model::environment::Reach;
    use crate::state::environments::EnvironmentConn;

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn choice(n: u128, name: &str, own: bool) -> Choice {
        Choice {
            id: env(n),
            name: name.to_owned(),
            ready: true,
            own,
        }
    }

    #[gpui::test]
    fn copy_settings_starts_on_the_first_target_and_waits_for_the_count(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::offline());
        let view = cx.new(|cx| {
            CopyView::new(
                app.clone(),
                choice(1, "here", true),
                vec![choice(2, "studio", false), choice(3, "build", false)],
                cx,
            )
        });
        view.read_with(cx, |view, _| {
            assert_eq!(view.route.selected, Some(env(2)));
            assert!(view.plan.is_none());
        });
        view.update(cx, |view, cx| {
            view.plan_is(
                CopyPlan {
                    count: 3,
                    left_out: vec!["theme"],
                },
                cx,
            );
        });
        view.read_with(cx, |view, _| {
            assert_eq!(
                view.plan,
                Some(Ok(CopyPlan {
                    count: 3,
                    left_out: vec!["theme"]
                }))
            );
            assert_eq!(
                view.target().map(|target| target.name.as_str()),
                Some("studio")
            );
        });
    }

    #[gpui::test]
    fn enter_leaves_copy_settings_open_while_its_button_is_off(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        let mut studio = EnvironmentConn::saved(
            env(2),
            "studio".to_owned(),
            Reach::Ssh(
                SshTarget {
                    host: "studio.local".to_owned(),
                    user: None,
                    port: None,
                    identity: None,
                },
                None,
            ),
        );
        studio.connection = Connection::Ready;
        let view = window.update(|window, cx| {
            let app = cx.new(|_| AppState::offline().with_environments(None, vec![studio]));
            open(&app, window, cx)
        });
        assert!(view.is_some(), "there is nowhere to copy to");
        window.run_until_parked();

        window.simulate_keystrokes("enter");
        window.run_until_parked();
        assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    }
}
