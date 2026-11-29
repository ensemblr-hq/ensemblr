//! The editor for a Concierge Skill: the whole `SKILL.md` in the code
//! editor, highlighted as Markdown, with Save and Cancel under it and the
//! daemon's words when it refuses the text.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, Entity, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::input::{Editor, EditorState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use crate::model::skills::editor_title;
use crate::state::skills::{Editing, Phase, SkillsModel};
use crate::ui::settings::choices::{Pick, picker};
use crate::ui::settings::parts::{alert, note};
use crate::words::msg;
use ensemblr_lang::Msg;

/// How tall the editor's box is. The pane scrolls, so the box needs a
/// height of its own.
const EDITOR_HEIGHT: f32 = 340.;

/// What the editor says under its title.
const LINE: Msg = msg("settings-skills-editor-line");

/// Where a new Skill goes, once the Machine has an Account to choose: a
/// Skill that exists moves from its row instead.
fn account_row(
    editing: &Editing,
    model: &Entity<SkillsModel>,
    cx: &gpui::App,
) -> Option<AnyElement> {
    let state = model.read(cx);
    let accounts = state.accounts(cx);
    if editing.previous.is_some() || !accounts.offers_choice() {
        return None;
    }
    let current = state.account(cx);
    let choices = accounts.choices();
    let picks = choices
        .iter()
        .map(|&choice| Pick {
            label: accounts.name(choice).into(),
            detail: accounts.detail(choice).into(),
            checked: choice == current,
        })
        .collect();
    let chooser = model.clone();
    Some(
        h_flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .text_body()
            .child(msg("settings-skills-account"))
            .child(picker(
                "skill-account",
                accounts.name(current),
                editing.phase != Phase::Ready,
                picks,
                move |index, _, cx| {
                    if let Some(&choice) = choices.get(index) {
                        chooser.update(cx, |model, cx| model.set_account(choice, cx));
                    }
                },
            ))
            .into_any_element(),
    )
}

/// The editor card for `editing`, over `state`, which `model` saves.
pub(super) fn editor_card(
    editing: &Editing,
    state: &Entity<EditorState>,
    model: &Entity<SkillsModel>,
    cx: &gpui::App,
) -> AnyElement {
    let theme = cx.theme();
    let (reading, saving) = (
        editing.phase == Phase::Reading,
        editing.phase == Phase::Saving,
    );
    let body: AnyElement = if reading {
        h_flex()
            .h(px(EDITOR_HEIGHT))
            .justify_center()
            .child(ensemblr_ui::status_mark::spinner(
                14.,
                cx.theme().muted_foreground,
            ))
            .into_any_element()
    } else {
        div()
            .id("skill-editor")
            .h(px(EDITOR_HEIGHT))
            // Esc goes back from Settings and takes the box with it; here it
            // leaves the text alone.
            .on_key_down(|event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                }
            })
            .debug_selector(|| "skill-editor".to_owned())
            .child(Editor::new(state).h_full().disabled(saving))
            .into_any_element()
    };
    let (save_state, save_model, cancel_model) = (state.clone(), model.clone(), model.clone());
    v_flex()
        .id("skill-editor-card")
        .gap_3()
        .p_4()
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted.opacity(0.3))
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(editor_title(editing.previous.as_deref())),
                )
                .child(note(LINE, cx)),
        )
        .children(account_row(editing, model, cx))
        .child(body)
        .children(
            editing
                .error
                .clone()
                .map(|error| alert(IconName::CircleAlert, theme.danger, error, cx)),
        )
        .child(
            h_flex()
                .gap_2()
                .child(
                    Button::new("save-skill")
                        .dense()
                        .primary_action(!(reading || saving), cx)
                        .label(msg("settings-skills-save"))
                        .loading(saving)
                        .on_click(move |_, _, cx| {
                            let text = save_state.read(cx).value().to_string();
                            save_model.update(cx, |model, cx| model.save(text, cx));
                        }),
                )
                .child(
                    Button::new("cancel-skill")
                        .dense()
                        .outline()
                        .label(msg("settings-skills-cancel"))
                        .disabled(saving)
                        .on_click(move |_, _, cx| {
                            cancel_model.update(cx, SkillsModel::cancel_edit);
                        }),
                ),
        )
        .into_any_element()
}
