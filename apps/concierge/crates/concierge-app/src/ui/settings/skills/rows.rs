//! The rows of the Skills pane: a Concierge Skill with its switch, Edit and
//! Delete…, and each Harness's own skills, folded under its name and
//! read-only.

use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::Path;

use concierge_client::{AccountThing, ConciergeSkill, HarnessSkill, HarnessSkills};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::switch::Switch;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::confirm::confirm_delete;
use crate::model::picker::mark;
use crate::model::placement::MovedKind;
use crate::model::skills::{NO_OWN, counted, location};
use crate::state::skills::SkillsModel;
use crate::ui::keyboard::Reach as _;
use crate::ui::placement::open_move;
use crate::ui::settings::parts::{group, note, note_with_code};
use crate::words::{msg, tr_with};

/// How many lines of its description a skill's row shows.
const DESCRIPTION_LINES: usize = 2;

/// One Concierge Skill: its name and when to use it, then the switch that
/// gives it to new Tasks, Edit and Delete…. While the editor is open the
/// Edit button waits, so a click can't throw away what is typed in it.
#[expect(
    clippy::too_many_lines,
    reason = "one row: its name, switch and buttons belong together"
)]
pub(super) fn concierge_row(
    skill: &ConciergeSkill,
    model: &Entity<SkillsModel>,
    cx: &App,
) -> AnyElement {
    let state = model.read(cx);
    let (on, deleting, editing) = (
        state.is_on(skill),
        state.is_deleting(&skill.name),
        state.editor().is_some(),
    );
    let theme = cx.theme();
    let (switch_model, edit_model, delete_model) = (model.clone(), model.clone(), model.clone());
    let (switched, edited, deleted) = (skill.name.clone(), skill.name.clone(), skill.name.clone());
    let row_name = skill.name.clone();
    let accounts = state.accounts(cx);
    let offers_move = accounts.offers_choice();
    let lives = offers_move.then(|| {
        note(
            tr_with(
                "settings-skills-in-account",
                &[("account", accounts.name(skill.account).clone().into())],
            ),
            cx,
        )
    });
    let (move_app, moved, from) = (state.app().clone(), skill.name.clone(), skill.account);
    let move_button = offers_move.then(|| {
        Button::new(SharedString::from(format!("move-skill-{}", skill.name)))
            .dense()
            .ghost()
            .icon(Lucide::ArrowRightLeft)
            .tip(msg("settings-skills-move"))
            .on_click(move |_, window, cx| {
                open_move(
                    move_app.clone(),
                    AccountThing::Skill {
                        id: moved.clone(),
                        from,
                    },
                    MovedKind::Skill,
                    &moved,
                    from,
                    window,
                    cx,
                );
            })
    });
    h_flex()
        .debug_selector(move || format!("skill-{row_name}"))
        .gap_3()
        .px_4()
        .py_3()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .truncate()
                        .when(!on, |name| name.text_color(theme.muted_foreground))
                        .child(skill.name.clone()),
                )
                .when(!skill.description.is_empty(), |words| {
                    words.child(
                        note(skill.description.clone(), cx)
                            .line_clamp(DESCRIPTION_LINES)
                            .text_ellipsis(),
                    )
                })
                .children(lives),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_1()
                .child(
                    Switch::new(SharedString::from(format!("skill-on-{}", skill.name)))
                        .checked(on)
                        .on_click(move |on, _, cx| {
                            switch_model
                                .update(cx, |model, cx| model.set_enabled(&switched, *on, cx));
                        }),
                )
                .child(
                    Button::new(SharedString::from(format!("edit-skill-{}", skill.name)))
                        .dense()
                        .ghost()
                        .icon(Lucide::Pencil)
                        .tip(msg("settings-skills-edit"))
                        .disabled(editing)
                        .on_click(move |_, _, cx| {
                            edit_model.update(cx, |model, cx| model.begin_edit(&edited, cx));
                        }),
                )
                .children(move_button)
                .child(
                    Button::new(SharedString::from(format!("delete-skill-{}", skill.name)))
                        .probe(format!("delete-skill-{}", skill.name))
                        .dense()
                        .ghost()
                        .icon(Lucide::Trash)
                        .tip(msg("settings-skills-delete"))
                        .disabled(deleting)
                        .on_click(move |_, window, cx| {
                            confirm_delete(deleted.clone(), delete_model.clone(), window, cx);
                        }),
                ),
        )
        .into_any_element()
}

/// One Harness's own skills: a header with its mark, its name and how many
/// it has, which opens them under it, where it looks for them, and each
/// skill's name and description. Nothing in it changes.
pub(super) fn harness_group(
    skills: &HarnessSkills,
    model: &Entity<SkillsModel>,
    home: Option<&Path>,
    cx: &App,
) -> AnyElement {
    let open = model.read(cx).is_open(skills.harness);
    let mut rows = vec![harness_header(skills, open, model, cx)];
    if open {
        rows.extend(location(&skills.directories, home).map(|text| {
            div()
                .px_4()
                .py_2()
                .child(note_with_code(&text, cx))
                .into_any_element()
        }));
        if skills.skills.is_empty() {
            rows.push(
                div()
                    .px_4()
                    .py_2()
                    .child(note(NO_OWN, cx))
                    .into_any_element(),
            );
        }
        rows.extend(skills.skills.iter().map(|skill| own_row(skill, home, cx)));
    }
    group(rows, cx).into_any_element()
}

/// The header of a Harness's group: a click opens or folds it.
fn harness_header(
    skills: &HarnessSkills,
    open: bool,
    model: &Entity<SkillsModel>,
    cx: &App,
) -> AnyElement {
    let (harness, model) = (skills.harness, model.clone());
    let theme = cx.theme();
    let chevron = if open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    h_flex()
        .id(SharedString::from(format!(
            "harness-skills-{}",
            harness.word()
        )))
        .reachable()
        .gap_2()
        .px_4()
        .py_3()
        .cursor_pointer()
        .hover(|style| style.bg(Fill::Quiet.color(cx)))
        .child(
            Icon::new(chevron)
                .xsmall()
                .text_color(theme.muted_foreground),
        )
        .child(mark(harness).icon().small())
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(harness.to_string()),
        )
        .child(note(counted(skills.skills.len()), cx))
        .on_click(move |_, _, cx| model.update(cx, |model, cx| model.toggle(harness, cx)))
        .into_any_element()
}

/// One skill a Harness keeps itself: its name and when to use it, with
/// where it lives as the tooltip.
fn own_row(skill: &HarnessSkill, home: Option<&Path>, cx: &App) -> AnyElement {
    let place = SharedString::from(crate::model::network::shown_path(&skill.path, home));
    let own_name = skill.name.clone();
    v_flex()
        .id(SharedString::from(format!(
            "own-skill-{}",
            skill.path.display()
        )))
        .debug_selector(move || format!("own-skill-{own_name}"))
        .gap_1()
        .px_4()
        .py_2()
        .tip(Tip::code(place.clone()))
        .child(div().text_body().truncate().child(skill.name.clone()))
        .children(
            skill
                .description
                .clone()
                .filter(|description| !description.is_empty())
                .map(|description| {
                    note(description, cx)
                        .line_clamp(DESCRIPTION_LINES)
                        .text_ellipsis()
                }),
        )
        .into_any_element()
}
