//! The Automation view: the editor for the open Automation, or for a new
//! one, with its Run history under it. The form is built from the rows
//! and sections Settings uses, and each field says what is wrong with it
//! once the user has left it or tried to save.

mod connectors;
mod history;
mod reach;
mod standing;
mod trigger;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::clipboard::Clipboard;
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::switch::Switch;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::automations::form::Field;
use crate::model::automations::{AutomationDraft, relative};
use crate::model::grants::HELD_BACK;
use crate::state::app::AppState;
use crate::state::automation::{AutomationModel, Pending};
use crate::ui::connectors::{ConnectorList, Place};
use crate::ui::parts::{muted, now_ms};
use crate::ui::settings::parts::{alert, note_with_code};
use crate::ui::task_view::HEADER_HEIGHT;
use standing::Standing;

/// How wide the form gets, so lines stay readable. Settings' panes are as
/// wide.
const FORM_WIDTH: f32 = 760.;

/// How tall the prompt's box is.
const PROMPT_HEIGHT: f32 = 120.;

/// The open Automation.
pub(crate) struct AutomationView {
    model: Entity<AutomationModel>,
    app: Entity<AppState>,
    name: Entity<InputState>,
    prompt: Entity<TextareaState>,
    schedule: Entity<InputState>,
    /// The Connectors each Run gets.
    connectors: Entity<ConnectorList>,
    _subscriptions: Vec<Subscription>,
}

impl AutomationView {
    pub(crate) fn new(
        model: Entity<AutomationModel>,
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let draft = model.read(cx).draft().clone();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Weekly receipts")
                .default_value(draft.name.clone())
        });
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("What should Claude do each time this runs?")
                .default_value(draft.prompt.clone())
        });
        let schedule = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("0 9 * * 1-5")
                .default_value(draft.schedule.clone())
        });
        let subscriptions = vec![
            // The form follows the draft, so what the daemon changed, or an
            // edit refused while saving, shows as it is.
            cx.observe_in(&model, window, |this, _, window, cx| {
                this.show_draft(window, cx);
                cx.notify();
            }),
            // The daemon's answers, such as the next Run, change what shows.
            cx.observe(&app, |_, _, cx| cx.notify()),
            follow(&name, Field::Name, |d, value| d.name = value, window, cx),
            follow(
                &prompt,
                Field::Prompt,
                |d, value| d.prompt = value,
                window,
                cx,
            ),
            follow(
                &schedule,
                Field::Schedule,
                |d, value| d.schedule = value,
                window,
                cx,
            ),
        ];
        let listed = model.read(cx).connectors().clone();
        let connectors = cx.new(|cx| ConnectorList::new(listed, Place::Automation, cx));
        Self {
            model,
            app,
            name,
            prompt,
            schedule,
            connectors,
            _subscriptions: subscriptions,
        }
    }

    /// Puts the draft's text into the boxes that differ from it.
    fn show_draft(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let draft = self.model.read(cx).draft().clone();
        for (input, value) in [(&self.name, draft.name), (&self.schedule, draft.schedule)] {
            if input.read(cx).value() != value.as_str() {
                input.update(cx, |input, cx| input.set_value(value, window, cx));
            }
        }
        if self.prompt.read(cx).value() != draft.prompt.as_str() {
            self.prompt
                .update(cx, |input, cx| input.set_value(draft.prompt, window, cx));
        }
    }

    /// What the name, prompt and schedule boxes hold.
    #[cfg(test)]
    fn texts(&self, cx: &App) -> (String, String, String) {
        (
            self.name.read(cx).value().to_string(),
            self.prompt.read(cx).value().to_string(),
            self.schedule.read(cx).value().to_string(),
        )
    }

    /// Gives the name box the keyboard, as a new Automation opens.
    pub(crate) fn focus_name(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name.update(cx, |input, cx| input.focus(window, cx));
    }

    /// The editor this view shows.
    pub(crate) const fn model(&self) -> &Entity<AutomationModel> {
        &self.model
    }

    /// The bar over the form: the name, whether the Trigger is armed or the
    /// Automation is turned off, the switch that turns it on and off, and
    /// Run now and Save.
    fn header(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let draft = model.draft();
        let title = if draft.name.trim().is_empty() {
            "New Automation".to_owned()
        } else {
            draft.name.trim().to_owned()
        };
        let info = model
            .id()
            .and_then(|id| self.app.read(cx).automations().get(id));
        let pending = model.pending();
        let connected = self.app.read(cx).client().is_some();
        let saved = model.id().is_some();
        let held_back = model.held_back(cx);
        let (last, standing) = info.map_or((None, None), |info| {
            (info.last_run, Some(Standing::of(info.enabled, info.armed)))
        });
        let (save, run) = (self.model.clone(), self.model.clone());
        h_flex()
            .id("automation-header")
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .gap_2()
            .pl_4()
            .pr_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .children(standing.map(Standing::tag))
                    .when(model.is_dirty() && saved, |row| {
                        row.child(muted("Unsaved changes", cx))
                    })
                    .children(
                        last.map(|last| {
                            muted(format!("Last Run {}", relative(last, now_ms())), cx)
                        }),
                    ),
            )
            .children(self.enabled_switch(connected, cx))
            .child(
                Button::new("run-now")
                    .small()
                    .outline()
                    .icon(IconName::Play)
                    .label("Run now")
                    .tooltip(if held_back {
                        HELD_BACK
                    } else if model.is_dirty() {
                        "Starts a Run of the saved Automation, without your unsaved changes"
                    } else {
                        "Starts a Run now, without waiting for the Trigger"
                    })
                    .loading(pending == Some(Pending::Starting))
                    .disabled(!saved || !connected || pending.is_some() || held_back)
                    .on_click(move |_, _, cx| run.update(cx, AutomationModel::run_now)),
            )
            .child(
                Button::new("save-automation")
                    .small()
                    .primary()
                    .icon(IconName::Check)
                    .label("Save")
                    .loading(pending == Some(Pending::Saving))
                    .when(held_back, |button| button.tooltip(HELD_BACK))
                    .disabled(!model.is_dirty() || pending.is_some() || held_back)
                    .on_click(move |_, _, cx| save.update(cx, AutomationModel::save)),
            )
    }

    /// The switch that turns the saved Automation on and off at once, apart
    /// from the form and its Save.
    fn enabled_switch(&self, connected: bool, cx: &Context<'_, Self>) -> Option<Switch> {
        let model = self.model.read(cx);
        let enabled = model.shows_enabled(cx)?;
        let busy = model.pending().is_some();
        let held_back = model.held_back(cx);
        let switch = self.model.clone();
        Some(
            Switch::new("automation-enabled")
                .small()
                .label("Enabled")
                .checked(enabled)
                .tooltip(match (enabled, held_back) {
                    (true, _) => "Turn off to stop the Trigger starting Runs. Run now still works.",
                    (false, true) => HELD_BACK,
                    (false, false) => "Turn on to let the Trigger start Runs again",
                })
                // Turning one off stays possible.
                .disabled(!connected || busy || (held_back && !enabled))
                .on_click(move |enabled, _, cx| {
                    let enabled = *enabled;
                    switch.update(cx, |model, cx| model.set_enabled(enabled, cx));
                })
                .mr_1(),
        )
    }

    /// What the last request refused, or did, and why the Trigger can't fire,
    /// in the boxes Settings uses, over the form.
    fn messages(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let model = self.model.read(cx);
        let theme = cx.theme();
        let said = if let Some(error) = model.error() {
            Some(alert(
                IconName::CircleAlert,
                theme.danger,
                error.to_owned(),
                cx,
            ))
        } else if model.held_back(cx) {
            Some(alert(IconName::Info, theme.muted_foreground, HELD_BACK, cx))
        } else {
            model
                .note()
                .map(|note| alert(IconName::CircleCheck, theme.success, note.to_owned(), cx))
        };
        let problem = model
            .id()
            .and_then(|id| self.app.read(cx).automations().get(id))
            .and_then(|info| info.problem.clone())
            .filter(|text| !text.is_empty())
            .map(|problem| alert(IconName::TriangleAlert, theme.warning, problem, cx));
        said.into_iter().chain(problem).collect()
    }

    /// The name and the prompt, the two things every Automation needs.
    fn what_section(&self, editable: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let name_error = model.field_error(Field::Name).map(|e| e.to_string());
        let prompt_error = model.field_error(Field::Prompt).map(|e| e.to_string());
        let danger = cx.theme().danger;
        v_flex()
            .gap_5()
            .child(field(
                "Name",
                Some("What the sidebar and the terminal command call it."),
                Input::new(&self.name)
                    .disabled(!editable)
                    .when(name_error.is_some(), |input| input.border_color(danger))
                    .into_any_element(),
                name_error.map(|error| field_error(error, danger)),
                cx,
            ))
            .child(field(
                "Prompt",
                Some("What Claude is asked on every Run."),
                Textarea::new(&self.prompt)
                    .disabled(!editable)
                    .h(px(PROMPT_HEIGHT))
                    .when(prompt_error.is_some(), |input| input.border_color(danger))
                    .into_any_element(),
                prompt_error.map(|error| field_error(error, danger)),
                cx,
            ))
    }

    /// Delete, with the question before it.
    fn delete_row(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        model.id()?;
        let pending = model.pending();
        let (ask, confirm, cancel) = (self.model.clone(), self.model.clone(), self.model.clone());
        Some(if model.is_confirming_delete() {
            h_flex()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .child("Delete this Automation? Its Runs, and the Tasks they are, stay."),
                )
                .child(
                    Button::new("confirm-delete")
                        .small()
                        .danger()
                        .label("Delete")
                        .on_click(move |_, _, cx| confirm.update(cx, AutomationModel::delete)),
                )
                .child(
                    Button::new("cancel-delete")
                        .small()
                        .outline()
                        .label("Cancel")
                        .on_click(move |_, _, cx| {
                            cancel.update(cx, AutomationModel::cancel_delete);
                        }),
                )
                .into_any_element()
        } else {
            h_flex()
                .child(
                    Button::new("delete-automation")
                        .small()
                        .ghost()
                        .text_color(cx.theme().danger)
                        .icon(IconName::Delete)
                        .label("Delete Automation")
                        .loading(pending == Some(Pending::Deleting))
                        .disabled(pending.is_some())
                        .on_click(move |_, _, cx| ask.update(cx, AutomationModel::ask_to_delete)),
                )
                .into_any_element()
        })
    }
}

impl Render for AutomationView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let editable = self.model.read(cx).is_editable();
        let draft: AutomationDraft = self.model.read(cx).draft().clone();
        let messages = self.messages(cx);
        let form = v_flex()
            .w_full()
            .max_w(px(FORM_WIDTH))
            .gap_8()
            .px_6()
            .py_5()
            .text_color(cx.theme().foreground)
            .when(!messages.is_empty(), |form| {
                form.child(v_flex().gap_3().children(messages))
            })
            .child(self.what_section(editable, cx))
            .child(self.trigger_section(&draft, editable, cx))
            .child(self.where_section(&draft, editable, cx))
            .child(self.access_section(&draft, editable, cx))
            .child(self.grants_section(&draft, editable, cx))
            .child(self.connectors_section(self.model.read(cx).id().is_some(), cx))
            .child(self.history(cx))
            // Deleting is set apart at the end, below everything it loses.
            .children(self.delete_row(cx).map(|row| {
                div()
                    .pt_4()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(row)
            }));
        v_flex().size_full().child(self.header(cx)).child(
            h_flex()
                .id("automation-body")
                .flex_1()
                .min_h_0()
                .justify_center()
                .items_start()
                .overflow_y_scrollbar()
                .child(form),
        )
    }
}

/// Keeps `field` of the draft in step with what `input` holds, and tells
/// the editor when the user leaves it.
fn follow<T>(
    input: &Entity<T>,
    field: Field,
    set: impl Fn(&mut AutomationDraft, String) + 'static,
    window: &mut Window,
    cx: &mut Context<'_, AutomationView>,
) -> Subscription
where
    T: gpui::EventEmitter<InputEvent> + InputText + 'static,
{
    cx.subscribe_in(
        input,
        window,
        move |this, input, event: &InputEvent, _, cx| match event {
            InputEvent::Change => {
                let value = input.read(cx).text();
                this.model
                    .update(cx, |model, cx| model.edit(|d| set(d, value), cx));
            }
            InputEvent::Blur => {
                this.model.update(cx, |model, cx| model.leave(field, cx));
            }
            InputEvent::PressEnter { .. } | InputEvent::Focus => {}
        },
    )
}

/// The text a one-line or many-line field holds.
trait InputText {
    fn text(&self) -> String;
}

impl InputText for InputState {
    fn text(&self) -> String {
        self.value().to_string()
    }
}

impl InputText for TextareaState {
    fn text(&self) -> String {
        self.value().to_string()
    }
}

/// A form field: its label with an optional hint under it, the hint's
/// `backticked` parts in the code font, then `content`, then `below`: what
/// is wrong with it, or what it means.
fn field(
    label: &'static str,
    hint: Option<&'static str>,
    content: AnyElement,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_1p5()
        .child(
            v_flex()
                .gap_0p5()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(label))
                .children(hint.map(|hint| note_with_code(hint, cx))),
        )
        .child(content)
        .children(below)
        .into_any_element()
}

/// What is wrong with a field, in the danger colour under it.
fn field_error(text: impl Into<SharedString>, color: Hsla) -> AnyElement {
    h_flex()
        .items_start()
        .gap_1p5()
        .text_xs()
        .text_color(color)
        .child(
            div()
                .pt_px()
                .child(Icon::new(IconName::CircleAlert).xsmall()),
        )
        .child(div().flex_1().min_w_0().child(text.into()))
        .into_any_element()
}

/// A button that puts `text` on the clipboard and shows a check mark for a
/// moment once it has.
fn copy_button(id: &'static str, what: &'static str, text: String) -> impl IntoElement {
    div().debug_selector(move || id.to_owned()).child(
        Clipboard::new(id)
            .small()
            .value(text)
            .tooltip(format!("Copy the {what}")),
    )
}

#[cfg(test)]
mod tests {
    use concierge_client::{AutomationInfo, AutomationSpec, TriggerSpec};
    use concierge_core::{AccessLevel, ApprovalMode, AutomationId, MachineId};
    use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
    use tokio::runtime::Runtime;

    use super::AutomationView;
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;
    use crate::state::automation::AutomationModel;

    fn automation_id() -> AutomationId {
        "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
    }

    fn receipts(name: &str, prompt: &str) -> AutomationInfo {
        AutomationInfo {
            id: automation_id(),
            slug: concierge_core::Slug::of(name).to_string(),
            spec: AutomationSpec {
                name: name.to_owned(),
                prompt: prompt.to_owned(),
                project: None,
                folders: Vec::new(),
                access: AccessLevel::FolderAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Auto,
                trigger: TriggerSpec::Schedule {
                    cron: "0 9 * * MON".to_owned(),
                },
            },
            home_machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa"
                .parse::<MachineId>()
                .unwrap(),
            enabled: true,
            armed: true,
            problem: None,
            next_run: None,
            last_run: None,
            webhook: None,
        }
    }

    /// The editor of `saved`, in a window of its own, with the app it reads
    /// and the runtime the app's I/O runs on.
    fn editor(
        saved: AutomationInfo,
        cx: &mut TestAppContext,
    ) -> (
        Entity<AutomationView>,
        Entity<AutomationModel>,
        Entity<AppState>,
        &mut VisualTestContext,
        Runtime,
    ) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        cx.update(gpui_component::init);
        let app = cx.new(|_| AppState::new(io));
        app.update(cx, |app, cx| app.automations_loaded(vec![saved], cx));
        let mut shown: Option<(Entity<AutomationView>, Entity<AutomationModel>)> = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let model = cx.new(|cx| AutomationModel::new(app.clone(), Some(automation_id()), cx));
            let view = cx.new(|cx| AutomationView::new(model.clone(), app.clone(), window, cx));
            shown = Some((view.clone(), model));
            gpui::base::Root::new(view, window, cx)
        });
        let (view, model) = shown.unwrap();
        (view, model, app, cx, runtime)
    }

    #[gpui::test]
    fn the_form_shows_the_draft_whoever_changed_it(cx: &mut TestAppContext) {
        let (view, model, app, cx, _runtime) = editor(receipts("Receipts", "Sort them"), cx);
        let texts = |cx: &VisualTestContext| view.read_with(cx, AutomationView::texts);
        assert_eq!(
            texts(cx),
            ("Receipts".into(), "Sort them".into(), "0 9 * * MON".into())
        );

        // A change from another client reaches a form with nothing typed.
        app.update(cx, |app, cx| {
            app.automations_loaded(vec![receipts("Receipts 2026", "Sort them by month")], cx);
        });
        cx.run_until_parked();
        assert_eq!(
            texts(cx),
            (
                "Receipts 2026".into(),
                "Sort them by month".into(),
                "0 9 * * MON".into()
            )
        );

        // A draft changed by anything but typing shows in the boxes too.
        model.update(cx, |model, cx| {
            model.edit(|draft| draft.schedule = "*/5 * * * *".to_owned(), cx);
        });
        cx.run_until_parked();
        assert_eq!(texts(cx).2, "*/5 * * * *");
    }

    #[gpui::test]
    fn the_terminal_commands_button_copies_it(cx: &mut TestAppContext) {
        let saved = receipts("Receipts", "Sort them");
        let saved = AutomationInfo {
            spec: AutomationSpec {
                trigger: TriggerSpec::TerminalCommand,
                ..saved.spec
            },
            ..saved
        };
        let (_view, _model, _app, cx, _runtime) = editor(saved, cx);
        // Tall enough that the Trigger section is in view.
        cx.simulate_resize(size(px(1200.), px(2400.)));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });

        let button = cx.debug_bounds("copy-command").unwrap();
        cx.simulate_click(button.center(), Modifiers::none());
        let copied = cx
            .update(|_, cx| cx.read_from_clipboard())
            .and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("concierge run receipts"));
    }
}
