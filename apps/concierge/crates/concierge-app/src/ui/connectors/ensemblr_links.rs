//! The Ensemblr Projects picker: one checkbox per Ensemblr Project, the
//! owner's links checked, a Task's Project's links checked and locked, a
//! link this computer's Ensemblr lacks marked so, and under them why no new
//! one can be picked while Ensemblr isn't running. The Project screen shows
//! it in a group of its own; a Task's Connectors panel under the Ensemblr
//! Bridge's row.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, px,
};
use gpui_component::button::Button;
use gpui_component::checkbox::Checkbox;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use crate::model::connectors::ensemblr::links::{
    FROM_PROJECT, FROM_PROJECT_NOTE, LOADING, LinkRow, NO_PROJECTS, NOT_HERE, TRY_AGAIN,
};
use crate::state::ensemblr_links::{EnsemblrLinksModel, Listing, Owner};
use crate::ui::settings::parts::{alert, group, note};

/// Where the picker shows, which sets how its rows are framed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Frame {
    /// In a group of its own, as a Settings section's rows.
    Group,
    /// Bare, under the Ensemblr Bridge's row in a Task's panel.
    Bare,
}

/// The picker for `model`'s owner, or `None` while the app shows no part
/// of the Bridge.
pub(crate) fn link_picker(
    model: &Entity<EnsemblrLinksModel>,
    frame: Frame,
    cx: &App,
) -> Option<AnyElement> {
    let state = model.read(cx);
    if state.is_hidden(cx) {
        return None;
    }
    let locked = state.is_locked(cx);
    let rows: Vec<AnyElement> = state
        .rows(cx)
        .into_iter()
        .map(|row| link_row(model, &row, locked, frame, cx))
        .collect();
    let empty = rows.is_empty();
    let list = match frame {
        Frame::Group if !empty => Some(group(rows, cx).into_any_element()),
        Frame::Bare if !empty => Some(v_flex().children(rows).into_any_element()),
        Frame::Group | Frame::Bare => None,
    };
    let refusal = state.refusal().map(|refusal| {
        alert(
            IconName::CircleAlert,
            cx.theme().danger,
            refusal.to_owned(),
            cx,
        )
    });
    let status = match state.unavailable(cx) {
        Some(why) => Some(note(why, cx).into_any_element()),
        None => listing_line(model, state.listing(), empty, cx),
    };
    Some(
        v_flex()
            .gap_2()
            .children(refusal)
            .children(list)
            .children(status.map(|line| inset(line, frame)))
            .into_any_element(),
    )
}

/// What the picker says about this computer's Ensemblr Projects while
/// Ensemblr runs: that they are on their way, that there are none, or
/// that they couldn't be read, with Try again.
fn listing_line(
    model: &Entity<EnsemblrLinksModel>,
    listing: &Listing,
    empty: bool,
    cx: &App,
) -> Option<AnyElement> {
    match listing {
        Listing::Reading => Some(note(LOADING, cx).into_any_element()),
        Listing::Read if empty => Some(note(NO_PROJECTS, cx).into_any_element()),
        Listing::Failed(why) => {
            let model = model.downgrade();
            Some(
                h_flex()
                    .gap_3()
                    .child(note(why.clone(), cx).flex_1().min_w_0())
                    .child(
                        Button::new("ensemblr-projects-retry")
                            .dense()
                            .outline()
                            .label(TRY_AGAIN)
                            .on_click(move |_, _, cx| {
                                let _gone = model.update(cx, EnsemblrLinksModel::read_listed);
                            }),
                    )
                    .into_any_element(),
            )
        }
        Listing::Read | Listing::Unread => None,
    }
}

/// A line under the rows, its words under theirs.
fn inset(line: AnyElement, frame: Frame) -> AnyElement {
    let indent = match frame {
        Frame::Group => ensemblr_ui::space::CARD,
        Frame::Bare => 0.,
    };
    gpui::div().pl(px(indent)).child(line).into_any_element()
}

/// One Ensemblr Project's checkbox, and that this computer lacks it.
fn link_row(
    model: &Entity<EnsemblrLinksModel>,
    row: &LinkRow,
    locked: bool,
    frame: Frame,
    cx: &App,
) -> AnyElement {
    let owner = match model.read(cx).owner() {
        Owner::Project(project) => project.to_string(),
        Owner::Task(task) => task.to_string(),
    };
    let id = SharedString::from(format!("ensemblr-link-{owner}-{}", row.project.id));
    let toggled = model.downgrade();
    let project = row.project.clone();
    let checkbox = Checkbox::new(id.clone())
        .checked(row.checked)
        .label(row.project.name.clone())
        .disabled(locked || row.inherited)
        .on_click(move |checked: &bool, _, cx| {
            let _gone = toggled.update(cx, |model, cx| model.toggle(&project, *checked, cx));
        });
    let (pad_x, pad_y) = match frame {
        Frame::Group => (ensemblr_ui::space::CARD, ensemblr_ui::space::INLINE),
        Frame::Bare => (0., ensemblr_ui::space::TIGHT),
    };
    // A disabled checkbox takes no hover, so the line carries the tip.
    h_flex()
        .id(SharedString::from(format!("{id}-row")))
        .gap_2()
        .px(px(pad_x))
        .py(px(pad_y))
        .child(checkbox)
        .when(row.inherited, |line| {
            line.child(note(FROM_PROJECT_NOTE, cx)).tip(FROM_PROJECT)
        })
        .when(row.missing, |line| line.child(note(NOT_HERE, cx)))
        .into_any_element()
}
