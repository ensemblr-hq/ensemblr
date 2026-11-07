//! The Scripts pane's rows that write one key of `[scripts]`: the run
//! mode, Run after setup, each run script, and the default one.

use ensemblr_client::settings::{RepoKey, RepoSettingsView};
use ensemblr_core::layers::Provenance;
use ensemblr_core::settings::{RunIcon, RunMode, RunScript};
use ensemblr_ui::menu::Menu;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{
    MENU_WIDTH, Pick, choice_extra, choice_with_icon, picker,
};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    Anchor, AnyElement, Context, ElementId, Entity, IntoElement as _, ParentElement as _,
    Styled as _, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::InputState;
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{Disableable as _, Icon, IconName, h_flex};

use super::super::{field, row_state, switch_picker};
use super::{COMMAND_WIDTH, ScriptsPane, problem};
use crate::model::settings::repo::{built_in, icon_name, row, with_default, with_icon, without};
use crate::strings::repo_settings as words;
use crate::ui::settings::row::{RowState, setting_row};

/// A script icon choice's glyph column before its name: a small icon and
/// its gap.
const ICON_LEAD: f32 = 14. + 8.;

/// The icon picker: square, a dense control's height, so every row's
/// command lines up.
const ICON_WIDTH: f32 = ensemblr_ui::parts::DENSE_CONTROL;

pub(super) fn run_mode(
    view: &RepoSettingsView,
    off: bool,
    cx: &Context<'_, ScriptsPane>,
) -> AnyElement {
    let chosen = view.scripts.run_mode.unwrap_or_default();
    let modes = [RunMode::Concurrent, RunMode::Nonconcurrent];
    let picks = modes
        .iter()
        .map(|mode| {
            let (label, detail) = words::run_mode(*mode);
            Pick {
                label: label.into(),
                detail: detail.into(),
                checked: *mode == chosen,
            }
        })
        .collect();
    let writer = cx.entity();
    let control = picker(
        "scripts-run-mode",
        words::run_mode(chosen).0,
        off,
        picks,
        move |index, _, cx| {
            writer.update(cx, |this, cx| {
                let Some(scripts) = this.scripts(cx) else {
                    return;
                };
                let mut next = scripts.clone();
                next.run_mode = modes.get(index).copied();
                this.write((next != scripts).then_some(next), cx);
            });
        },
    )
    .into_any_element();
    let mut state = row_state(&row(view, RepoKey::RunMode), false);
    state.problem = problem(view, "$.scripts.run_mode");
    setting_row(
        words::RUN_MODE.0,
        Some(words::RUN_MODE.1.into()),
        control,
        &state,
        cx,
    )
}

pub(super) fn auto_run(
    view: &RepoSettingsView,
    off: bool,
    cx: &Context<'_, ScriptsPane>,
) -> AnyElement {
    let shown = row(view, RepoKey::AutoRunAfterSetup);
    let fallback = shown
        .layers
        .iter()
        .find(|layer| layer.provenance != Provenance::Committed)
        .and_then(|layer| layer.value.as_bool())
        .or_else(|| built_in(RepoKey::AutoRunAfterSetup).and_then(|value| value.as_bool()));
    let writer = cx.entity();
    let control = switch_picker(
        "scripts-auto-run",
        fallback,
        view.scripts.auto_run_after_setup,
        true,
        off,
        move |chosen, _, cx| {
            writer.update(cx, |this, cx| {
                let Some(scripts) = this.scripts(cx) else {
                    return;
                };
                let mut next = scripts.clone();
                next.auto_run_after_setup = chosen;
                this.write((next != scripts).then_some(next), cx);
            });
        },
    );
    let mut state = row_state(&shown, false);
    state.problem = problem(view, "$.scripts.auto_run_after_setup");
    setting_row(
        words::AUTO_RUN.0,
        Some(words::AUTO_RUN.1.into()),
        control,
        &state,
        cx,
    )
}

pub(super) fn run_script(
    view: &RepoSettingsView,
    index: usize,
    script: &RunScript,
    command: &Entity<InputState>,
    off: bool,
    cx: &Context<'_, ScriptsPane>,
) -> AnyElement {
    let icons = icon_picker(index, script.icon, off, cx);
    let remover = cx.entity();
    let remove = Button::new(ElementId::Name(format!("scripts-remove-{index}").into()))
        .probe(format!("scripts-remove-{index}"))
        .ghost()
        .dense()
        .icon(IconName::Close)
        .tip(words::remove(&script.name))
        .disabled(off)
        .on_click({
            let name = script.name.clone();
            move |_, window, cx| {
                let remover = remover.clone();
                ensemblr_ui::dialog::confirm(
                    ensemblr_ui::dialog::Question {
                        title: words::remove_question(&name).into(),
                        description: words::REMOVE_SCRIPT_LINE.into(),
                        ok: words::REMOVE.into(),
                        variant: gpui_component::button::ButtonVariant::Danger,
                    },
                    move |cx| {
                        remover.update(cx, |this, cx| {
                            let next = this
                                .scripts(cx)
                                .and_then(|scripts| without(&scripts, index));
                            this.write(next, cx);
                        });
                    },
                    window,
                    cx,
                );
            }
        });
    let control = h_flex()
        .gap_2()
        .flex_wrap()
        .child(field(
            super::command_input(command, off, cx),
            COMMAND_WIDTH,
        ))
        .child(h_flex().w(px(ICON_WIDTH)).flex_none().child(icons))
        .child(remove)
        .into_any_element();
    let line = words::run_script_line(script.default, script.available_in.as_deref());
    let state = RowState {
        problem: problem(view, &format!("$.scripts.run.{}", script.name)),
        ..RowState::default()
    };
    setting_row(
        script.name.clone(),
        line.map(Into::into),
        control,
        &state,
        cx,
    )
}

pub(super) fn default_script(
    view: &RepoSettingsView,
    off: bool,
    cx: &Context<'_, ScriptsPane>,
) -> AnyElement {
    let current = view
        .scripts
        .default_script()
        .map(|script| script.name.clone());
    let picks = view
        .scripts
        .run
        .iter()
        .map(|script| Pick {
            label: script.name.clone().into(),
            detail: script.command.clone().into(),
            checked: Some(&script.name) == current.as_ref(),
        })
        .collect();
    let writer = cx.entity();
    let control = picker(
        "scripts-default",
        current.unwrap_or_else(|| words::NO_DEFAULT_SCRIPT.to_owned()),
        off,
        picks,
        move |index, _, cx| {
            writer.update(cx, |this, cx| {
                let next = this
                    .scripts(cx)
                    .and_then(|scripts| with_default(&scripts, index))
                    .filter(|next| Some(next) != this.scripts(cx).as_ref());
                this.write(next, cx);
            });
        },
    )
    .into_any_element();
    setting_row(
        words::DEFAULT_SCRIPT.0,
        Some(words::DEFAULT_SCRIPT.1.into()),
        control,
        &RowState::default(),
        cx,
    )
}

/// The glyph `icon` draws in the dock's Run tab.
fn glyph(icon: RunIcon) -> Icon {
    Icon::default().path(crate::ui::dock::run_icon(icon))
}

/// Run script `index`'s icon picker: the glyph alone on the button, its
/// name in the tooltip, and the glyph and name on every item, as the dock
/// will show it.
fn icon_picker(
    index: usize,
    current: RunIcon,
    off: bool,
    cx: &Context<'_, ScriptsPane>,
) -> AnyElement {
    let writer = cx.entity();
    let id = format!("scripts-icon-{index}");
    Button::new(ElementId::Name(id.clone().into()))
        .probe(id)
        .dense()
        .outline()
        .w(px(ICON_WIDTH))
        .icon(glyph(current))
        .tip(words::icon_tip(&icon_name(current)))
        .disabled(off)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            RunIcon::ALL
                .iter()
                .fold(Menu::new(), |rows, icon| {
                    let (icon, writer) = (*icon, writer.clone());
                    rows.tall_item(
                        choice_with_icon(
                            MENU_WIDTH,
                            Some(glyph(icon)),
                            words::icon(&icon_name(icon)),
                            "",
                            icon == current,
                            false,
                        )
                        .on_click(move |_, _, cx| {
                            writer.update(cx, |this, cx| {
                                let next = this
                                    .scripts(cx)
                                    .and_then(|scripts| with_icon(&scripts, index, icon));
                                this.write(next, cx);
                            });
                        }),
                        choice_extra(MENU_WIDTH, ICON_LEAD, ""),
                    )
                })
                .build(menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)), window, cx)
        })
        .into_any_element()
}
