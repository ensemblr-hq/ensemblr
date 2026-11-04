//! The screen that shows a Recovery key once (ADR 0098): after a sign-in
//! that made the Account, and after "Make a new Recovery key…". It takes
//! the whole pane, has no Cancel and no Escape, and goes only once the user
//! ticks that they kept the key and presses Done. Until then it comes back
//! every time the pane opens, as long as the daemon holds the key.

use concierge_client::AccountsStatus;
use ensemblr_ui::parts::Dense as _;
use gpui::{
    AnyElement, ClipboardItem, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::super::parts::{alert, note_with_code};
use super::AccountPane;
use crate::model::account::Action;
use crate::model::keys::{
    KEPT_LABEL, LOSS_WARNING, OLD_KEY_GONE, SAVE_LINE, SAVE_NEW_TITLE, SAVE_TITLE, for_line,
    key_groups,
};
use crate::model::placement::host;
use crate::state::account::AccountModel;
use crate::state::diagnostics::COPIED_FOR;

/// How wide the screen's words run at most, so its lines stay readable in
/// a wide pane.
const SCREEN_WIDTH: f32 = 560.;

/// How many groups of the key go on one line: two lines of four read back
/// more easily than one of eight.
const GROUPS_PER_LINE: usize = 4;

impl AccountPane {
    /// The screen, while a Recovery key waits to be shown.
    pub(super) fn recovery_screen(
        &self,
        status: &AccountsStatus,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let (account, key) = model.waiting_key()?;
        let entry = status
            .accounts
            .iter()
            .find(|entry| entry.account == account);
        let replaced = model.waiting_key_replaced();
        let saving = model.busy() == Some(Action::KeyKept(account));
        let title = if replaced { SAVE_NEW_TITLE } else { SAVE_TITLE };
        let words = if replaced {
            format!("{OLD_KEY_GONE} {SAVE_LINE}")
        } else {
            SAVE_LINE.to_owned()
        };
        let kept = Checkbox::new("recovery-key-kept")
            .checked(model.key_kept())
            .disabled(saving)
            .label(KEPT_LABEL)
            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                let checked = *checked;
                this.model
                    .update(cx, |model, cx| model.set_key_kept(checked, cx));
            }));
        let done = Button::new("recovery-key-done")
            .dense()
            .primary()
            .label("Done")
            .loading(saving)
            .disabled(!model.can_finish_key())
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, AccountModel::finish_key);
            }));
        let failure = model.key_failure(account).map(|failed| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                failed.message.clone(),
                cx,
            )
        });
        Some(
            v_flex()
                .debug_selector(|| "recovery-key-screen".to_owned())
                .w_full()
                .max_w(px(SCREEN_WIDTH))
                .gap_5()
                .text_color(cx.theme().foreground)
                .child(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .children(entry.map(|entry| {
                            note_with_code(&for_line(&entry.email, host(&entry.server)), cx)
                        })),
                )
                .child(self.key_box(key, cx))
                .child(div().text_sm().child(words))
                .child(alert(
                    IconName::TriangleAlert,
                    cx.theme().warning,
                    LOSS_WARNING,
                    cx,
                ))
                .child(
                    v_flex()
                        .gap_3()
                        .child(h_flex().child(kept))
                        .children(failure)
                        .child(h_flex().child(done)),
                )
                .into_any_element(),
        )
    }

    /// The key in large type, two lines of four groups, with Copy under
    /// it. In a pane too narrow for four, a line wraps between its two
    /// pairs, so it reads two and two rather than three and one.
    fn key_box(&self, key: &str, cx: &Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let groups = key_groups(key);
        let lines = groups.chunks(GROUPS_PER_LINE).map(|line| {
            h_flex()
                .flex_wrap()
                .gap_x_3()
                .gap_y_1()
                .children(line.chunks(2).map(|pair| {
                    h_flex().flex_none().gap_x_3().children(
                        pair.iter()
                            .map(|group| div().child(SharedString::from(group.clone()))),
                    )
                }))
        });
        let copied = self.copied;
        let copy = Button::new("copy-recovery-key")
            .dense()
            .outline()
            .icon(if copied {
                IconName::Check
            } else {
                IconName::Copy
            })
            .label(if copied { "Copied" } else { "Copy" })
            .on_click(cx.listener({
                let key = key.to_owned();
                move |this, _, _, cx| this.copy_key(key.clone(), cx)
            }));
        v_flex()
            .gap_3()
            .child(
                v_flex()
                    .debug_selector(|| "recovery-key".to_owned())
                    .gap_1p5()
                    .px_4()
                    .py_3()
                    .rounded_lg()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.secondary)
                    .font_family(theme.mono_font_family.clone())
                    .text_xl()
                    .font_weight(FontWeight::MEDIUM)
                    .children(lines),
            )
            .child(h_flex().child(copy))
            .into_any_element()
    }

    /// Puts the Recovery key on the clipboard and says so for a moment.
    fn copy_key(&mut self, key: String, cx: &mut Context<'_, Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(key));
        self.copied = true;
        self.clearing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            let _gone = this.update(cx, |this, cx| {
                this.copied = false;
                cx.notify();
            });
        }));
        cx.notify();
    }
}
