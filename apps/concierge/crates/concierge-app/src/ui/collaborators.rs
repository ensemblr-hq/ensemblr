//! The Task header's Collaborators (ADR 0066): a button that opens a panel.
//! The Account that started the Task invites people on its Sync server by
//! email address there and removes them again; a Collaborator sees who
//! started the Task and who else is in it. Each person shows the
//! fingerprint of their Account's key, the starter's too, and a key that
//! changed since they joined is called out (ADR 0098). A Task in a Project
//! can't be shared, so its button is off and says why.

use concierge_client::{Sharing, TaskInfo};
use ensemblr_lang::Msg;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};

use crate::model::keys::{COMPARE_LINE, PersonRow, people as person_rows};
use crate::model::sharing::{IN_A_PROJECT, removed_line, started_by_line};
use crate::state::task::TaskModel;
use crate::ui::main_window::confirm::{Question, confirm};
use crate::words::{msg, tr, tr_with};

/// How wide the panel is.
const PANEL_WIDTH: f32 = 320.;

/// What the invite field shows while it is empty.
pub(crate) const INVITE_PLACEHOLDER: &str = "name@example.com";

/// What the panel says to the Account that started the Task.
const OWNER_NOTE: Msg = msg("sharing-owner-note");

/// What the panel says where the Collaborators would be, with none yet.
const NO_COLLABORATORS: Msg = msg("sharing-no-collaborators");

/// What the question before removing a Collaborator says follows.
const REMOVE_NOTE: Msg = msg("sharing-remove-note");

/// The header's icon and its panel for the Task `info`, with how many
/// Collaborators there are once there are any. `open` is whether the panel
/// shows; `on_open_change` hears the user open or close it.
pub(crate) fn collaborators_button(
    model: &Entity<TaskModel>,
    info: &TaskInfo,
    invite: &Entity<InputState>,
    open: bool,
    on_open_change: impl Fn(&bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let sharing = model.read(cx).sharing().clone();
    let glyph = Button::new("task-collaborators-button")
        .ghost()
        .icon(Lucide::Users);
    if info.project.is_some() {
        return div()
            .debug_selector(|| "collaborators-off".to_owned())
            .child(glyph.disabled(true).tip(IN_A_PROJECT))
            .into_any_element();
    }
    let (count, tooltip) = match &sharing.owner {
        Some(owner) => (0, started_by_line(owner)),
        None => (
            sharing.collaborators.len(),
            tr("sharing-collaborators").to_owned(),
        ),
    };
    let (model, invite) = (model.clone(), invite.clone());
    let popover = ensemblr_ui::chrome::overlay(Popover::new("task-collaborators"), cx)
        .anchor(Anchor::TopRight)
        .open(open)
        .on_open_change(on_open_change)
        .trigger(
            glyph
                .when(count > 0, |button| button.label(count.to_string()))
                .tip(tooltip),
        )
        .content(move |_, _, cx| panel(&model, &sharing, &invite, cx));
    div()
        .debug_selector(|| "collaborators-button".to_owned())
        .child(popover)
        .into_any_element()
}

/// The panel: who started the Task, the form that invites, and the people
/// in it.
fn panel(
    model: &Entity<TaskModel>,
    sharing: &Sharing,
    invite: &Entity<InputState>,
    cx: &App,
) -> Div {
    let muted = cx.theme().muted_foreground;
    let heading = |text: Msg| {
        div()
            .text_body()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().foreground)
            .child(text)
    };
    let owner = sharing.is_owner();
    // Once the keys are read the starter heads the list, so the line that
    // names them would say it twice.
    let starter_listed = !sharing.collaborators.is_empty()
        && person_rows(sharing, model.read(cx).collaborator_keys())
            .iter()
            .any(|row| row.starter);
    v_flex()
        .debug_selector(|| "collaborators-panel".to_owned())
        .w(px(PANEL_WIDTH))
        .gap_3()
        .child(heading(msg("sharing-collaborators")))
        .when_some(
            sharing.owner.as_deref().filter(|_| !starter_listed),
            |panel, owner| {
                panel.child(
                    div()
                        .debug_selector(|| "collaborators-started-by".to_owned())
                        .text_small()
                        .text_color(muted)
                        .child(started_by_line(owner)),
                )
            },
        )
        .when(sharing.removed, |panel| {
            panel.child(
                div()
                    .debug_selector(|| "collaborators-removed".to_owned())
                    .text_small()
                    .text_color(cx.theme().danger)
                    .child(removed_line(
                        sharing
                            .owner
                            .as_deref()
                            .unwrap_or_else(|| tr("sharing-the-owner")),
                    )),
            )
        })
        .when(owner, |panel| {
            panel
                .child(div().text_small().text_color(muted).child(OWNER_NOTE))
                .child(invite_form(model, invite, cx))
        })
        .child(people(model, sharing, owner, cx))
}

/// The address field with its Invite button, and why the last invitation
/// failed.
fn invite_form(model: &Entity<TaskModel>, invite: &Entity<InputState>, cx: &App) -> AnyElement {
    let inviting = model.read(cx).is_inviting();
    let empty = invite.read(cx).value().trim().is_empty();
    let (send_model, send_field) = (model.clone(), invite.clone());
    v_flex()
        .debug_selector(|| "collaborators-invite".to_owned())
        .gap_1()
        .child(
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(invite).dense().disabled(inviting)),
                )
                .child(
                    Button::new("collaborators-invite-button")
                        .dense()
                        .outline()
                        .label(tr("sharing-invite"))
                        .loading(inviting)
                        .disabled(inviting || empty)
                        .on_click(move |_, _, cx| {
                            let email = send_field.read(cx).value().to_string();
                            send_model.update(cx, |model, cx| model.invite(&email, cx));
                        }),
                ),
        )
        .children(model.read(cx).sharing_error().map(|error| {
            div()
                .debug_selector(|| "collaborators-error".to_owned())
                .text_small()
                .text_color(cx.theme().danger)
                .child(SharedString::from(error.to_owned()))
        }))
        .into_any_element()
}

/// The people in the Task, the starter first, each with their key's
/// fingerprint once it is read, and a Remove button on each Collaborator for
/// the starter.
fn people(model: &Entity<TaskModel>, sharing: &Sharing, owner: bool, cx: &App) -> AnyElement {
    if sharing.collaborators.is_empty() {
        return div()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(NO_COLLABORATORS)
            .into_any_element();
    }
    let rows = person_rows(sharing, model.read(cx).collaborator_keys());
    let fingerprints = rows.iter().any(|row| !row.fingerprint.is_empty());
    v_flex()
        .gap_3()
        .when(fingerprints, |list| {
            list.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(COMPARE_LINE),
            )
        })
        .children(
            rows.iter()
                .enumerate()
                .map(|(index, row)| person(model, index, row, owner && !row.starter, cx)),
        )
        .into_any_element()
}

/// One person: their address, "Started the Task" for the starter, their
/// fingerprint under it, and a warning when their key changed.
fn person(
    model: &Entity<TaskModel>,
    index: usize,
    person: &PersonRow,
    removable: bool,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let remove = removable.then(|| remove_button(model, index, person, cx));
    v_flex()
        .debug_selector(move || format!("collaborator-{index}"))
        .min_w_0()
        .gap_1()
        .text_body()
        // Remove on the address's line, so the fingerprint under it has
        // the panel's whole width and wraps the same for everyone.
        .child(
            h_flex()
                .min_w_0()
                .gap_2()
                .child(div().min_w_0().truncate().child(person.email.clone()))
                .when(person.starter, |line| {
                    line.child(
                        div()
                            .flex_none()
                            .text_small()
                            .text_color(theme.muted_foreground)
                            .child(tr("sharing-started-the-task")),
                    )
                })
                .child(div().flex_1())
                .children(remove),
        )
        .when(!person.fingerprint.is_empty(), |words| {
            words.child(
                h_flex()
                    .debug_selector(move || format!("collaborator-fingerprint-{index}"))
                    .flex_wrap()
                    .gap_x_1()
                    .font_family(theme.mono_font_family.clone())
                    .text_small()
                    .text_color(if person.warning.is_some() {
                        theme.warning
                    } else {
                        theme.muted_foreground
                    })
                    .children(person.fingerprint.iter().map(|group| {
                        div().flex_none().child(SharedString::from(group.clone()))
                    })),
            )
        })
        .when_some(person.warning, |words, warning| {
            words.child(
                h_flex()
                    .debug_selector(move || format!("collaborator-key-changed-{index}"))
                    .items_start()
                    .gap_1()
                    .text_small()
                    .text_color(theme.foreground)
                    .child(
                        div().pt_0p5().child(
                            gpui_component::Icon::new(gpui_component::IconName::TriangleAlert)
                                .xsmall()
                                .text_color(theme.warning),
                        ),
                    )
                    .child(div().flex_1().min_w_0().child(warning)),
            )
        })
        .into_any_element()
}

/// The button that asks before removing `person` from the Task.
fn remove_button(
    model: &Entity<TaskModel>,
    index: usize,
    person: &PersonRow,
    cx: &App,
) -> AnyElement {
    let (model, account, email) = (model.clone(), person.account, person.email.clone());
    let removing = model.read(cx).is_inviting();
    Button::new(("collaborator-remove", index))
        .probe(format!("collaborator-remove-{index}"))
        .debug_selector(move || format!("collaborator-remove-{index}"))
        .dense()
        .ghost()
        .label(tr("sharing-remove"))
        .disabled(removing)
        .on_click(move |_, window, cx| {
            let model = model.clone();
            confirm(
                Question {
                    title: tr_with("sharing-remove-title", &[("email", email.as_str().into())])
                        .into(),
                    description: REMOVE_NOTE.into(),
                    ok: tr("sharing-remove").into(),
                    variant: ButtonVariant::Danger,
                },
                move |cx| {
                    model.update(cx, |model, cx| {
                        model.remove_collaborator(account, cx);
                    });
                },
                window,
                cx,
            );
        })
        .into_any_element()
}
