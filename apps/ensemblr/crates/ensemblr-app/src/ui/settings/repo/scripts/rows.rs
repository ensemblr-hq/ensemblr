//! The Scripts pane's rows that write one key of `[scripts]`: the run
//! mode, Run after setup, each run script, and the default one.

use ensemblr_client::settings::{RepoKey, RepoSettingsView};
use ensemblr_core::layers::Provenance;
use ensemblr_core::settings::{RunIcon, RunMode, RunScript};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    AnyElement, Context, ElementId, Entity, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{Disableable as _, IconName, h_flex};

use super::super::{field, row_state, switch_picker};
use super::{COMMAND_WIDTH, ScriptsPane, problem};
use crate::model::settings::repo::{built_in, icon_name, row, with_default, with_icon, without};
use crate::strings::repo_settings as words;
use crate::ui::settings::row::{RowState, setting_row};

/// How wide an icon picker's place is, so every row's command lines up.
const ICON_WIDTH: f32 = 150.;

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
    let writer = cx.entity();
    let icons = picker(
        icon_id(index),
        words::icon(&icon_name(script.icon)),
        off,
        RunIcon::ALL
            .iter()
            .map(|icon| Pick {
                label: words::icon(&icon_name(*icon)).into(),
                detail: SharedString::default(),
                checked: *icon == script.icon,
            })
            .collect(),
        move |chosen, _, cx| {
            writer.update(cx, |this, cx| {
                let next = this.scripts(cx).and_then(|scripts| {
                    RunIcon::ALL
                        .get(chosen)
                        .and_then(|icon| with_icon(&scripts, index, *icon))
                });
                this.write(next, cx);
            });
        },
    );
    let remover = cx.entity();
    let remove = Button::new(ElementId::Name(format!("scripts-remove-{index}").into()))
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
    // The control takes the row's width, so each script's × sits at the
    // row's end, in line with the pickers above, not after the icon's slot.
    let control = h_flex()
        .flex_grow(1.)
        .gap_2()
        .flex_wrap()
        .child(field(
            Input::new(command).dense().disabled(off),
            COMMAND_WIDTH,
        ))
        .child(h_flex().w(gpui::px(ICON_WIDTH)).flex_none().child(icons))
        .child(div().flex_1())
        .child(remove)
        .into_any_element();
    let line = words::run_script_line(
        &icon_name(script.icon),
        script.default,
        script.available_in.as_deref(),
    );
    let state = RowState {
        problem: problem(view, &format!("$.scripts.run.{}", script.name)),
        ..RowState::default()
    };
    setting_row(script.name.clone(), Some(line.into()), control, &state, cx)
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

/// An icon picker's element id.
// shortcut: scripts past the eighth share one menu id, so their icon menus
// clash; give `picker` an `ElementId` when a project commits more.
fn icon_id(index: usize) -> &'static str {
    const IDS: [&str; 8] = [
        "scripts-icon-0",
        "scripts-icon-1",
        "scripts-icon-2",
        "scripts-icon-3",
        "scripts-icon-4",
        "scripts-icon-5",
        "scripts-icon-6",
        "scripts-icon-7",
    ];
    IDS.get(index).copied().unwrap_or("scripts-icon-more")
}
