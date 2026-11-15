//! The Fleet section of the Environments pane (phase 19, part D6): whether
//! this Machine is in the Fleet and where it listens, its hostnames, and the
//! members with Remove. Its parts are `ui::fleet::parts`.

use ensemblr_client::{FleetMember, FleetView, ListenSetting};
use ensemblr_core::fleet::{HostnameProblem, check_hostname};
use ensemblr_ui::parts::{Dense as _, heading};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{alert, card, chips, code, group, note, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollAnchor, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, h_flex, v_flex,
};

use crate::model::fleet::{Busy, ListenChoice, MemberReach, MemberRow, Pick, chosen_of};
use crate::state::app::AppState;
use crate::strings::fleet as words;
use crate::ui::fleet::{parts, remove};

/// The hostname field's width.
const FIELD_WIDTH: f32 = 260.;
/// The port field's width.
const PORT_WIDTH: f32 = 96.;

/// The Fleet section: its inputs, over what the app says.
pub(super) struct FleetSection {
    app: Entity<AppState>,
    /// Where the section starts on the Settings page, for `Fleet…`.
    anchor: ScrollAnchor,
    hostname: Entity<InputState>,
    port: Entity<InputState>,
    /// What is wrong with the text in the hostname or port field.
    problem: Option<String>,
    _subscriptions: Vec<Subscription>,
}

/// A hostname the user may not add, in words.
fn hostname_problem(problem: HostnameProblem) -> &'static str {
    match problem {
        HostnameProblem::Empty => "Type a hostname first.",
        HostnameProblem::TooLong => "That hostname is too long.",
        HostnameProblem::Label => "A part between dots is empty or too long.",
        HostnameProblem::Character => "Hostnames use letters, digits, dots and hyphens.",
        HostnameProblem::NotAHostname => "That is an address. Hostnames are names.",
    }
}

impl FleetSection {
    pub(super) fn new(
        app: Entity<AppState>,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let port_now = app
            .read(cx)
            .fleet()
            .view
            .as_ref()
            .and_then(|view| view.setting.port)
            .map(|port| port.to_string())
            .unwrap_or_default();
        let hostname =
            cx.new(|cx| InputState::new(window, cx).placeholder(words::HOSTNAME_PLACEHOLDER));
        let port = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(words::PORT_PLACEHOLDER)
                .default_value(port_now)
        });
        let subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                &hostname,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.add_hostname(window, cx);
                    }
                },
            ),
            cx.subscribe_in(&port, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.save_port(cx);
                }
            }),
        ];
        Self {
            app,
            anchor: ScrollAnchor::for_handle(scroll),
            hostname,
            port,
            problem: None,
            _subscriptions: subscriptions,
        }
    }

    fn setting(&self, cx: &App) -> ListenSetting {
        self.app
            .read(cx)
            .fleet()
            .view
            .as_ref()
            .map(|view| view.setting.clone())
            .unwrap_or_default()
    }

    fn listen(&mut self, setting: ListenSetting, cx: &mut Context<'_, Self>) {
        self.problem = None;
        self.app
            .update(cx, |app, cx| app.set_fleet_listen(setting, cx));
        cx.notify();
    }

    fn choose(&mut self, choice: ListenChoice, cx: &mut Context<'_, Self>) {
        let now = self.setting(cx);
        // Chosen addresses start as every address: the user narrows them.
        let chosen = match chosen_of(&now) {
            have if !have.is_empty() => have,
            _ => self.app.read(cx).own_addresses(),
        };
        self.listen(choice.setting(chosen, now.port), cx);
    }

    fn toggle_address(&mut self, address: std::net::IpAddr, cx: &mut Context<'_, Self>) {
        let now = self.setting(cx);
        let mut chosen = chosen_of(&now);
        if let Some(at) = chosen.iter().position(|have| *have == address) {
            chosen.remove(at);
        } else {
            chosen.push(address);
        }
        self.listen(ListenChoice::Chosen.setting(chosen, now.port), cx);
    }

    fn save_port(&mut self, cx: &mut Context<'_, Self>) {
        let text = self.port.read(cx).value().to_string();
        let port = match text.trim() {
            "" => None,
            text => match text.parse::<u16>() {
                Ok(port) if port > 0 => Some(port),
                _ => {
                    self.problem = Some("A port is a number from 1 to 65535.".to_owned());
                    cx.notify();
                    return;
                }
            },
        };
        let now = self.setting(cx);
        if now.port != port {
            self.listen(ListenSetting { port, ..now }, cx);
        }
    }

    fn hostnames(&self, cx: &App) -> Vec<String> {
        self.app
            .read(cx)
            .fleet()
            .view
            .as_ref()
            .and_then(|view| view.me.as_ref())
            .map(|me| me.hostnames.clone())
            .unwrap_or_default()
    }

    fn add_hostname(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let text = self.hostname.read(cx).value().trim().to_owned();
        if let Err(problem) = check_hostname(&text) {
            self.problem = Some(hostname_problem(problem).to_owned());
            cx.notify();
            return;
        }
        self.problem = None;
        let mut all = self.hostnames(cx);
        if !all.contains(&text) {
            all.push(text);
        }
        self.hostname
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.app
            .update(cx, |app, cx| app.set_fleet_hostnames(all, cx));
        cx.notify();
    }

    fn remove_hostname(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        let mut all = self.hostnames(cx);
        if at < all.len() {
            all.remove(at);
            self.app
                .update(cx, |app, cx| app.set_fleet_hostnames(all, cx));
        }
    }

    fn mode_button(
        choice: ListenChoice,
        now: ListenChoice,
        busy: bool,
        cx: &mut Context<'_, Self>,
    ) -> Button {
        let (id, label) = match choice {
            ListenChoice::All => ("fleet-listen-all", words::LISTEN_ALL),
            ListenChoice::Chosen => ("fleet-listen-chosen", words::LISTEN_CHOSEN),
            ListenChoice::Off => ("fleet-listen-off", words::LISTEN_OFF),
        };
        Button::new(id)
            .dense()
            .outline()
            .label(label)
            .selected(choice == now)
            .when(
                choice == now,
                gpui_component::button::ButtonVariants::primary,
            )
            .disabled(busy)
            .on_click(cx.listener(move |this, _, _, cx| this.choose(choice, cx)))
    }

    fn address_buttons(
        &self,
        setting: &ListenSetting,
        busy: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let chosen = chosen_of(setting);
        let addresses = self.app.read(cx).own_addresses();
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(addresses.into_iter().enumerate().map(|(at, address)| {
                let on = chosen.contains(&address);
                Button::new(("fleet-address", at))
                    .dense()
                    .outline()
                    .label(address.to_string())
                    .selected(on)
                    .when(on, |button| button.primary().icon(IconName::Check))
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle_address(address, cx)))
            }))
            .into_any_element()
    }

    fn hostname_chips(hostnames: &[String], busy: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        if hostnames.is_empty() {
            return note(words::HOSTNAMES_NONE, cx).into_any_element();
        }
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(hostnames.iter().enumerate().map(|(at, host)| {
                h_flex()
                    .gap_1()
                    .items_center()
                    .pl_2()
                    .rounded(cx.theme().radius * 0.5)
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().secondary)
                    .child(code(host.clone(), cx).text_color(cx.theme().secondary_foreground))
                    .child(
                        Button::new(("fleet-hostname-remove", at))
                            .dense()
                            .ghost()
                            .icon(IconName::Close)
                            .tip(words::HOSTNAME_REMOVE_TIP)
                            .disabled(busy)
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.remove_hostname(at, cx)),
                            ),
                    )
            }))
            .into_any_element()
    }

    /// The listening choices and what they say, for a Machine in the Fleet.
    fn listening(
        &mut self,
        view: &FleetView,
        busy: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let now = ListenChoice::of(&view.setting);
        let describe = match now {
            ListenChoice::All => words::LISTEN_ALL_NOTE,
            ListenChoice::Chosen => words::LISTEN_CHOSEN_NOTE,
            ListenChoice::Off => words::LISTEN_OFF_NOTE,
        };
        let hues = ensemblr_ui::theme::hues(cx);
        let none_chosen = now == ListenChoice::Chosen && chosen_of(&view.setting).is_empty();
        let listening: Vec<String> = view.listening.iter().map(ToString::to_string).collect();
        v_flex()
            .gap_3()
            .child(heading(words::LISTEN_TITLE, cx))
            .child(
                h_flex()
                    .gap_1()
                    .child(Self::mode_button(ListenChoice::All, now, busy, cx))
                    .child(Self::mode_button(ListenChoice::Chosen, now, busy, cx))
                    .child(Self::mode_button(ListenChoice::Off, now, busy, cx)),
            )
            .child(note(describe, cx))
            .when(now == ListenChoice::Chosen, |column| {
                column.child(self.address_buttons(&view.setting, busy, cx))
            })
            .when(none_chosen, |column| {
                column.child(alert(
                    IconName::TriangleAlert,
                    hues.attention,
                    words::LISTEN_NONE_CHOSEN,
                    cx,
                ))
            })
            .when(now != ListenChoice::Off, |column| {
                column.child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(note(words::PORT, cx))
                        .child(div().w(px(PORT_WIDTH)).child(Input::new(&self.port))),
                )
            })
            .when(!listening.is_empty(), |column| {
                column.child(
                    v_flex()
                        .gap_1()
                        .child(note(words::LISTENING_ON, cx))
                        .child(chips(&listening, cx)),
                )
            })
            .children(
                view.listen_problem
                    .as_ref()
                    .map(|text| alert(IconName::TriangleAlert, hues.failed, text.clone(), cx)),
            )
            .into_any_element()
    }

    fn hostnames_block(&mut self, busy: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        let hostnames = self.hostnames(cx);
        v_flex()
            .gap_2()
            .child(heading(words::HOSTNAMES_TITLE, cx))
            .child(note(words::HOSTNAMES_NOTE, cx))
            .child(Self::hostname_chips(&hostnames, busy, cx))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().w(px(FIELD_WIDTH)).child(Input::new(&self.hostname)))
                    .child(
                        Button::new("fleet-hostname-add")
                            .dense()
                            .outline()
                            .icon(IconName::Plus)
                            .label(words::HOSTNAME_ADD)
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.add_hostname(window, cx)),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn this_machine(
        &mut self,
        view: Option<&FleetView>,
        busy: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let me: Option<&FleetMember> = view.and_then(|view| view.me.as_ref());
        let hues = ensemblr_ui::theme::hues(cx);
        let (chip, ink) = if me.is_some() {
            (words::IN_FLEET, hues.finished_text)
        } else {
            (words::NOT_JOINED, cx.theme().muted_foreground)
        };
        let head = h_flex()
            .gap_3()
            .items_center()
            .child(Icon::new(IconName::HardDrive))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_section().child(words::THIS_TITLE))
                    .children(me.map(|me| {
                        code(
                            format!("{} {}", words::FINGERPRINT, me.key.fingerprint()),
                            cx,
                        )
                        .text_color(cx.theme().muted_foreground)
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .rounded_full()
                    .text_small()
                    .bg(ink.opacity(0.12))
                    .text_color(ink)
                    .child(chip),
            );
        let body = match (me, view) {
            (Some(_), Some(view)) => v_flex()
                .gap_4()
                .child(self.listening(view, busy, cx))
                .child(self.hostnames_block(busy, cx))
                .into_any_element(),
            _ => note(words::NOT_JOINED_BODY, cx).into_any_element(),
        };
        card(
            v_flex()
                .debug_selector(|| "fleet-this-machine".to_owned())
                .gap_4()
                .p_4()
                .child(head)
                .child(body),
            cx,
        )
        .into_any_element()
    }

    fn member_action(
        row: &MemberRow,
        busy: bool,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        (row.reach != MemberReach::ThisMachine).then(|| {
            let (key, name, added) = (row.key, row.name.clone(), row.added.clone());
            Button::new(SharedString::from(format!(
                "fleet-remove-{}",
                row.fingerprint
            )))
            .dense()
            .ghost()
            .label(words::REMOVE)
            .disabled(busy)
            .on_click(cx.listener(move |this, _, window, cx| {
                remove::confirm(&this.app, key, &name, &added, window, cx);
            }))
            .into_any_element()
        })
    }

    fn members(
        rows: &[MemberRow],
        picked: Option<Pick>,
        busy: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let accent = cx.theme().accent;
        let lines: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let key = row.key;
                let on = picked == Some(Pick::Member(key));
                let action = Self::member_action(row, busy, cx);
                div()
                    .id(("fleet-member", at))
                    .debug_selector({
                        let fingerprint = row.fingerprint.clone();
                        move || format!("fleet-member-{fingerprint}")
                    })
                    .cursor_pointer()
                    .when(on, |line| line.bg(accent.opacity(0.1)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.app
                            .update(cx, |app, cx| app.pick_in_fleet(Pick::Member(key), cx));
                    }))
                    .child(parts::member_row(row, action, cx))
                    .into_any_element()
            })
            .collect();
        v_flex()
            .gap_2()
            .child(div().px_4().child(heading(words::MEMBERS_TITLE, cx)))
            .child(group(lines, cx))
            .when(rows.len() < 2, |column| {
                column.child(div().px_4().child(note(words::MEMBERS_NONE, cx)))
            })
            .into_any_element()
    }
}

impl Render for FleetSection {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if self.app.update(cx, |app, _| app.take_fleet_in_view()) {
            // The anchor learns where the section is as this frame paints;
            // the scroll lands right after, and the page draws again.
            self.anchor.scroll_to(window, cx);
            window.on_next_frame(|window, _| window.refresh());
        }
        let (view, rows, picked, busy, notice) = {
            let app = self.app.read(cx);
            let fleet = app.fleet();
            (
                fleet.view.clone(),
                app.fleet_members(),
                fleet.pick,
                fleet.busy.clone(),
                fleet.notice.clone(),
            )
        };
        let working = busy.is_some() && !matches!(busy, Some(Busy::Adding(_)));
        let joined = view.as_ref().is_some_and(|view| view.me.is_some());
        let hues = ensemblr_ui::theme::hues(cx);
        let problem = self.problem.clone().or(notice);
        let body = v_flex()
            .gap_4()
            .child(self.this_machine(view.as_ref(), working, cx))
            .when(joined, |column| {
                column.child(Self::members(&rows, picked, working, cx))
            })
            .children(problem.map(|text| alert(IconName::TriangleAlert, hues.failed, text, cx)));
        div()
            .id("settings-fleet")
            .relative()
            .probe("settings-fleet")
            .anchor_scroll(Some(self.anchor.clone()))
            .child(section(
                words::SECTION_TITLE,
                Some(words::SECTION_NOTE),
                body,
                cx,
            ))
    }
}
