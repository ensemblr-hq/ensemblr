//! The Account sheet (phase 16 §3), drawn in Concierge's Account pane's
//! parts (`ensemblr_ui::settings_parts`, ADR 0119): signed out, the server
//! and the address, then the mailed code, and an existing Account's
//! Recovery key; a new Account's Recovery key once; signed in, the Account,
//! this Machine and every Machine of both apps, and Sign out. The Settings
//! nav opens it from its own row.

use ensemblr_client::{AccountView, MachineApp};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, fact, group, note, row, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, WindowExt as _, h_flex, v_flex,
};

use crate::state::app::AppState;
use crate::state::sync::account::{AccountSheet, Field, Step};
use crate::strings::sync as words;
use crate::ui::field_fault;
use crate::ui::setup::{PillTone, pill};

/// Opens the Account sheet.
pub(crate) fn open_account(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    show_account(app, window, cx);
}

/// Opens it and answers its view, for the scenes to set up.
pub(crate) fn show_account(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<AccountSheet> {
    let sheet = cx.new(|cx| AccountSheet::new(app.clone(), window, cx));
    let shown = sheet.clone();
    // A form with its × but while the recovery key shows, when it must stay
    // open, and while it asks about signing out, when Cancel answers.
    ensemblr_ui::dialog::open_with(
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, cx| {
            let locked = shown.read(cx).must_stay_open();
            let asking = shown.read(cx).signing_out();
            // Asking about signing out, the sheet is that question alone.
            let title = if asking {
                words::SIGN_OUT_TITLE
            } else {
                words::ACCOUNT_TITLE
            };
            let dialog = dialog
            // Esc and the backdrop can't close it while the key shows; Enter
            // still says it was kept. Asking about signing out, Esc goes
            // back to the Account.
            .on_cancel({
                let sheet = shown.clone();
                move |_, _, cx| {
                    if sheet.read(cx).signing_out() {
                        sheet.update(cx, AccountSheet::keep_signed_in);
                        return false;
                    }
                    !locked
                }
            })
            .overlay_closable(!locked)
            .on_ok({
                let sheet = shown.clone();
                move |_, _, cx| {
                    sheet.update(cx, AccountSheet::primary);
                    false
                }
            })
            .child(shown.clone());
            let kind = if locked || asking {
                ensemblr_ui::dialog::Kind::Confirm
            } else {
                ensemblr_ui::dialog::Kind::Form
            };
            (title.into(), kind, dialog)
        },
    );
    // The first field takes the keyboard, so Enter reaches the sheet. The dialog takes the keyboard as it opens, and the button that opened it
    // may take it back as its click ends: the field takes it once both are done.
    let first = sheet.read(cx).server.clone();
    window.defer(cx, move |window, cx| {
        first.update(cx, |field, cx| field.focus(window, cx));
    });
    sheet
}

/// The Settings nav's row that opens the sheet, in the You group.
pub(crate) fn nav_row(app: &Entity<AppState>, cx: &App) -> AnyElement {
    let app = app.clone();
    ensemblr_ui::settings_parts::nav::item(
        "settings-nav-account",
        Icon::new(IconName::CircleUser),
        words::NAV_ACCOUNT,
        false,
        true,
        cx,
    )
    .on_click(move |_, window, cx| open_account(&app, window, cx))
    .into_any_element()
}

/// A field, as wide as the sheet under its label, outlined when it is
/// at `fault`.
fn field(state: &Entity<InputState>, busy: bool, fault: bool, cx: &App) -> AnyElement {
    field_fault::field(Input::new(state).dense().disabled(busy), fault, cx)
}

/// The sheet's fields, on the dialog itself: the dialog is the card, so
/// they sit on it with no second border inside, as Add identity's do. A
/// row keeps a card's inset; here it starts at the sheet's edge, under
/// the line above it.
fn fields(rows: Vec<AnyElement>) -> AnyElement {
    v_flex()
        .mx(px(-ensemblr_ui::space::CARD))
        .children(rows)
        .into_any_element()
}

/// The sheet's foot: `leading` at the left, then the rest at the right.
fn foot(leading: Option<Button>, trailing: Vec<Button>) -> AnyElement {
    h_flex()
        .w_full()
        .pt_1()
        .gap_2()
        .children(leading)
        .child(div().flex_1())
        .children(trailing)
        .into_any_element()
}

/// Closes the dialog.
fn close(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .dense()
        .label(label)
        .on_click(|_, window, cx| window.close_dialog(cx))
}

impl AccountSheet {
    /// Signed out: the server and the address.
    fn start_step(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let send = Button::new("sync-send-code")
            .primary_action(!self.busy, cx)
            .dense()
            .label(words::SEND_CODE)
            .loading(self.busy)
            .on_click(cx.listener(|this, _, _, cx| this.send_code(cx)));
        vec![
            note(words::SIGN_IN_LINE, cx).text_body().into_any_element(),
            fields(vec![
                row(
                    words::SERVER,
                    None,
                    field(&self.server, self.busy, false, cx),
                    None,
                    cx,
                ),
                row(
                    words::EMAIL,
                    None,
                    field(&self.email, self.busy, false, cx),
                    None,
                    cx,
                ),
            ]),
            foot(None, vec![close("sync-cancel", words::CANCEL), send]),
        ]
    }

    /// The code, and an existing Account's Recovery key.
    fn code_step(&self, needs_key: bool, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let email = self.email.read(cx).value().to_string();
        // A refusal of the code or the key sits under that field.
        let why = |at: Field| {
            self.failure
                .clone()
                .filter(|_| self.fault == Some(at))
                .map(|why| field_fault::message(why, cx))
        };
        let at_fault = |at: Field| self.fault == Some(at) && self.failure.is_some();
        let mut rows = vec![row(
            words::CODE,
            None,
            field(&self.code, self.busy, at_fault(Field::Code), cx),
            why(Field::Code),
            cx,
        )];
        if needs_key {
            rows.push(row(
                words::RECOVERY_KEY,
                Some(words::RECOVERY_KEY_LINE.into()),
                field(
                    &self.recovery_key,
                    self.busy,
                    at_fault(Field::RecoveryKey),
                    cx,
                ),
                why(Field::RecoveryKey),
                cx,
            ));
        }
        let sign_in = Button::new("sync-sign-in-confirm")
            .primary_action(!self.busy, cx)
            .dense()
            .label(words::SIGN_IN_BUTTON)
            .loading(self.busy)
            .on_click(cx.listener(|this, _, _, cx| this.sign_in(cx)));
        // Back leads to asking for a code again, so it says so.
        let back = Button::new("sync-back")
            .outline()
            .dense()
            .label(words::NEW_CODE)
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, _, cx| this.back(cx)));
        vec![
            note(words::code_line(&email), cx)
                .text_body()
                .into_any_element(),
            fields(rows),
            foot(Some(back), vec![sign_in]),
        ]
    }

    /// A new Account's Recovery key, once.
    fn key_step(recovery_key: &str, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let copied = recovery_key.to_owned();
        let key_box = h_flex()
            .w_full()
            .gap_2()
            .px_3()
            .py_2()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted)
            .child(
                Icon::new(gpui::assets::IconName::Key)
                    .size(px(16.))
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_body()
                    .child(SharedString::from(recovery_key.to_owned())),
            )
            .child(
                Button::new("sync-copy-key")
                    .ghost()
                    .dense()
                    .icon(Icon::new(IconName::Copy))
                    .tip(words::COPY)
                    .on_click(move |_, window, cx| {
                        crate::state::toast::copy(window.window_handle(), copied.clone(), cx);
                    }),
            );
        let kept = Button::new("sync-kept-it")
            .primary()
            .dense()
            .label(words::KEPT_IT)
            .on_click(cx.listener(|this, _, _, cx| this.kept_it(cx)));
        vec![
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(words::KEY_TITLE)
                .into_any_element(),
            key_box.into_any_element(),
            note(words::KEY_LINE, cx).text_body().into_any_element(),
            foot(None, vec![kept]),
        ]
    }

    /// Signed in: the Account, its Machines, Sign out.
    fn signed_in_step(account: &AccountView, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let mono = |text: &str| {
            div()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .child(SharedString::from(text.to_owned()))
        };
        let facts = group(
            vec![
                fact(
                    words::SIGNED_IN_AS,
                    SharedString::from(account.email.as_str().to_owned()),
                    cx,
                ),
                fact(words::ON_SERVER, mono(&account.server), cx),
                fact(words::KEY_FINGERPRINT, mono(&account.fingerprint), cx),
            ],
            cx,
        );
        let machines = account
            .machines
            .iter()
            .map(|machine| {
                let this = machine.id == account.this_machine;
                let control = h_flex()
                    .gap_2()
                    .when(this, |control| {
                        control.child(pill(PillTone::Neutral, words::THIS_MACHINE, cx))
                    })
                    .child(
                        div()
                            .text_small()
                            .text_color(cx.theme().muted_foreground)
                            .child(words::app(machine.app)),
                    )
                    .into_any_element();
                let icon = match machine.app {
                    MachineApp::Ensemblr => gpui::assets::IconName::Monitor,
                    MachineApp::Concierge => gpui::assets::IconName::AppWindow,
                };
                let label = h_flex()
                    .gap_2()
                    .child(
                        Icon::new(icon)
                            .size(px(14.))
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(SharedString::from(words::machine_name(machine)));
                h_flex()
                    .px_3()
                    .py_2()
                    .gap_4()
                    .text_body()
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(control)
                    .into_any_element()
            })
            .collect();
        let sign_out = Button::new("sync-sign-out")
            .probe("sync-sign-out")
            .outline()
            .dense()
            .label(words::SIGN_OUT)
            .on_click(cx.listener(|sheet, _, _, cx| sheet.ask_sign_out(cx)));
        vec![
            facts.into_any_element(),
            section(
                words::MACHINES,
                Some(words::MACHINES_LINE),
                group(machines, cx),
                cx,
            )
            .into_any_element(),
            foot(
                Some(sign_out),
                vec![close("sync-done", words::DONE).primary()],
            ),
        ]
    }
}

impl AccountSheet {
    /// Asking about signing out: what it does, then Cancel and Sign out,
    /// in the sheet's own foot.
    fn sign_out_step(&self, anyway: bool, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let last = self.last_machine(cx);
        let line = div()
            .text_body()
            .child(words::SIGN_OUT_LINE)
            .into_any_element();
        let warning = last.then(|| {
            alert(
                IconName::TriangleAlert,
                cx.theme().danger,
                words::LAST_MACHINE_LINE,
                cx,
            )
            .into_any_element()
        });
        let cancel = Button::new("sync-sign-out-cancel")
            .outline()
            .dense()
            .label(words::CANCEL)
            .disabled(self.busy)
            .on_click(cx.listener(|sheet, _, _, cx| sheet.keep_signed_in(cx)));
        let confirm = Button::new("sync-sign-out-confirm")
            .dense()
            .label(if anyway {
                words::SIGN_OUT_ANYWAY
            } else {
                words::SIGN_OUT_CONFIRM
            })
            .loading(self.busy)
            .disabled(self.busy)
            .on_click(cx.listener(|sheet, _, _, cx| sheet.sign_out(cx)));
        // Losing the Account or unsent changes reads as danger.
        let confirm = if last || anyway {
            confirm.danger()
        } else {
            confirm.primary()
        };
        std::iter::once(line)
            .chain(warning)
            .chain([foot(None, vec![cancel, confirm])])
            .collect()
    }
}

impl Render for AccountSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let account = self
            .app
            .read(cx)
            .sync()
            .overview
            .as_ref()
            .and_then(|overview| overview.account.clone());
        // Signing in, the server field takes the keyboard, on the first draw
        // too, before the field is in the sheet's tree; on other steps a
        // field went with its step, and the sheet keeps the keyboard.
        if !self.focus.contains_focused(window, cx) {
            if self.step == Step::Start && account.is_none() {
                self.server.update(cx, |field, cx| field.focus(window, cx));
            } else {
                window.focus(&self.focus, cx);
            }
        }
        let body = match (&self.step, &account) {
            (Step::Key { recovery_key }, _) => Self::key_step(recovery_key, cx),
            (Step::Start, Some(account)) => Self::signed_in_step(account, cx),
            // Signed out under the question too: back to signing in.
            (Step::Start | Step::SignOut { .. }, None) => self.start_step(cx),
            (Step::Code { needs_key }, _) => self.code_step(*needs_key, cx),
            (Step::SignOut { anyway }, Some(_)) => self.sign_out_step(*anyway, cx),
        };
        // A failure about one field shows under it; the rest above the foot.
        let failure = self
            .failure
            .clone()
            .filter(|_| self.fault.is_none())
            .map(|why| alert(IconName::TriangleAlert, cx.theme().danger, why, cx));
        let mut body = body;
        if let Some(failure) = failure {
            let at = body.len().saturating_sub(1);
            body.insert(at, failure);
        }
        v_flex()
            .id("sync-account")
            .track_focus(&self.focus)
            .w_full()
            .gap_4()
            .children(body)
    }
}
