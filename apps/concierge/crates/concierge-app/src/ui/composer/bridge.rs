//! The composer's Ensemblr Bridge button and its menu (ADR 0186). The
//! button is Ensemblr's e with the Linked Ensemblr Projects it names
//! beside it; the e takes Ensemblr's blue while Claude in this Task
//! reaches them. Its menu says how Ensemblr is, sets the Bridge for this
//! Task, and links Ensemblr Projects to it in the shared multi-select
//! field: the links as chips, a search for the rest. Nothing shows while
//! Ensemblr was never run on this computer.

use concierge_core::{ConnectorSetting, TaskId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::status_mark::{self as marks, Shape, Tone};
use ensemblr_ui::timeline::NEEDS_YOU_EDGE;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::connectors::ensemblr::bridge::{
    ABOUT, Look, SETTING_LABEL, linked, look, reach_line,
};
use crate::model::connectors::ensemblr::{TITLE, WARNING, bridge_info, state_status};
use crate::model::selection::SettingsSection;
use crate::state::app::AppState;
use crate::state::connectors::ConnectorsModel;
use crate::state::ensemblr_links::{EnsemblrLinksModel, Owner};
use crate::ui::connectors::ensemblr_links::LinkField;
use crate::ui::connectors::{
    alerts, ensemblr_mark, not_shown, setting_picker, status_dot, warning_line,
};
use crate::ui::settings::parts::note;
use crate::words::tr;

/// How wide the menu is: room for a few chips on a line, and narrower than
/// the Connectors panel, as a menu of names needs less.
const WIDTH: f32 = 420.;

/// The button and its menu for one Task.
pub(crate) struct BridgeButton {
    links: Entity<EnsemblrLinksModel>,
    /// The Task's Connectors, whose Ensemblr row is the Bridge's setting.
    connectors: Entity<ConnectorsModel>,
    field: Entity<LinkField>,
    open: bool,
    _subscriptions: Vec<Subscription>,
}

impl BridgeButton {
    /// The button of the Task `task`, whose Connectors `connectors` reads.
    pub(crate) fn new(
        connectors: Entity<ConnectorsModel>,
        task: TaskId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let app = connectors.read(cx).app().clone();
        let links = cx.new(|cx| EnsemblrLinksModel::new(app, Owner::Task(task), cx));
        let field = cx.new(|cx| LinkField::new(links.clone(), window, cx));
        let subscriptions = vec![
            cx.observe(&links, |_, _, cx| cx.notify()),
            cx.observe(&connectors, |_, _, cx| cx.notify()),
        ];
        Self {
            links,
            connectors,
            field,
            open: false,
            _subscriptions: subscriptions,
        }
    }

    /// Whether the button shows: Ensemblr has been run on this computer.
    pub(crate) fn is_shown(&self, cx: &App) -> bool {
        !self.links.read(cx).is_hidden(cx)
    }

    /// Whether the line above the Composer shows: Ensemblr waits for the user to
    /// confirm a write of this Task's, the menu open or not. Reads the links in
    /// `cx`.
    pub(crate) fn is_confirming(&self, cx: &App) -> bool {
        self.links.read(cx).is_confirming(cx)
    }

    /// The Task's links, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn links(&self) -> &Entity<EnsemblrLinksModel> {
        &self.links
    }

    /// Whether the menu's search shows, for the tests.
    #[cfg(test)]
    pub(crate) fn has_search(&self, cx: &App) -> bool {
        self.field.read(cx).has_search(cx)
    }

    /// Opens the menu without moving the keyboard, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_menu(&mut self, cx: &mut Context<'_, Self>) {
        self.open = true;
        cx.notify();
    }

    /// Opens the menu, its search ready for typing, or closes it and
    /// forgets the search. Opening reads Ensemblr's Projects again, so one
    /// added since the last read is there to pick.
    ///
    /// The field changes after the popover's event, which is still running
    /// here. A search that isn't drawn isn't focused: it would take the
    /// keyboard, and with it the popover's Escape.
    pub(crate) fn set_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.open == open {
            return;
        }
        self.open = open;
        if open {
            self.links.update(cx, EnsemblrLinksModel::refresh_listed);
        }
        let field = self.field.clone();
        window.defer(cx, move |window, cx| {
            field.update(cx, |field, cx| {
                if !open {
                    field.clear(window, cx);
                } else if field.has_search(cx) {
                    field.focus(window, cx);
                }
            });
        });
        cx.notify();
    }

    /// What this Task's Ensemblr Connector comes to, once the daemon said.
    fn effective(&self, cx: &App) -> Option<ConnectorSetting> {
        let report = self.connectors.read(cx).shown()?;
        bridge_info(&report).map(|info| info.effective)
    }

    /// The button as `look` has it.
    fn trigger(look: &Look, cx: &App) -> Button {
        let muted = cx.theme().muted_foreground;
        let ink = if look.lit {
            cx.theme().foreground
        } else {
            muted
        };
        Button::new("ensemblr-bridge")
            .ghost()
            .icon(ensemblr_mark(look.lit, muted, cx))
            .when_some(look.label.clone(), |button, label| {
                button.label(label).text_color(ink)
            })
            .accessibility_label(TITLE)
            .tip(look.tip.clone())
    }

    /// The menu, as its button's view has it now.
    fn menu(view: &Entity<Self>, cx: &App) -> AnyElement {
        let this = view.read(cx);
        let linked_count = linked(&this.links.read(cx).rows(cx)).len();
        v_flex()
            .id("ensemblr-bridge-menu")
            .debug_selector(|| "ensemblr-bridge-menu".to_owned())
            .w(px(WIDTH))
            .gap_3()
            .child(Self::heading(
                &this.links,
                this.connectors.read(cx).app().clone(),
                cx,
            ))
            .child(Self::setting(&this.connectors, linked_count, cx))
            .child(this.field.clone())
            .into_any_element()
    }

    /// The heading: the title and how Ensemblr is, by `links`, Settings' section for
    /// every Task's default at the end, which `app` opens, and what the Bridge does
    /// under them, in `cx`'s theme. How Ensemblr is goes under the title when the
    /// line has no room for both.
    fn heading(
        links: &Entity<EnsemblrLinksModel>,
        app: Entity<AppState>,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let status = links.read(cx).state(cx).map(|state| state_status(&state));
        let defaults = Button::new("ensemblr-bridge-defaults")
            .dense()
            .ghost()
            .label(tr("composer-bridge-defaults"))
            .tip(tr("composer-bridge-defaults-tip"))
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| {
                    app.show_settings_section(SettingsSection::Ensemblr, cx);
                });
            });
        v_flex()
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .gap_3()
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .flex_wrap()
                            .gap_x_3()
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(cx.theme().foreground)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(TITLE),
                            )
                            .children(status.map(|status| {
                                h_flex()
                                    .min_w_0()
                                    .gap_2()
                                    .child(status_dot(status.tone, cx))
                                    .child(note(status.word, cx).truncate())
                            })),
                    )
                    .child(defaults),
            )
            .child(note(ABOUT, cx))
    }

    /// "For this Task" and its picker, on two lines when the words are long, the
    /// warning while the Connector isn't Off, and what still stands between the
    /// Task and its links. `connectors` has the Task's report, `linked_count` is how
    /// many Ensemblr Projects it reaches and `cx` reads the theme.
    fn setting(connectors: &Entity<ConnectorsModel>, linked_count: usize, cx: &App) -> AnyElement {
        let model = connectors.read(cx);
        let Some(report) = model.shown() else {
            return not_shown(connectors, cx);
        };
        let Some(info) = bridge_info(&report) else {
            return div().into_any_element();
        };
        let picker = setting_picker(
            connectors,
            &report,
            info,
            "task-ensemblr-setting".into(),
            model.is_locked(cx),
        );
        let effective = Some(info.effective);
        v_flex()
            .gap_2()
            .children(alerts(connectors, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .justify_between()
                    .gap_x_3()
                    .gap_y_1()
                    .child(
                        div()
                            .text_color(cx.theme().foreground)
                            .font_weight(FontWeight::MEDIUM)
                            .child(SETTING_LABEL),
                    )
                    .child(picker),
            )
            .when(info.effective != ConnectorSetting::Off, |column| {
                column.child(warning_line(WARNING.get(), cx))
            })
            .children(reach_line(linked_count, effective).map(|line| note(line, cx)))
            .into_any_element()
    }
}

/// The line above the Composer field while Ensemblr waits for the user's answer,
/// with the bell and the attention colour that mark what needs the user, in
/// `cx`'s theme. It says where to answer and offers nothing here, as Concierge
/// has no way to bring Ensemblr to the front.
pub(super) fn confirming_line(cx: &App) -> AnyElement {
    h_flex()
        .id("ensemblr-confirming")
        .debug_selector(|| "ensemblr-confirming".to_owned())
        .w_full()
        .mb_2()
        .px_4()
        .py_2()
        .gap_2()
        .items_start()
        .rounded_lg()
        .border_1()
        .border_color(marks::tone_color(Tone::Needs, cx).opacity(NEEDS_YOU_EDGE))
        .bg(cx.theme().popover)
        .text_body()
        .text_color(ensemblr_ui::theme::hues(cx).attention_text)
        .child(
            div()
                .flex_none()
                .pt(px(4.))
                .child(marks::mark(Shape::NeedsYou, Tone::Needs, cx)),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .child(tr("connectors-ensemblr-confirming")),
        )
        .into_any_element()
}

impl Render for BridgeButton {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(state) = self.links.read(cx).state(cx) else {
            return div().into_any_element();
        };
        let look = look(
            &linked(&self.links.read(cx).rows(cx)),
            self.effective(cx),
            &state,
        );
        let (view, menu) = (cx.entity().downgrade(), cx.entity().downgrade());
        let popover = ensemblr_ui::connectors::popover(
            "ensemblr-bridge-popover",
            Self::trigger(&look, cx),
            self.open,
            move |open, window, cx| {
                let open = *open;
                let _gone = view.update(cx, |this, cx| this.set_open(open, window, cx));
            },
            move |_, cx| {
                menu.upgrade()
                    .map_or_else(|| div().into_any_element(), |view| Self::menu(&view, cx))
            },
        );
        div()
            .relative()
            .flex_none()
            .child(
                ensemblr_ui::chrome::overlay(popover, cx)
                    .offset(px(ensemblr_ui::parts::POPOVER_OFFSET)),
            )
            .into_any_element()
    }
}
