//! The Environments pane (phase 19 §7.1): this computer and each one the app
//! reaches over SSH, one card each. A card's header has its name, how it
//! stands, Reconnect as an icon and a ⋯ menu with Show Log, Edit… and
//! Remove…, or Remove from Fleet… for a member; its version, addresses and
//! what `ssh` said wait behind a Details disclosure, so the list stays
//! short. A problem stays in view. "Add Environment…" opens the dialog.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_core::EnvironmentId;

use ensemblr_ui::dialog::{self, Question};
use ensemblr_ui::menu::{Menu, Row as MenuRow};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::pill::{self, Tone};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::settings_parts::{
    alert, card, chips, code, disclosure, note, section_with_action, sections,
};
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, AnyView, App, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use super::fleet::FleetSection;
use super::pane::PaneContext;
use crate::model::fleet::{Busy, Pick};
use crate::state::app::AppState;
use crate::state::ask::said;
use crate::state::environments::Slot;
use crate::state::environments::list::{Removal, Row, RowState};
use crate::strings::environments as words;
use crate::strings::fleet as fleet_words;
use crate::ui::environments::add;
use crate::ui::fleet::remove;

/// How many lines of an Environment's log Show Log asks for.
const LOG_LINES: u16 = 40;

pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let app = context.app.clone();
    let scroll = context.scroll.clone();
    cx.new(|cx| EnvironmentsPane::new(app, scroll, window, cx))
        .into()
}

/// Which card a log or an open Details belongs to: a slot shifts when an
/// entry above it is removed, so the Environment's id rides along.
type CardKey = (Slot, Option<EnvironmentId>);

/// A log the user opened.
enum Log {
    /// Asked for; nothing yet.
    Asking,
    /// The last lines.
    Lines(Vec<String>),
    /// It couldn't be read.
    Failed {
        /// What the failure says.
        why: SharedString,
        /// What the row's last dial said.
        dial: Vec<String>,
    },
}

/// Returns what `log` shows under its card, drawn in `cx`'s theme.
fn log_view(log: &Log, cx: &App) -> AnyElement {
    let lines = |lines: &[String]| {
        code(lines.join("\n"), cx)
            .p_3()
            .rounded_lg()
            .bg(cx.theme().muted)
            .into_any_element()
    };
    match log {
        Log::Asking => note(words::CONNECTING, cx).into_any_element(),
        Log::Lines(read) if read.is_empty() => note(words::LOG_EMPTY, cx).into_any_element(),
        Log::Lines(read) => lines(read),
        Log::Failed { why, dial } => v_flex()
            .gap_2()
            .child(alert(IconName::CircleX, cx.theme().danger, why.clone(), cx))
            .when(!dial.is_empty(), |failed| failed.child(lines(dial)))
            .into_any_element(),
    }
}

struct EnvironmentsPane {
    app: Entity<AppState>,
    logs: BTreeMap<CardKey, Log>,
    /// The cards whose Details are open.
    details: BTreeSet<CardKey>,
    /// The Fleet section under the list (part D6).
    fleet: Entity<FleetSection>,
    _app: Subscription,
}

/// Add to My Fleet's tooltip: what it does and, on a Mac, that the system
/// asks about incoming connections the first time.
fn add_tip() -> String {
    if cfg!(target_os = "macos") {
        ensemblr_lang::join_sentences(&[
            fleet_words::ADD_TIP.get(),
            fleet_words::ADD_MAC_NOTE.get(),
        ])
    } else {
        fleet_words::ADD_TIP.get().to_owned()
    }
}

impl EnvironmentsPane {
    fn new(
        app: Entity<AppState>,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        let fleet = cx.new(|cx| FleetSection::new(app.clone(), scroll, window, cx));
        Self {
            app,
            logs: BTreeMap::new(),
            details: BTreeSet::new(),
            fleet,
            _app: subscription,
        }
    }

    /// "Add to My Fleet" for an Environment reached over `ssh` only: both
    /// Machines join, and each learns how to reach the other.
    fn add_to_fleet(&self, row: &Row, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let slot = row.slot;
        if !row.over_ssh_only || row.state != RowState::Ready {
            return None;
        }
        let adding = {
            let app = self.app.read(cx);
            matches!(
                (&app.fleet().busy, row.id),
                (Some(Busy::Adding(env)), Some(id)) if *env == id
            )
        };
        let button = Button::new(SharedString::from(format!("environment-fleet-{slot:?}")))
            .dense()
            .outline()
            .label(if adding {
                fleet_words::ADDING
            } else {
                fleet_words::ADD_TO_FLEET
            })
            .tip(Tip::new(add_tip()))
            .disabled(self.app.read(cx).fleet().busy.is_some())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.app.update(cx, |app, cx| app.add_to_fleet(slot, cx));
            }));
        Some(button.into_any_element())
    }

    /// Opens or closes the log under `row`'s card, asking its daemon through
    /// `cx`.
    ///
    /// An Environment that doesn't answer has what its last dial said, which
    /// also stands under the failure when the daemon can't give its log.
    fn toggle_log(&mut self, row: &Row, cx: &mut Context<'_, Self>) {
        let key = (row.slot, row.id);
        if self.logs.remove(&key).is_some() {
            cx.notify();
            return;
        }
        let (client, ssh) = {
            let app = self.app.read(cx);
            (app.client_in(row.slot), app.ssh_places())
        };
        let (Some(client), Some(ssh)) = (client, ssh) else {
            self.logs.insert(key, Log::Lines(row.log.clone()));
            cx.notify();
            return;
        };
        self.logs.insert(key, Log::Asking);
        let running = ssh.io.run(async move { client.log_tail(LOG_LINES).await });
        let dial = row.log.clone();
        cx.spawn(async move |this, cx| {
            let answered = match running
                .await
                .unwrap_or(Err(ensemblr_client::ClientError::Disconnected))
            {
                Ok((lines, _)) => Log::Lines(lines),
                Err(error) => Log::Failed {
                    why: said(&error),
                    dial,
                },
            };
            let _gone = this.update(cx, |this, cx| {
                if let Some(log) = this.logs.get_mut(&key) {
                    *log = answered;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// How the Environment is reached: an `ssh` address in the code font,
    /// the words for the other routes in the text one.
    fn route(row: &Row, cx: &App) -> AnyElement {
        let line = if row.route.starts_with("ssh://") {
            code(row.route.clone(), cx)
        } else {
            div().text_small().child(row.route.clone())
        };
        line.text_color(cx.theme().muted_foreground)
            .truncate()
            .into_any_element()
    }

    /// How the Environment stands, in the status pill both apps draw.
    fn status(row: &Row, cx: &App) -> AnyElement {
        let (text, tone): (SharedString, Tone) = match &row.state {
            RowState::Unreachable if row.removed => {
                (fleet_words::REMOVED_FROM_FLEET.into(), Tone::Neutral)
            }
            RowState::Ready => (words::STATE_READY.into(), Tone::Finished),
            RowState::Connecting => (words::STATE_CONNECTING.into(), Tone::Neutral),
            RowState::Unreachable => (words::STATE_UNREACHABLE.into(), Tone::Failed),
            RowState::Incompatible => (words::STATE_UPDATE.into(), Tone::Needs),
            RowState::Duplicate(of) => (words::state_duplicate(of).into(), Tone::Neutral),
        };
        pill::pill(tone, text, cx).into_any_element()
    }

    /// The header's actions: Add to My Fleet when it is offered, Reconnect
    /// as an icon, and the ⋯ menu.
    fn actions(&self, row: &Row, cx: &mut Context<'_, Self>) -> gpui::Div {
        let slot = row.slot;
        // The arrows turn until the Environment answers or gives up.
        let reconnect = Refresh::new(
            SharedString::from(format!("environment-reconnect-{slot:?}")),
            row.state == RowState::Connecting,
        )
        .map(|button| button.ghost().dense().tip(words::RECONNECT))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.app
                .update(cx, |app, cx| app.reconnect_environment(slot, cx));
        }));
        h_flex()
            .flex_none()
            .gap_1()
            .items_center()
            .children(self.add_to_fleet(row, cx))
            .child(reconnect)
            .child(self.more(row, cx))
    }

    /// The ⋯ menu of `row`: Show Log or Hide Log, and for every Environment
    /// but this Machine's, Edit… and what [`removal_row`] offers. A dialog
    /// opens once the menu's click is over. `cx` is the pane's; returns the
    /// button that opens the menu.
    fn more(&self, row: &Row, cx: &mut Context<'_, Self>) -> AnyElement {
        let slot = row.slot;
        let saved = match slot {
            Slot::Own => None,
            Slot::Other(index) => Some(index),
        };
        let log_open = self.logs.contains_key(&(slot, row.id));
        let (pane, app, row) = (cx.entity().downgrade(), self.app.clone(), row.clone());
        Button::new(SharedString::from(format!("environment-more-{slot:?}")))
            .ghost()
            .dense()
            .icon(IconName::Ellipsis)
            .tip(words::MORE)
            .probe(format!("environment-more-{slot:?}"))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let log = {
                    let (pane, row) = (pane.clone(), row.clone());
                    MenuRow::new(if log_open {
                        words::HIDE_LOG
                    } else {
                        words::SHOW_LOG
                    })
                    .on_click(move |_, _, cx| {
                        if let Some(pane) = pane.upgrade() {
                            pane.update(cx, |this, cx| this.toggle_log(&row, cx));
                        }
                    })
                };
                let entry = saved.map(|index| {
                    let editing = app.clone();
                    let edit = MenuRow::new(words::EDIT).on_click(move |_, window, cx| {
                        let app = editing.clone();
                        window.defer(cx, move |window, cx| {
                            let entry = app.read(cx).saved_environments().get(index).cloned();
                            if let Some(entry) = entry {
                                let _view = add::open(&app, Some((index, entry)), window, cx);
                            }
                        });
                    });
                    std::iter::once(edit).chain(removal_row(&app, index, &row, cx))
                });
                Menu::new()
                    .row(log)
                    .rows(entry.into_iter().flatten())
                    .build(menu, window, cx)
            })
            .into_any_element()
    }

    /// The Details disclosure: closed, it names what it holds; open, the
    /// addresses as chips and what `ssh` said. With only a version there is
    /// nothing to open, and the version is a line of its own.
    fn details(&self, row: &Row, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let said = row.detail.is_some();
        let label = words::details(row.version.as_deref(), row.addresses.len(), said);
        if label.is_empty() {
            return None;
        }
        if row.addresses.is_empty() && !said {
            return Some(note(label, cx).into_any_element());
        }
        let slot = row.slot;
        let key = (slot, row.id);
        let open = self.details.contains(&key);
        let id = format!("environment-details-{slot:?}");
        let toggle = disclosure(SharedString::from(id.clone()), open, label, cx)
            .probe(id)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.details.remove(&key) {
                    this.details.insert(key);
                }
                cx.notify();
            }));
        Some(
            v_flex()
                .gap_2()
                .child(h_flex().child(toggle))
                .when(open, |column| {
                    column
                        .when(!row.addresses.is_empty(), |column| {
                            column.child(chips(&row.addresses, cx))
                        })
                        .children(row.detail.as_ref().map(|detail| {
                            code(detail.clone(), cx)
                                .w_full()
                                .p_3()
                                .rounded_lg()
                                .bg(cx.theme().muted)
                                .text_color(cx.theme().muted_foreground)
                        }))
                })
                .into_any_element(),
        )
    }

    /// Returns `row`'s card, with its log and Details when open, drawn with
    /// `cx`.
    fn card(&self, row: &Row, cx: &mut Context<'_, Self>) -> AnyElement {
        let hues = ensemblr_ui::theme::hues(cx);
        let greyed = matches!(row.state, RowState::Unreachable | RowState::Duplicate(_));
        let name_ink = if greyed {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        };
        let problem = row
            .message
            .as_ref()
            .filter(|_| matches!(row.state, RowState::Unreachable | RowState::Incompatible))
            .filter(|_| !row.removed);
        let picked = self.app.read(cx).fleet().pick == row.id.map(Pick::Environment);
        let accent = cx.theme().accent;
        let ink = if row.state == RowState::Incompatible {
            hues.attention
        } else {
            hues.failed
        };
        let log = self
            .logs
            .get(&(row.slot, row.id))
            .map(|log| log_view(log, cx));
        let (slot, id) = (row.slot, row.id);
        let body = card(
            v_flex()
                .debug_selector(move || format!("environment-row-{slot:?}"))
                .gap_3()
                .p_4()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            Icon::new(if row.own {
                                IconName::HardDrive
                            } else {
                                IconName::Globe
                            })
                            .text_color(name_ink),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_section()
                                        .text_color(name_ink)
                                        .truncate()
                                        .child(row.name.clone()),
                                )
                                .child(Self::route(row, cx)),
                        )
                        .child(Self::status(row, cx))
                        .child(self.actions(row, cx)),
                )
                .children(problem.map(|text| alert(IconName::TriangleAlert, ink, text.clone(), cx)))
                .children(self.details(row, cx))
                .children(log),
            cx,
        )
        .when(picked, |card| card.border_color(accent.opacity(0.6)));
        div()
            .id(SharedString::from(format!("environment-card-{slot:?}")))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(id) = id {
                    this.app
                        .update(cx, |app, cx| app.pick_in_fleet(Pick::Environment(id), cx));
                }
            }))
            .child(body)
            .into_any_element()
    }
}

/// The ⋯ menu's row that removes `row`, the saved entry at `index` of `app`:
/// Remove… for an entry, Remove from Fleet… for a member, as
/// its [`Removal`] says. Remove from Fleet… can't be picked while `cx` says
/// another Fleet change runs or the Fleet's list doesn't have the member.
/// Returns `None` when `row` can't be removed.
fn removal_row(app: &Entity<AppState>, index: usize, row: &Row, cx: &App) -> Option<MenuRow> {
    let app = app.clone();
    let remove = match row.removal? {
        Removal::Entry => {
            let name = row.name.clone();
            MenuRow::new(words::REMOVE).on_click(move |_, window, cx| {
                let (app, name) = (app.clone(), name.clone());
                window.defer(cx, move |window, cx| {
                    confirm_remove(&app, index, &name, window, cx);
                });
            })
        }
        Removal::Member(key) => {
            let state = app.read(cx);
            let busy = state.fleet().busy.is_some();
            let member = state.fleet_members().into_iter().find(|it| it.key == key);
            MenuRow::new(fleet_words::MENU_REMOVE)
                .disabled(busy || member.is_none())
                .on_click(move |_, window, cx| {
                    let Some(member) = member.clone() else {
                        return;
                    };
                    let app = app.clone();
                    window.defer(cx, move |window, cx| {
                        remove::confirm(&app, key, &member.name, &member.added, window, cx);
                    });
                })
        }
    };
    Some(remove.danger())
}

/// Asks before removing the entry at `index`.
fn confirm_remove(
    app: &Entity<AppState>,
    index: usize,
    name: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let app = app.clone();
    dialog::confirm(
        Question {
            title: words::remove_title(name).into(),
            description: words::REMOVE_BODY.into(),
            ok: words::REMOVE_OK.into(),
            variant: ButtonVariant::Danger,
        },
        move |cx| app.update(cx, |app, cx| app.remove_environment(index, cx)),
        window,
        cx,
    );
}

impl Render for EnvironmentsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let rows = self.app.read(cx).environment_rows();
        let alone = rows.len() == 1;
        let add = Button::new("environment-add")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label(words::ADD)
            .tip(words::ADD_TIP)
            .on_click(cx.listener(|this, _, window, cx| {
                let _view = add::open(&this.app, None, window, cx);
            }));
        let cards: Vec<AnyElement> = rows.iter().map(|row| self.card(row, cx)).collect();
        sections()
            .child(section_with_action(
                words::LIST_TITLE.get(),
                None,
                add.into_any_element(),
                v_flex().gap_3().children(cards).when(alone, |column| {
                    column.child(div().px(px(16.)).child(note(words::NONE_ADDED, cx)))
                }),
                cx,
            ))
            .child(self.fleet.clone())
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, ScrollHandle};
    use serde_json::json;

    use super::{EnvironmentsPane, Log};
    use crate::state::app::AppState;
    use crate::state::environments::Slot;
    use crate::state::environments::list::{Row, RowState};
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

    #[gpui::test]
    fn a_log_that_cannot_be_read_says_why_over_the_last_dial(cx: &mut gpui::TestAppContext) {
        FakeDaemon::allow(cx);
        let fake = FakeDaemon::start(|request| {
            if request["type"] == "subscribe_workspaces" {
                subscribed(&json!([]), &json!([]))
            } else {
                done()
            }
        });
        let runtime = crate::runtime::start().expect("runtime");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        let app = cx
            .new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.client_in(Slot::Own).is_some())
        });
        cx.update(ensemblr_ui::theme::init);
        let mut pane = None;
        let (_, window) = cx.add_window_view(|window, cx| {
            let view =
                cx.new(|cx| EnvironmentsPane::new(app.clone(), ScrollHandle::new(), window, cx));
            pane = Some(view.clone());
            gpui_component::Root::new(view, window, cx)
        });
        let pane = pane.expect("pane");
        let row = Row {
            slot: Slot::Own,
            id: None,
            name: "This Mac".to_owned(),
            own: true,
            route: String::new(),
            removal: None,
            over_ssh_only: false,
            removed: false,
            state: RowState::Ready,
            version: None,
            addresses: Vec::new(),
            message: None,
            detail: None,
            log: vec!["ssh: connection refused".to_owned()],
        };

        window.update(|_, cx| pane.update(cx, |pane, cx| pane.toggle_log(&row, cx)));
        wait_until(window, |cx| {
            pane.read_with(cx, |pane, _| {
                !matches!(pane.logs.get(&(Slot::Own, None)), Some(Log::Asking))
            })
        });

        pane.read_with(window, |pane, _| {
            assert!(matches!(
                pane.logs.get(&(Slot::Own, None)),
                Some(Log::Failed { dial, .. }) if *dial == row.log
            ));
        });
    }
}
