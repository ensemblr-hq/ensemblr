//! The Prompt tab: the prompt formatted to read, as Project instructions
//! are, or in an editor as tall as the tab, highlighted as Markdown; with
//! its line count, the switch between the two and the button that opens it
//! in the user's own editor (ADR 0062).
//!
//! A saved prompt opens to read. Edit, Enter, typing or a click on the text
//! turns it to the editor, the cursor at the end, or about where the click
//! was; what was typed lands there.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
    rems,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Editor, Position};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::{AutomationView, INSET, field_error};
use crate::model::automations::form::Field;
use crate::model::automations::tabs::{edit_point, line_count};
use crate::state::automation::AutomationModel;
use crate::ui::markdown;

/// The widest the prompt's text runs, so its lines stay readable.
const PROMPT_WIDTH: f32 = 760.;

/// What the foot of the tab says while the prompt is open in the user's
/// editor.
const OPEN_ELSEWHERE: &str = "Open in your editor. Saving it there brings it back here.";

impl AutomationView {
    pub(super) fn prompt_tab(&self, editable: bool, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let error = model
            .field_error(Field::Prompt)
            .map(|error| error.to_string());
        let lines = line_count(&model.draft().prompt);
        let elsewhere = model.prompt_file().is_some();
        let messages = self.messages(cx);
        let theme = cx.theme();
        let danger = theme.danger;
        let open = self.model.clone();
        let body = if self.reading {
            self.reading(cx)
        } else {
            // Source, as the Skill editor shows it: the code font and
            // Markdown's own marks, never half rendered.
            Editor::new(&self.prompt)
                .h_full()
                .disabled(!editable)
                .when(error.is_some(), |editor| editor.border_color(danger))
                .into_any_element()
        };
        v_flex()
            .id("automation-prompt")
            .size_full()
            .gap_2()
            .px(px(INSET))
            .pt_3()
            .pb_2()
            .when(!messages.is_empty(), |tab| {
                tab.child(v_flex().gap_3().children(messages))
            })
            // What is wrong with the Prompt sits right above it, under the
            // summary, not below an editor that can be taller than the window.
            .children(error.map(|error| field_error(error, danger)))
            .child(div().flex_1().min_h_0().max_w(px(PROMPT_WIDTH)).child(body))
            .child(
                h_flex()
                    .gap_3()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(div().flex_none().child(lines))
                    .when(elsewhere, |foot| {
                        foot.child(div().min_w_0().truncate().child(OPEN_ELSEWHERE))
                    })
                    .child(div().flex_1())
                    .child(self.mode_switch(cx))
                    .child(
                        Button::new("open-prompt-in-editor")
                            .dense()
                            .ghost()
                            .icon(Lucide::ExternalLink)
                            .label("Open in editor")
                            .tip("Edit in your Markdown app")
                            .disabled(!editable)
                            .on_click(move |_, _, cx| {
                                open.update(cx, AutomationModel::open_prompt_in_editor);
                            }),
                    ),
            )
            .into_any_element()
    }

    /// The prompt formatted, at the reading size, in a framed box as tall
    /// as the tab whose text scrolls inside it. It has the keyboard on the
    /// tab: Enter or typing edits at the end, and a click edits about where
    /// it was.
    fn reading(&self, cx: &Context<'_, Self>) -> AnyElement {
        let text = self.model.read(cx).draft().prompt.clone();
        let bounds = self.reading_bounds.clone();
        // The frame stays put and the scroller sits in it: the scrollbar
        // wrapper scrolls its element's own border with the text.
        div()
            .id("automation-prompt-reading")
            .debug_selector(|| "automation-prompt-reading".to_owned())
            .track_focus(&self.reading_focus)
            .size_full()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .cursor_text()
            .on_key_down(cx.listener(Self::key_in_reading))
            .on_click(cx.listener(Self::click_in_reading))
            .child(
                div()
                    .id("automation-prompt-scroll")
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .relative()
                            .px_4()
                            .py_3()
                            .text_reading()
                            .child(
                                canvas(move |drawn, _, _| bounds.set(drawn), |_, (), _, _| {})
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full(),
                            )
                            .child(
                                TextView::markdown("automation-prompt-text", text)
                                    // Headings stay small: the screen's own
                                    // header is the biggest text on it.
                                    .style(
                                        TextViewStyle::default()
                                            .paragraph_gap(rems(0.5))
                                            .heading_font_size(|level, base| match level {
                                                1 | 2 => base + px(1.),
                                                _ => base,
                                            }),
                                    )
                                    .markdown_extensions(markdown::pane_tables()),
                            ),
                    ),
            )
            .into_any_element()
    }

    /// Read while the editor shows, Edit while the reading does.
    fn mode_switch(&self, cx: &Context<'_, Self>) -> Button {
        let (icon, label, tooltip) = if self.reading {
            (Lucide::Pencil, "Edit", "Edit its Markdown")
        } else {
            (Lucide::BookOpen, "Read", "Read it formatted")
        };
        Button::new("prompt-mode")
            .dense()
            .ghost()
            .icon(icon)
            .label(label)
            .tip(tooltip)
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                if this.reading {
                    this.edit_prompt(None, None, window, cx);
                } else {
                    this.read_prompt(window, cx);
                }
            }))
    }

    /// Enter or a typed character in the reading edits at the end, the
    /// character typed there. Keys with Ctrl or ⌘ stay the screen's.
    fn key_in_reading(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let keystroke = &event.keystroke;
        let modifiers = keystroke.modifiers;
        if modifiers.control || modifiers.platform || modifiers.function {
            return;
        }
        let typed = keystroke
            .key_char
            .clone()
            .or_else(|| match keystroke.key.as_str() {
                "space" => Some(" ".to_owned()),
                key if key.chars().count() == 1 => Some(key.to_owned()),
                _ => None,
            });
        if keystroke.key == "enter" || typed.is_some() {
            cx.stop_propagation();
            let typed = typed.filter(|_| keystroke.key != "enter");
            self.edit_prompt(None, typed.as_deref(), window, cx);
        }
    }

    /// A click on the reading edits at the end of the line about as far
    /// down the prompt as the click was down the text.
    fn click_in_reading(
        &mut self,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let bounds = self.reading_bounds.get();
        let height = f32::from(bounds.size.height);
        let share = (height > 0.).then(|| f32::from(event.position().y - bounds.origin.y) / height);
        self.edit_prompt(share.or(Some(1.)), None, window, cx);
    }

    /// Turns the tab to the editor with the keyboard in it, the cursor at
    /// `share` of the way down the prompt (the end for `None`), and types
    /// `typed` there.
    pub(crate) fn edit_prompt(
        &mut self,
        share: Option<f32>,
        typed: Option<&str>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.reading = false;
        let text = self.prompt.read(cx).value().to_string();
        let (line, character) = edit_point(&text, share);
        let typed = typed.filter(|_| self.model.read(cx).is_editable());
        self.prompt.update(cx, |editor, cx| {
            editor.set_cursor_position(Position::new(line, character), window, cx);
            if let Some(typed) = typed {
                editor.insert(typed.to_owned(), window, cx);
            }
        });
        // `insert` types without telling the field's followers.
        if typed.is_some() {
            let prompt = self.prompt.read(cx).value().to_string();
            self.model.update(cx, |model, cx| {
                model.edit(|draft| draft.prompt = prompt, cx);
            });
        }
        cx.notify();
    }

    /// Turns the tab to the prompt formatted, the keyboard on it.
    fn read_prompt(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.reading = true;
        window.focus(&self.reading_focus, cx);
        cx.notify();
    }
}
