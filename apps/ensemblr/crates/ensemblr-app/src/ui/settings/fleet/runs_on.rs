//! The Fleet section's "Automations run on" card (ADR 0276): the picker of
//! the Machine that runs automations, what still waits on a change, "It won't
//! come back", and the limits of the choice. `model::automation_machines`
//! decides what it says.

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Pick;
use ensemblr_ui::dialog::{self, Question};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{PickRow, pick_button};
use ensemblr_ui::settings_parts::{alert, alert_of, card, disclosure, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, App, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariant};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::FleetSection;
use crate::model::Connection;
use crate::model::automation_machines::card::{Card, Member, Waited, card as card_of};
use crate::model::automation_machines::rows::State;
use crate::strings::automation_machines as words;
use crate::strings::fleet::MEMBER_YOU;
use crate::ui::fleet::choose_machine;

/// Why "It won't come back" was refused, and for which wait.
pub(super) struct GiveUpFailure {
    key: MachineKey,
    pick: Pick,
    failure: String,
}

impl GiveUpFailure {
    /// Whether `shown` still waits for what the refused question was about.
    fn still_waited(&self, shown: &Card) -> bool {
        shown
            .waiting
            .iter()
            .any(|waited| waited.key == self.key && waited.pick == self.pick)
    }
}

/// What "It won't come back" asks about, as the card showed it.
struct GiveUp {
    key: MachineKey,
    pick: Pick,
    /// The Machine given up on.
    name: String,
    /// The selected Machine's name, when one is selected.
    selected: Option<String>,
    /// The other members that can't hear of it now.
    unheard: Vec<String>,
}

impl GiveUp {
    /// The question the button asks.
    fn question(&self) -> Question {
        let mut paragraphs = vec![
            words::give_up_body(self.selected.as_deref()),
            words::still_on(&self.name),
        ];
        if !self.unheard.is_empty() {
            paragraphs.push(words::unheard(&self.unheard));
        }
        Question {
            title: words::give_up_title(&self.name).into(),
            description: SharedString::from(paragraphs.join("\n\n")),
            ok: words::GIVE_UP_OK.get().into(),
            variant: ButtonVariant::Danger,
        }
    }
}

impl FleetSection {
    /// The card.
    pub(super) fn runs_on(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let shown = card_of(&self.app.read(cx).automation_machines(None));
        let head = h_flex()
            .gap_4()
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_section().child(words::RUNS_ON_TITLE.get()))
                    .child(note(words::RUNS_ON_BODY.get(), cx)),
            )
            .child(self.picker(&shown));
        let warning = cx.theme().warning;
        let warned = |text: String, cx: &App| alert(IconName::TriangleAlert, warning, text, cx);
        let (reachable, away): (Vec<&Waited>, Vec<&Waited>) =
            shown.waiting.iter().partition(|waited| {
                matches!(waited.contact, Connection::Ready | Connection::Connecting)
            });
        let names: Vec<&str> = reachable
            .iter()
            .map(|waited| waited.name.as_str())
            .collect();
        let still = (!names.is_empty())
            .then(|| warned(words::waiting_for(&names.join(", "), Connection::Ready), cx));
        let waiting: Vec<AnyElement> = away
            .into_iter()
            .enumerate()
            .map(|(index, waited)| Self::waited(index, &shown, waited, cx))
            .collect();
        let turned_away = shown
            .selected
            .as_ref()
            .filter(|_| !shown.turned_away.is_empty())
            .map(|(_, name)| {
                let why = crate::strings::automations::turned_away(name, &shown.turned_away);
                warned(why, cx)
            });
        let older: Vec<AnyElement> = shown
            .older
            .iter()
            .map(|name| warned(words::older_member(name), cx))
            .collect();
        card(
            v_flex()
                .gap_3()
                .p_4()
                .child(head)
                .children(
                    shown
                        .stopped
                        .then(|| warned(words::STOPPED.get().to_owned(), cx)),
                )
                .children(still)
                .children(turned_away)
                .children(waiting)
                .children(older)
                .children(
                    self.give_up_failure
                        .as_ref()
                        .filter(|failed| failed.still_waited(&shown))
                        .map(|failed| {
                            let failure = failed.failure.clone();
                            alert(IconName::CircleX, cx.theme().danger, failure, cx)
                        }),
                )
                .child(self.limits(cx)),
            cx,
        )
        .debug_selector(|| "fleet-runs-on".to_owned())
        .probe("fleet-runs-on")
        .into_any_element()
    }

    /// The picker of members, one that can't be picked greyed with why.
    fn picker(&self, shown: &Card) -> AnyElement {
        let selected = shown.selected.clone();
        let button_text = selected.as_ref().map_or_else(
            || words::RUNS_ON_CHOOSE.get().to_owned(),
            |(_, name)| name.clone(),
        );
        let chosen = selected.map(|(env, _)| env);
        let app = self.app.clone();
        pick_button(
            Button::new("fleet-runs-on-picker")
                .dense()
                .outline()
                .probe("fleet-runs-on-picker"),
            button_text,
            Anchor::TopRight,
            false,
            shown.members.clone(),
            move |_, member: &Member, _| {
                let why = match member.contact {
                    Connection::Ready => None,
                    Connection::Connecting => Some(State::Connecting),
                    Connection::Unreachable => Some(State::Unreachable { stops: false }),
                    Connection::Incompatible => Some(State::NeedsUpdate),
                };
                let you = member.this.then(|| MEMBER_YOU.get());
                PickRow {
                    disabled: why.is_some(),
                    ..PickRow::new(
                        member.name.clone(),
                        why.map(words::state).or(you).unwrap_or_default(),
                        chosen == Some(member.env),
                    )
                }
            },
            move |member: &Member, window: &mut Window, cx: &mut App| {
                let (app, env) = (app.clone(), member.env);
                window.defer(cx, move |window, cx| {
                    choose_machine::open(&app, env, window, cx);
                });
            },
        )
        .into_any_element()
    }

    /// One member the Fleet waits for that can't confirm now, with the way to
    /// give it up.
    fn waited(index: usize, shown: &Card, waited: &Waited, cx: &Context<'_, Self>) -> AnyElement {
        let text = words::waiting_for(&waited.name, waited.contact);
        let asked = GiveUp {
            key: waited.key,
            pick: waited.pick,
            name: waited.name.clone(),
            selected: shown.selected.as_ref().map(|(_, name)| name.clone()),
            unheard: shown.unreached(waited.key),
        };
        let give_up = Button::new(("fleet-give-up", index))
            .dense()
            .outline()
            .label(words::WONT_COME_BACK.get())
            .probe("fleet-give-up")
            .on_click(cx.listener(move |_, _, window, cx| {
                let section = cx.entity().downgrade();
                let (key, pick) = (asked.key, asked.pick);
                dialog::confirm(
                    asked.question(),
                    move |cx| {
                        let _gone = section.update(cx, |this, cx| this.give_up(key, pick, cx));
                    },
                    window,
                    cx,
                );
            }));
        let body = v_flex().gap_2().child(text).child(h_flex().child(give_up));
        alert_of(IconName::TriangleAlert, cx.theme().warning, body, cx)
    }

    /// Stops waiting for the Machine `key`, which owes `pick`, and keeps why
    /// that was refused.
    fn give_up(&mut self, key: MachineKey, pick: Pick, cx: &mut Context<'_, Self>) {
        self.give_up_failure = None;
        let asked = self
            .app
            .update(cx, |app, cx| app.give_up_automation_machine(key, pick, cx));
        cx.spawn(async move |this, cx| {
            if let Err(failure) = asked.await {
                let _gone = this.update(cx, |this, cx| {
                    this.give_up_failure = Some(GiveUpFailure { key, pick, failure });
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// "Limits of this choice", and the four when open.
    fn limits(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let open = self.limits_open;
        let toggle = disclosure("fleet-runs-on-limits", open, words::LIMITS.get(), cx)
            .probe("fleet-runs-on-limits")
            .on_click(cx.listener(|this, _, _, cx| {
                this.limits_open = !this.limits_open;
                cx.notify();
            }));
        v_flex()
            .gap_2()
            .child(h_flex().child(toggle))
            .children(open.then(|| {
                v_flex()
                    .gap_2()
                    .children(words::limits().map(|limit| note(limit, cx)))
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Card, GiveUpFailure, Waited};
    use crate::model::Connection;
    use crate::model::automation_machines::testing::{key, pick};

    #[test]
    fn a_refused_give_up_is_said_only_while_that_wait_goes_on() {
        let failed = GiveUpFailure {
            key: key(3),
            pick: pick(),
            failure: String::new(),
        };
        let waiting = |waiting| Card {
            members: Vec::new(),
            selected: None,
            stopped: false,
            waiting,
            older: Vec::new(),
            turned_away: Vec::new(),
        };
        let waited = |pick| Waited {
            key: key(3),
            pick,
            name: "build-box".to_owned(),
            contact: Connection::Unreachable,
        };
        let later = ensemblr_core::fleet::automations::Pick {
            revision: 2,
            by: key(1),
        };

        assert!(failed.still_waited(&waiting(vec![waited(pick())])));
        assert!(!failed.still_waited(&waiting(vec![waited(later)])));
        assert!(!failed.still_waited(&waiting(Vec::new())));
    }
}
