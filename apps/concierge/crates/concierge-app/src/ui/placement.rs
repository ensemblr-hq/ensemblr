//! The dialogs that move things between Accounts (ADR 0097): signing this
//! Machine out of an Account, which says what leaves the Machine, warns when
//! the Sync server then deletes the Account, and offers to move everything
//! elsewhere first; and moving one Project, Task, Automation or Skill. A
//! refusal retitles the dialog and shows in it, which stays open to try
//! another place.

use concierge_client::{AccountEntry, AccountThing};
use concierge_core::AccountChoice;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Task, Window, div,
};
use gpui_component::button::ButtonVariant;
use gpui_component::checkbox::Checkbox;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use crate::model::placement::{
    Accounts, MovedKind, move_failed, move_line, move_question, sign_out_failed, sign_out_question,
};
use crate::state::account::AccountModel;
use crate::state::app::AppState;
use crate::state::placement::{MoveModel, SignOutModel};
use crate::ui::settings::choices::{Pick, picker};
use crate::ui::settings::parts::alert;
use crate::words::{tr, tr_with};

/// Asks before signing this Machine out of `entry`'s Account.
pub(crate) fn open_sign_out(
    app: Entity<AppState>,
    accounts: Entity<AccountModel>,
    entry: &AccountEntry,
    window: &mut Window,
    cx: &mut App,
) {
    let asked: SharedString = sign_out_question(&entry.email).into();
    let failed: SharedString = sign_out_failed(&entry.email).into();
    let model = cx.new(|cx| SignOutModel::new(app, accounts, entry, cx));
    let view = cx.new(|cx| SignOutDialog {
        _follows: cx.observe(&model, |_, _, cx| cx.notify()),
        model,
        asked,
        failed,
    });
    dialog::open_view(Size::Medium, &view, window, cx);
}

/// Asks where to move `thing`, called `name`, a `kind` that lives in `from`,
/// and returns the dialog's model.
pub(crate) fn open_move(
    app: Entity<AppState>,
    thing: AccountThing,
    kind: MovedKind,
    name: &str,
    from: AccountChoice,
    window: &mut Window,
    cx: &mut App,
) -> Entity<MoveModel> {
    let asked: SharedString = move_question(name).into();
    let failed: SharedString = move_failed(name).into();
    let model = cx.new(|cx| MoveModel::new(app.clone(), thing, kind, from, cx));
    let view = cx.new(|cx| MoveDialog {
        _follows: cx.observe(&model, |_, _, cx| cx.notify()),
        app,
        model: model.clone(),
        asked,
        failed,
    });
    dialog::open_view(Size::Medium, &view, window, cx);
    model
}

/// `targets` as a picker's items, `current` checked.
fn picks(accounts: &Accounts, targets: &[AccountChoice], current: AccountChoice) -> Vec<Pick> {
    targets
        .iter()
        .map(|&choice| Pick {
            label: accounts.name(choice).into(),
            detail: accounts.detail(choice).into(),
            checked: choice == current,
        })
        .collect()
}

/// The sign-out dialog.
struct SignOutDialog {
    model: Entity<SignOutModel>,
    /// The title as it asks, and once it was refused.
    asked: SharedString,
    failed: SharedString,
    _follows: Subscription,
}

impl SignOutDialog {
    /// "Move them first to [place]", when there is something to move and
    /// somewhere to move it.
    fn move_choice(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        if model.leaving().is_none_or(|leaving| leaving.is_empty()) {
            return None;
        }
        let targets = model.targets(cx);
        let accounts = model_accounts(&self.model, cx);
        let (target, busy) = (model.target(), model.is_running());
        let toggle = self.model.clone();
        let choose = self.model.clone();
        let chosen = targets.clone();
        Some(
            h_flex()
                .flex_wrap()
                .gap_x_2()
                .gap_y_1()
                .child(
                    Checkbox::new("sign-out-move-first")
                        .checked(model.move_first())
                        .disabled(busy)
                        .label(tr("composer-placement-move-first"))
                        .on_click(move |checked: &bool, _, cx| {
                            let checked = *checked;
                            toggle.update(cx, |model, cx| model.set_move_first(checked, cx));
                        }),
                )
                .child(picker(
                    "sign-out-target",
                    accounts.name(target),
                    busy || !model.move_first(),
                    picks(&accounts, &targets, target),
                    move |index, _, cx| {
                        if let Some(&target) = chosen.get(index) {
                            choose.update(cx, |model, cx| model.set_target(target, cx));
                        }
                    },
                ))
                .into_any_element(),
        )
    }
}

impl Dialog for SignOutDialog {
    fn title(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let refused = self.model.read(cx).refusal().is_some();
        Some(if refused { &self.failed } else { &self.asked }.clone())
    }

    /// What it does, and how far the moves got while they run.
    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let model = self.model.read(cx);
        let label = match model.progress() {
            Some((moved, of)) => tr_with(
                "composer-placement-signing-progress",
                &[("done", (moved + 1).min(of).into()), ("total", of.into())],
            ),
            None if model.is_running() => tr("composer-placement-signing-out").to_owned(),
            None if model.is_known_last() => tr("composer-placement-sign-out-delete").to_owned(),
            None => tr("composer-placement-sign-out").to_owned(),
        };
        Some(label.into())
    }

    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        self.model.read(cx).leaving().is_some()
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let signed_out = self.model.update(cx, SignOutModel::confirm);
        cx.spawn(async move |_, _| Ok(signed_out.await))
    }
}

/// The Machine's Accounts, from the app `model` belongs to.
fn model_accounts(model: &Entity<SignOutModel>, cx: &App) -> Accounts {
    model.read(cx).app_accounts(cx)
}

impl Render for SignOutDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let leaving = model
            .leaving_line()
            .unwrap_or_else(|| tr("composer-placement-counting").to_owned());
        let last = model
            .last_line()
            .map(|line| alert(IconName::TriangleAlert, cx.theme().danger, line, cx));
        let refusal = model.refusal().map(|refusal| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                refusal.to_owned(),
                cx,
            )
        });
        v_flex()
            .gap_3()
            .text_body()
            .child(div().text_color(cx.theme().foreground).child(leaving))
            .children(last)
            .children(self.move_choice(cx))
            .children(refusal)
    }
}

/// The move dialog.
struct MoveDialog {
    app: Entity<AppState>,
    model: Entity<MoveModel>,
    /// The title as it asks, and once it was refused.
    asked: SharedString,
    failed: SharedString,
    _follows: Subscription,
}

impl Render for MoveDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let accounts = self.app.read(cx).accounts().clone();
        let model = self.model.read(cx);
        let (target, busy) = (model.target(), model.is_running());
        let targets = model.targets(cx);
        let said = move_line(model.kind(), accounts.host(model.from()));
        let choose = self.model.clone();
        let chosen = targets.clone();
        let place = h_flex()
            .flex_wrap()
            .items_center()
            .gap_x_2()
            .gap_y_1()
            .child(
                div()
                    .text_color(cx.theme().foreground)
                    .child(tr("composer-placement-move-to")),
            )
            .child(picker(
                "move-target",
                accounts.name(target),
                busy,
                picks(&accounts, &targets, target),
                move |index, _, cx| {
                    if let Some(&target) = chosen.get(index) {
                        choose.update(cx, |model, cx| model.set_target(target, cx));
                    }
                },
            ));
        let refusal = model.refusal().map(|refusal| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                refusal.to_owned(),
                cx,
            )
        });
        v_flex()
            .gap_3()
            .text_body()
            .child(place)
            .children(
                (!said.is_empty()).then(|| div().text_color(cx.theme().foreground).child(said)),
            )
            .children(refusal)
    }
}

impl Dialog for MoveDialog {
    fn title(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let refused = self.model.read(cx).refusal().is_some();
        Some(if refused { &self.failed } else { &self.asked }.clone())
    }

    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let model = self.model.read(cx);
        let label = match (model.is_running(), model.refusal().is_some()) {
            (true, _) => tr("composer-placement-moving"),
            (false, true) => tr("composer-placement-move-retry"),
            (false, false) => tr("composer-placement-move"),
        };
        Some(label.into())
    }

    /// Refused, Move gives up the accent to the reason above it; it stays
    /// pressable, for once the user has dealt with that.
    fn variant(&self, cx: &Context<'_, Self>) -> ButtonVariant {
        if self.model.read(cx).refusal().is_some() {
            ButtonVariant::Secondary
        } else {
            ButtonVariant::Primary
        }
    }

    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let moved = self.model.update(cx, MoveModel::confirm);
        cx.spawn(async move |_, _| Ok(moved.await))
    }
}
