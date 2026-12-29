//! What a repository with no automation shows: the factory, then adding one by
//! hand.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{card, note, rules};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, div};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, h_flex, v_flex};

use super::{AutomationsPane, Kind, Seen};
use crate::strings::automations_page as words;

impl AutomationsPane {
    /// The empty card.
    pub(super) fn start(&self, seen: &Seen, cx: &Context<'_, Self>) -> AnyElement {
        let settings = self.settings.read(cx);
        let creating = settings
            .project()
            .is_some_and(|project| settings.app().read(cx).is_creating(project));
        let set_up = Button::new("automations-set-up-factory")
            .probe("automations-set-up-factory")
            .dense()
            .primary()
            .label(if creating {
                words::CREATING.get()
            } else {
                words::FACTORY_BUTTON.get()
            })
            .disabled(creating || seen.pending)
            .on_click(cx.listener(|this, _, window, cx| this.set_up_factory(window, cx)));
        let factory = h_flex()
            .items_center()
            .gap_4()
            .px(gpui::px(ensemblr_ui::space::CARD))
            .py_4()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .text_body()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(words::FACTORY.get()),
                    )
                    .child(note(words::FACTORY_BODY.get(), cx)),
            )
            .child(div().flex_none().child(set_up))
            .into_any_element();
        let add = |id: &'static str, label: &'static str, kind: Kind, cx: &Context<'_, Self>| {
            Button::new(id)
                .probe(id)
                .dense()
                .outline()
                .label(label)
                .disabled(seen.pending)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.open_form(kind, None, window, cx);
                }))
        };
        let own = v_flex()
            .gap_2()
            .px(gpui::px(ensemblr_ui::space::CARD))
            .py_4()
            .child(note(words::ADD_OWN.get(), cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(add(
                        "automations-add-pickup",
                        words::ADD_PICKUP_BUTTON.get(),
                        Kind::Pickup,
                        cx,
                    ))
                    .child(add(
                        "automations-add-command",
                        words::ADD_COMMAND_BUTTON.get(),
                        Kind::Command,
                        cx,
                    )),
            )
            .into_any_element();
        card(rules(vec![factory, own], cx), cx).into_any_element()
    }
}
