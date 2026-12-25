//! The Automation screen: the editor for the open Automation, or for a new
//! one. A header above everything holds its name, what starts it and when,
//! and Run now, Save and Delete; four tabs below it hold the prompt, to
//! read formatted or edit as tall as the tab, the settings, the Connectors
//! and the Run history. The settings are built from the rows and sections Settings
//! uses, and each field says what is wrong with it once the user has left
//! it or tried to save; a dot on a tab says it holds something unsaved, a
//! red one something Save would refuse.

mod account;
mod connectors;
mod header;
mod history;
mod machines;
mod prompt;
mod reach;
mod schedule_picker;
mod standing;
mod tabs;
mod trigger;

use ensemblr_ui::tooltip::Tipped as _;
use std::cell::Cell;
use std::rc::Rc;

use concierge_core::AutomationId;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, SharedString,
    Styled as _, Subscription, Window, actions, div, px,
};
use gpui_component::clipboard::Clipboard;
use gpui_component::input::{EditorState, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::automations::AutomationDraft;
use crate::model::automations::form::Field;
use crate::model::automations::tabs::AutomationTab;
use crate::model::grants::HELD_BACK;
use crate::model::shortcuts::Keys;
use crate::state::app::{AppState, ListChanged, RunsChanged};
use crate::state::automation::AutomationModel;
use crate::ui::connectors::{ConnectorList, Place};
use crate::ui::settings::parts::{alert, note_with_code};
use crate::words::tr;
use ensemblr_lang::Msg;

actions!(
    automation,
    [
        /// Saves the open Automation, as its Save button does.
        SaveAutomation,
        /// Shows the Prompt tab.
        ShowPromptTab,
        /// Shows the Settings tab.
        ShowSettingsTab,
        /// Shows the Connectors tab.
        ShowConnectorsTab,
        /// Shows the Runs tab.
        ShowRunsTab
    ]
);

/// The key context the screen's own keys work in.
const KEY_CONTEXT: &str = "Automation";

/// How wide the settings get, so lines stay readable. Settings' panes,
/// and the Project screen's tabs, are as wide.
pub(crate) const FORM_WIDTH: f32 = 760.;

/// Where the name's text, the tabs and the prompt's editor start, from the
/// screen's left edge. The Project screen's start there too.
pub(crate) const INSET: f32 = 24.;

/// How far a field's text sits inside its box: gpui-component's padding
/// for a medium field and its border.
pub(crate) const FIELD_INSET: f32 = 11.;

/// Binds the screen's keys: Ctrl+S saves and Ctrl+1 to Ctrl+4 show the
/// tabs, while the keyboard is anywhere in the screen; ⌘ takes Ctrl's
/// place on macOS. They aren't among the shortcuts Settings rebinds.
pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys(ensemblr_ui::keys::bindings(
        KEY_CONTEXT,
        [
            ("secondary-s", Box::new(SaveAutomation)),
            ("secondary-1", Box::new(ShowPromptTab)),
            ("secondary-2", Box::new(ShowSettingsTab)),
            ("secondary-3", Box::new(ShowConnectorsTab)),
            ("secondary-4", Box::new(ShowRunsTab)),
        ],
        cx,
    ));
}

/// The keys that save, as this platform writes them: the Save button's
/// tooltip.
fn save_keys() -> String {
    Keys::secondary("s").to_string()
}

/// The open Automation.
pub(crate) struct AutomationView {
    model: Entity<AutomationModel>,
    app: Entity<AppState>,
    /// The screen's own, so its keys work while no field has the keyboard.
    focus: FocusHandle,
    tab: AutomationTab,
    /// The saved Automation the tab is remembered for, once there is one.
    remembered_for: Option<AutomationId>,
    name: Entity<InputState>,
    prompt: Entity<EditorState>,
    /// Whether the Prompt tab shows the prompt formatted, to read, rather
    /// than its source in the editor.
    reading: bool,
    /// The reading's own, so a key there turns it to the editor.
    reading_focus: FocusHandle,
    /// Where the reading was last drawn, so a click on it edits about there.
    reading_bounds: Rc<Cell<Bounds<Pixels>>>,
    schedule: Entity<InputState>,
    /// Whether the schedule's cron field shows though the picker can show
    /// the schedule.
    cron_open: bool,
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
        let id = model.read(cx).id();
        // A new Automation opens on its Prompt, a saved one where it was.
        let tab = id.map_or(AutomationTab::Prompt, |id| {
            app.read(cx).layout().automation_tab(id)
        });
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || tr("automations-name-placeholder"))
                .default_value(draft.name.clone())
        });
        let prompt = cx.new(|cx| {
            // A prompt is prose: wrapped, without line numbers, and set in
            // the UI's font by its view; the grammar still marks headings.
            EditorState::new(window, cx)
                .language("markdown")
                .line_number(false)
                .soft_wrap(true)
                .auto_close(false)
                .placeholder_following(window, cx, || tr("automations-prompt-placeholder"))
                .default_value(draft.prompt.clone())
        });
        // A saved prompt that is fine opens to read; a new, empty or
        // refused one opens in the editor.
        let reading = id.is_some()
            && !draft.prompt.trim().is_empty()
            && model.read(cx).field_error(Field::Prompt).is_none();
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
                this.remember_tab(cx);
                cx.notify();
            }),
            // The daemon's answers, such as the next Run, change what shows.
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.subscribe(&app, |_, _, _: &ListChanged, cx| cx.notify()),
            cx.subscribe(&app, |_, _, _: &RunsChanged, cx| cx.notify()),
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
            focus: cx.focus_handle(),
            tab,
            remembered_for: id,
            name,
            prompt,
            reading,
            reading_focus: cx.focus_handle(),
            reading_bounds: Rc::default(),
            schedule,
            cron_open: false,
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

    /// The tab that shows.
    #[cfg(test)]
    const fn tab(&self) -> AutomationTab {
        self.tab
    }

    /// Gives the screen the keyboard as it opens: a new Automation's name,
    /// else the tab it opens on.
    pub(crate) fn focus_first(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.model.read(cx).id().is_none() {
            self.name.update(cx, |input, cx| input.focus(window, cx));
        } else {
            self.focus_tab(window, cx);
        }
    }

    /// The editor this view shows.
    pub(crate) const fn model(&self) -> &Entity<AutomationModel> {
        &self.model
    }

    /// Shows `tab`, gives it the keyboard and keeps it as the tab the
    /// Automation opens on.
    pub(crate) fn show_tab(
        &mut self,
        tab: AutomationTab,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.tab != tab {
            self.tab = tab;
            self.remembered_for = None;
            self.remember_tab(cx);
            cx.notify();
        }
        self.focus_tab(window, cx);
    }

    /// The prompt's editor or its reading takes the keyboard on the Prompt
    /// tab; on the others the screen does, so its keys keep working.
    fn focus_tab(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        match self.tab {
            AutomationTab::Prompt if self.reading => window.focus(&self.reading_focus, cx),
            AutomationTab::Prompt => self.prompt.update(cx, |input, cx| input.focus(window, cx)),
            _ => window.focus(&self.focus, cx),
        }
    }

    /// Keeps the tab that shows as the one the saved Automation opens on,
    /// once for each tab: a new Automation's tab once it is saved.
    fn remember_tab(&mut self, cx: &mut Context<'_, Self>) {
        let Some(id) = self.model.read(cx).id() else {
            return;
        };
        if self.remembered_for == Some(id) {
            return;
        }
        self.remembered_for = Some(id);
        let tab = self.tab;
        self.app
            .update(cx, |app, cx| app.show_automation_tab(id, tab, cx));
    }

    /// Ctrl+S (⌘S on macOS): saves, when Save isn't greyed out.
    fn save(&mut self, _: &SaveAutomation, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.model.update(cx, |model, cx| {
            if model.can_save(cx) {
                model.save(cx);
            }
        });
    }

    /// What the last request refused, or did, and why the Trigger can't
    /// fire, in the boxes Settings uses, over every tab.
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

    /// A tab's sections in a column as wide as Settings' panes, under the
    /// messages, scrolling on its own.
    fn column(
        &self,
        id: &'static str,
        sections: Vec<AnyElement>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let messages = self.messages(cx);
        // The same grid as the header and the Project screen: one left
        // edge, one right edge, the form no wider than Settings' panes.
        h_flex()
            .id(id)
            .size_full()
            .items_start()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(FORM_WIDTH))
                    .gap_6()
                    .px(px(INSET))
                    .py_6()
                    .when(!messages.is_empty(), |form| {
                        form.child(v_flex().gap_3().children(messages))
                    })
                    .children(sections),
            )
            .into_any_element()
    }

    /// What the tab that shows holds.
    fn tab_content(&self, cx: &Context<'_, Self>) -> AnyElement {
        let editable = self.model.read(cx).is_editable(cx);
        let draft: AutomationDraft = self.model.read(cx).draft().clone();
        let saved = self.model.read(cx).id().is_some();
        match self.tab {
            AutomationTab::Prompt => self.prompt_tab(editable, cx),
            AutomationTab::Settings => self.column(
                "automation-settings",
                [
                    Some(self.trigger_section(&draft, editable, cx)),
                    self.account_section(editable, cx),
                    self.machines_section(&draft, editable, cx),
                    Some(self.where_section(&draft, editable, cx).into_any_element()),
                    Some(self.access_section(&draft, editable, cx).into_any_element()),
                    Some(self.grants_section(&draft, editable, cx).into_any_element()),
                ]
                .into_iter()
                .flatten()
                .collect(),
                cx,
            ),
            AutomationTab::Connectors => self.column(
                "automation-connectors",
                vec![self.connectors_section(saved, cx)],
                cx,
            ),
            AutomationTab::Runs => self.column("automation-runs", vec![self.history(cx)], cx),
        }
    }
}

impl Render for AutomationView {
    /// Draws the current Automation tab and explains when its editing is paused.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .id("automation")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::save))
            .on_action(cx.listener(|this, _: &ShowPromptTab, window, cx| {
                this.show_tab(AutomationTab::Prompt, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSettingsTab, window, cx| {
                this.show_tab(AutomationTab::Settings, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowConnectorsTab, window, cx| {
                this.show_tab(AutomationTab::Connectors, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowRunsTab, window, cx| {
                this.show_tab(AutomationTab::Runs, window, cx);
            }))
            .size_full()
            .text_color(cx.theme().foreground)
            .child(self.header(window, cx))
            .when(self.model.read(cx).restart_paused(cx), |body| {
                body.child(div().px(px(INSET)).pb_2().child(alert(
                    IconName::Info,
                    cx.theme().muted_foreground,
                    ensemblr_ui::updates::edit_paused_label(),
                    cx,
                )))
            })
            .child(self.tab_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.tab_content(cx)),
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
        move |this, input, event: &InputEvent, window, cx| match event {
            InputEvent::Change if this.model.read(cx).restart_paused(cx) => {
                this.show_draft(window, cx);
            }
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

/// The text a one-line field or the prompt's editor holds.
trait InputText {
    fn text(&self) -> String;
}

impl InputText for InputState {
    fn text(&self) -> String {
        self.value().to_string()
    }
}

impl InputText for EditorState {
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
        .gap_1()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(label),
                )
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
        .gap_2()
        .text_small()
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
fn copy_button(id: &'static str, tip: Msg, text: String) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .child(Clipboard::new(id).value(text))
        .tip(tip)
}

#[cfg(test)]
mod tests;
