//! The Task header's Collaborators (ADR 0066): a button that opens a panel.
//! The Account that started the Task invites people on its Sync server by
//! email address there and removes them again; a Collaborator sees who
//! started the Task and who else is in it. A Task in a Project can't be
//! shared, so its button is off and says why.

use concierge_client::{Collaborator, Sharing, TaskInfo};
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

use crate::model::sharing::{IN_A_PROJECT, removed_line, started_by_line};
use crate::state::task::TaskModel;
use crate::ui::main_window::confirm::{Question, confirm};

/// How wide the panel is.
const PANEL_WIDTH: f32 = 320.;

/// What the invite field shows while it is empty.
pub(crate) const INVITE_PLACEHOLDER: &str = "name@example.com";

/// What the panel says to the Account that started the Task.
const OWNER_NOTE: &str = "Invite people on your Sync server. Each of their messages runs on their own Machine, with their own install of Claude Code, Codex or Pi and its sign-in.";

/// What the panel says where the Collaborators would be, with none yet.
const NO_COLLABORATORS: &str = "Nobody else is in this Task yet.";

/// What the question before removing a Collaborator says follows.
const REMOVE_NOTE: &str =
    "The Task stops reaching their Machines. What they already received stays there.";

/// The button and its panel for the Task `info`. `open` is whether the panel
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
        .small()
        .ghost()
        .icon(Lucide::User);
    if info.project.is_some() {
        return div()
            .debug_selector(|| "collaborators-off".to_owned())
            .child(glyph.disabled(true).tooltip(IN_A_PROJECT))
            .into_any_element();
    }
    let (count, tooltip) = match &sharing.owner {
        Some(owner) => (0, started_by_line(owner)),
        None => (sharing.collaborators.len(), "Collaborators".to_owned()),
    };
    let (model, invite) = (model.clone(), invite.clone());
    let popover = Popover::new("task-collaborators")
        .anchor(Anchor::TopRight)
        .open(open)
        .on_open_change(on_open_change)
        .trigger(
            glyph
                .when(count > 0, |button| button.label(count.to_string()))
                .tooltip(tooltip),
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
    let heading = |text: &'static str| {
        div()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().foreground)
            .child(text)
    };
    let owner = sharing.is_owner();
    v_flex()
        .debug_selector(|| "collaborators-panel".to_owned())
        .w(px(PANEL_WIDTH))
        .gap_2p5()
        .child(heading("Collaborators"))
        .when_some(sharing.owner.as_deref(), |panel, owner| {
            panel.child(
                div()
                    .debug_selector(|| "collaborators-started-by".to_owned())
                    .text_xs()
                    .text_color(muted)
                    .child(started_by_line(owner)),
            )
        })
        .when(sharing.removed, |panel| {
            panel.child(
                div()
                    .debug_selector(|| "collaborators-removed".to_owned())
                    .text_xs()
                    .text_color(cx.theme().danger)
                    .child(removed_line(
                        sharing.owner.as_deref().unwrap_or("The owner"),
                    )),
            )
        })
        .when(owner, |panel| {
            panel
                .child(div().text_xs().text_color(muted).child(OWNER_NOTE))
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
        .gap_1p5()
        .child(
            h_flex()
                .gap_1p5()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(invite).small().disabled(inviting)),
                )
                .child(
                    Button::new("collaborators-invite-button")
                        .small()
                        .outline()
                        .label("Invite")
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
                .text_xs()
                .text_color(cx.theme().danger)
                .child(SharedString::from(error.to_owned()))
        }))
        .into_any_element()
}

/// The people in the Task, each with a Remove button for the starter.
fn people(model: &Entity<TaskModel>, sharing: &Sharing, owner: bool, cx: &App) -> AnyElement {
    if sharing.collaborators.is_empty() {
        return div()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(NO_COLLABORATORS)
            .into_any_element();
    }
    v_flex()
        .gap_1()
        .children(
            sharing
                .collaborators
                .iter()
                .enumerate()
                .map(|(index, collaborator)| person(model, index, collaborator, owner, cx)),
        )
        .into_any_element()
}

fn person(
    model: &Entity<TaskModel>,
    index: usize,
    collaborator: &Collaborator,
    owner: bool,
    cx: &App,
) -> AnyElement {
    let (model, account, email) = (
        model.clone(),
        collaborator.account,
        collaborator.email.clone(),
    );
    let removing = model.read(cx).is_inviting();
    h_flex()
        .debug_selector(move || format!("collaborator-{index}"))
        .justify_between()
        .gap_2()
        .text_sm()
        .child(div().min_w_0().truncate().child(collaborator.email.clone()))
        .when(owner, |row| {
            row.child(
                Button::new(("collaborator-remove", index))
                    .debug_selector(move || format!("collaborator-remove-{index}"))
                    .xsmall()
                    .ghost()
                    .label("Remove")
                    .disabled(removing)
                    .on_click(move |_, window, cx| {
                        let model = model.clone();
                        confirm(
                            Question {
                                title: format!("Remove {email}?").into(),
                                description: REMOVE_NOTE.into(),
                                ok: "Remove",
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
                    }),
            )
        })
        .into_any_element()
}
