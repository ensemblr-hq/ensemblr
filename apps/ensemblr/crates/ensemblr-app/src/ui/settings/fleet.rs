//! The Fleet section of the Environments pane (phase 19, part D6): whether
//! this Machine is in the Fleet and how it listens, its port and hostnames
//! behind a disclosure, and the members, each with its addresses behind a
//! disclosure and Remove in its ⋯ menu. Its parts are `ui::fleet::parts`.

mod members;

use std::collections::BTreeSet;

use ensemblr_client::{FleetMember, FleetView, ListenSetting};
use ensemblr_core::fleet::{HostnameProblem, MachineKey, check_hostname};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::{Dense as _, heading};
use ensemblr_ui::pill::{self, Tone};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Choice, RadioFocus, Radios, segmented};
use ensemblr_ui::settings_parts::{alert, card, chips, code, disclosure, note, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::Focusable as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollAnchor, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, h_flex, v_flex,
};

use crate::model::fleet::{Busy, ListenChoice, chosen_of};
use crate::state::app::AppState;
use crate::strings::fleet as words;

/// The listening choices, in the order the segmented control shows them.
const LISTEN_CHOICES: [ListenChoice; 3] =
    [ListenChoice::All, ListenChoice::Chosen, ListenChoice::Off];

/// The hostname field's width.
const FIELD_WIDTH: f32 = 260.;
/// The port field's width.
const PORT_WIDTH: f32 = 96.;
/// The least room Listening's words keep beside its choices; with less,
/// the choices go under them.
const WORDS_ROOM: f32 = 200.;

/// The Fleet section: its inputs, over what the app says.
pub(super) struct FleetSection {
    app: Entity<AppState>,
    /// Where the section starts on the Settings page, for `Fleet…`.
    anchor: ScrollAnchor,
    hostname: Entity<InputState>,
    port: Entity<InputState>,
    /// The port the field was last filled with.
    port_shown: Option<u16>,
    /// The hostname Add sent, which stays in its field until the Fleet view
    /// lists it.
    adding: Option<String>,
    /// What is wrong with the text in the hostname or port field.
    problem: Option<String>,
    /// The listening choices' one Tab stop.
    listen_focus: RadioFocus,
    /// The port and hostnames show.
    reach_open: bool,
    /// The members whose addresses show.
    addresses_open: BTreeSet<MachineKey>,
    _subscriptions: Vec<Subscription>,
}

/// How the port field shows `port`: empty for the default.
fn port_text(port: Option<u16>) -> String {
    port.map(|port| port.to_string()).unwrap_or_default()
}

/// A hostname the user may not add, in words.
fn hostname_problem(problem: HostnameProblem) -> &'static str {
    crate::strings::appearance::hostname_problem(problem)
}

impl FleetSection {
    /// The section over `app`, scrolled to through `scroll`, its fields in
    /// `window`.
    pub(super) fn new(
        app: Entity<AppState>,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let port_shown = app
            .read(cx)
            .fleet()
            .view
            .as_ref()
            .and_then(|view| view.setting.port);
        let port_now = port_text(port_shown);
        let hostname = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::HOSTNAME_PLACEHOLDER)
        });
        let port = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::PORT_PLACEHOLDER)
                .default_value(port_now)
        });
        let subscriptions = vec![
            cx.observe_in(&app, window, |this, _, window, cx| {
                this.sync_port(window, cx);
                this.clear_added(window, cx);
                cx.notify();
            }),
            cx.subscribe_in(
                &hostname,
                window,
                |this, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        this.add_hostname(window, cx);
                    }
                },
            ),
            cx.subscribe_in(&port, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.save_port(window, cx);
                }
            }),
        ];
        Self {
            app,
            anchor: ScrollAnchor::for_handle(scroll),
            hostname,
            port,
            port_shown,
            adding: None,
            problem: None,
            listen_focus: RadioFocus::new(cx),
            reach_open: false,
            addresses_open: BTreeSet::new(),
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

    /// Shows the configured port in the field once the Fleet view has
    /// loaded or the setting changed, unless the user is typing in it.
    fn sync_port(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.port.read(cx).focus_handle(cx).is_focused(window) {
            self.show_port(window, cx);
            return;
        }
        // Typing: a port the daemon confirmed is the field's baseline now; a
        // refused one stays the user's text, so Enter sends it again.
        let setting = self.setting(cx).port;
        if self.port.read(cx).value().trim() == port_text(setting) {
            self.port_shown = setting;
        }
    }

    /// Shows the configured port in the field, when it isn't shown already.
    fn show_port(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let setting = self.setting(cx).port;
        if setting == self.port_shown {
            return;
        }
        let text = port_text(setting);
        self.port
            .update(cx, |field, cx| field.set_value(&text, window, cx));
        self.port_shown = setting;
    }

    fn save_port(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.changing(cx) || self.app.read(cx).fleet().view.is_none() {
            return;
        }
        let text = self.port.read(cx).value().to_string();
        let port = match text.trim() {
            "" => None,
            text => match text.parse::<u16>() {
                Ok(port) if port > 0 => Some(port),
                _ => {
                    self.problem = Some(words::PORT_PROBLEM.get().to_owned());
                    cx.notify();
                    return;
                }
            },
        };
        // Left as it was shown: nothing to save, and a change made meanwhile
        // (the CLI, another window) shows instead of being overwritten.
        if port == self.port_shown {
            self.show_port(window, cx);
            return;
        }
        // `port_shown` moves once the daemon confirms (`sync_port`).
        let now = self.setting(cx);
        if now.port == port {
            self.port_shown = port;
        } else {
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

    /// Whether a Fleet change is in flight: a save now would be refused, so
    /// Enter keeps what was typed.
    fn changing(&self, cx: &App) -> bool {
        self.app.read(cx).fleet().busy.is_some()
    }

    /// Adds the typed hostname, or says why it can't be one. It stays in the
    /// field until the Fleet view lists it, so a refused save loses nothing.
    fn add_hostname(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.changing(cx) {
            return;
        }
        let text = self.hostname.read(cx).value().trim().to_owned();
        if let Err(problem) = check_hostname(&text) {
            self.problem = Some(hostname_problem(problem).to_owned());
            cx.notify();
            return;
        }
        self.problem = None;
        let mut all = self.hostnames(cx);
        if !all.contains(&text) {
            all.push(text.clone());
        }
        self.adding = Some(text);
        self.clear_added(window, cx);
        self.app
            .update(cx, |app, cx| app.set_fleet_hostnames(all, cx));
        cx.notify();
    }

    /// Empties the hostname field once the Fleet view lists what Add sent,
    /// unless the field holds something else by then.
    fn clear_added(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let listed = self.hostnames(cx);
        let Some(added) = self.adding.take_if(|added| listed.contains(added)) else {
            return;
        };
        if self.hostname.read(cx).value().trim() == added {
            self.hostname
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
    }

    fn remove_hostname(&mut self, at: usize, cx: &mut Context<'_, Self>) {
        let mut all = self.hostnames(cx);
        if at < all.len() {
            all.remove(at);
            self.app
                .update(cx, |app, cx| app.set_fleet_hostnames(all, cx));
        }
    }

    /// The listening choices as one segmented control, as Theme's are,
    /// each choice's line its tooltip.
    fn listen_control(
        &self,
        now: ListenChoice,
        busy: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let choices = LISTEN_CHOICES
            .iter()
            .map(|choice| {
                let (label, detail) = match choice {
                    ListenChoice::All => (words::LISTEN_ALL, words::LISTEN_ALL_NOTE),
                    ListenChoice::Chosen => (words::LISTEN_CHOSEN, words::LISTEN_CHOSEN_NOTE),
                    ListenChoice::Off => (words::LISTEN_OFF, words::LISTEN_OFF_NOTE),
                };
                Choice {
                    label: label.into(),
                    detail: detail.into(),
                    enabled: true,
                }
            })
            .collect();
        let this = cx.entity().downgrade();
        segmented(
            Radios {
                id: "fleet-listen",
                focus: &self.listen_focus,
                chosen: LISTEN_CHOICES.iter().position(|choice| *choice == now),
                locked: busy,
            },
            choices,
            move |index, _, cx| {
                if let Some(choice) = LISTEN_CHOICES.get(index).copied() {
                    let _gone = this.update(cx, |this, cx| this.choose(choice, cx));
                }
            },
            window,
            cx,
        )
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
                    .when(on, |button| button.icon(IconName::Check))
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

    /// How this Machine listens, laid out as a Settings row: its name and
    /// what the chosen way says on the left, the choices on the right; then
    /// the addresses to choose from, and what went wrong.
    fn listening(
        &mut self,
        view: &FleetView,
        busy: bool,
        window: &Window,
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
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_4()
                    .gap_y_2()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w(px(WORDS_ROOM))
                            .gap_1()
                            .child(div().text_body().child(words::LISTEN_TITLE))
                            .child(note(describe, cx)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .child(self.listen_control(now, busy, window, cx)),
                    ),
            )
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
            .children(
                view.listen_problem
                    .as_ref()
                    .map(|text| alert(IconName::TriangleAlert, hues.failed, text.clone(), cx)),
            )
            .into_any_element()
    }

    /// The port and the hostnames behind their disclosure: set once and
    /// rarely looked at again. Open, the port's field with where this
    /// Machine listens now beside it, then the hostnames.
    fn reach(&mut self, view: &FleetView, busy: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        let open = self.reach_open;
        let toggle = disclosure("fleet-reach", open, words::REACH_TITLE, cx)
            .probe("fleet-reach")
            .on_click(cx.listener(|this, _, _, cx| {
                this.reach_open = !this.reach_open;
                cx.notify();
            }));
        let listens = ListenChoice::of(&view.setting) != ListenChoice::Off;
        let listening: Vec<String> = view.listening.iter().map(ToString::to_string).collect();
        v_flex()
            .gap_3()
            .child(h_flex().child(toggle))
            .when(open && listens, |column| {
                column.child(
                    h_flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x_2()
                        .gap_y_1()
                        .child(note(words::PORT, cx))
                        .child(div().w(px(PORT_WIDTH)).child(Input::new(&self.port)))
                        .when(!listening.is_empty(), |line| {
                            line.child(div().pl_2().child(note(words::LISTENING_ON, cx)))
                                .child(chips(&listening, cx))
                        }),
                )
            })
            .when(open, |column| column.child(self.hostnames_block(busy, cx)))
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
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let me: Option<&FleetMember> = view.and_then(|view| view.me.as_ref());
        let status = if me.is_some() {
            pill::pill(Tone::Finished, words::IN_FLEET, cx)
        } else {
            pill::pill(Tone::Neutral, words::NOT_JOINED, cx)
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
                        code(words::fingerprint(&me.key.fingerprint()), cx)
                            .text_color(cx.theme().muted_foreground)
                    })),
            )
            .child(status);
        let body = match (me, view) {
            (Some(_), Some(view)) => v_flex()
                .gap_4()
                .child(self.listening(view, busy, window, cx))
                .child(self.reach(view, busy, cx))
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
            // Any Fleet change in flight refuses this Machine's settings
            // (`change_fleet`), Adding included: they wait with it.
            .child(self.this_machine(view.as_ref(), busy.is_some(), window, cx))
            .when(joined, |column| {
                column.child(self.members(&rows, picked, working, cx))
            })
            .children(problem.map(|text| alert(IconName::TriangleAlert, hues.failed, text, cx)));
        div()
            .id("settings-fleet")
            .relative()
            .probe("settings-fleet")
            .anchor_scroll(Some(self.anchor.clone()))
            .child(section(
                words::SECTION_TITLE.get(),
                Some(words::SECTION_NOTE.get()),
                body,
                cx,
            ))
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::paths::Places;
    use gpui::{AppContext as _, ScrollHandle, TestAppContext};
    use serde_json::json;

    use super::FleetSection;
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

    #[gpui::test]
    fn a_refused_add_keeps_the_typed_hostname(cx: &mut TestAppContext) {
        FakeDaemon::allow(cx);
        let fake = FakeDaemon::start(|request| match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
            Some("fleet_set_hostnames") => json!({"err": {"code": "unsupported"}}),
            _ => done(),
        });
        let dir = std::env::temp_dir().join("ensemblr-app-test-fleet-hostname");
        let places = Places {
            root: dir.join("root"),
            config_dir: dir.join("config"),
            data_dir: dir.join("data"),
            socket: fake.socket().to_path_buf(),
        };
        let runtime = runtime::start().expect("the runtime starts");
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|cx| AppState::connect(&io, places, cx));
        wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
        cx.update(ensemblr_ui::theme::init);
        let shown = app.clone();
        let (section, cx) = cx.add_window_view(|window, cx| {
            FleetSection::new(shown, ScrollHandle::new(), window, cx)
        });

        section.update_in(cx, |section, window, cx| {
            section.hostname.update(cx, |input, cx| {
                input.set_value("box.example.com", window, cx);
            });
            section.add_hostname(window, cx);
        });
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.fleet().notice.is_some())
        });
        cx.run_until_parked();

        section.read_with(cx, |section, cx| {
            assert_eq!(section.hostname.read(cx).value(), "box.example.com");
        });
    }
}
