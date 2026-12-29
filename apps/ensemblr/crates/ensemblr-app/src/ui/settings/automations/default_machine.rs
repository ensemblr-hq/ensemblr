//! The default Machine's card, on You → Automations: which Machine of the
//! Fleet runs automations, what stands in its way and the limits of the
//! choice (ADR 0276).

use ensemblr_client::GiveUpScope;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Pick;
use ensemblr_ui::dialog::{self, Question};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{PickRow, pick_button};
use ensemblr_ui::settings_parts::{alert, alert_of, card, disclosure, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariant};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::{YouAutomations, show_page};
use crate::model::Connection;
use crate::model::automation_machines::card::{Card, Exception, Member, Waited, card as card_of};
use crate::model::automation_machines::scope::Scope;
use crate::state::app::AppState;
use crate::strings::automation_machines as words;
use crate::strings::fleet::MEMBER_YOU;
use crate::ui::fleet::choose_machine;

/// Why "Stop waiting" was refused, and for which wait.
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

/// What "Stop waiting" asks about, as the card showed it.
struct GiveUp {
    key: MachineKey,
    /// The exact scopes displayed before confirmation opens.
    scopes: Vec<GiveUpScope>,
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

impl YouAutomations {
    /// The card.
    pub(super) fn default_machine(&self, cx: &mut Context<'_, Self>) -> AnyElement {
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
            .map(|(index, waited)| Self::waited(index, waited, cx))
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
                .children(self.exceptions(&shown.exceptions, cx))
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
        .debug_selector(|| "automations-default-machine".to_owned())
        .probe("automations-default-machine")
        .into_any_element()
    }

    /// The repositories with a Machine of their own, each a way to its page.
    fn exceptions(&self, exceptions: &[Exception], cx: &Context<'_, Self>) -> Option<AnyElement> {
        if exceptions.is_empty() {
            return None;
        }
        let app = self.app.read(cx);
        let entries: Vec<AnyElement> = exceptions
            .iter()
            .enumerate()
            .map(|(index, exception)| {
                let name = app.repository_name(&exception.repository);
                let text = words::exception(&name, exception.runs_on());
                let Some((_, project)) = app.repository_project(&exception.repository) else {
                    return note(text, cx).into_any_element();
                };
                let env = app.project_key(project).env;
                let state = self.app.clone();
                Button::new(("automations-default-except", index))
                    .probe(format!("automations-default-except-{index}"))
                    .dense()
                    .outline()
                    .label(text)
                    .on_click(move |_, _, cx| show_page(&state, env, project, cx))
                    .into_any_element()
            })
            .collect();
        Some(
            h_flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(note(words::EXCEPT.get(), cx))
                .children(entries)
                .probe("automations-default-except")
                .into_any_element(),
        )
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
            Button::new("automations-default-picker")
                .dense()
                .outline()
                .probe("automations-default-picker"),
            button_text,
            Anchor::TopRight,
            false,
            shown.members.clone(),
            move |_, member: &Member, _| {
                let why = words::contact_state(member.contact);
                let you = member.this.then(|| MEMBER_YOU.get());
                PickRow {
                    disabled: why.is_some(),
                    ..PickRow::new(
                        member.name.clone(),
                        why.or(you).unwrap_or_default(),
                        chosen == Some(member.env),
                    )
                }
            },
            move |member: &Member, window: &mut Window, cx: &mut App| {
                let (app, env) = (app.clone(), member.env);
                window.defer(cx, move |window, cx| {
                    choose_machine::open(&app, env, Scope::Default, window, cx);
                });
            },
        )
        .into_any_element()
    }

    /// One member the Fleet waits for that can't confirm now, with the way to
    /// give it up.
    fn waited(index: usize, waited: &Waited, cx: &Context<'_, Self>) -> AnyElement {
        let text = words::waiting_for(&waited.name, waited.contact);
        let asked = waited.clone();
        let give_up = Button::new(("automations-default-give-up", index))
            .dense()
            .outline()
            .label(words::STOP_WAITING.get())
            .probe("automations-default-give-up")
            .on_click(cx.listener(move |this, _, window, cx| {
                this.give_up_failure = None;
                let section = cx.entity().downgrade();
                let (key, pick) = (asked.key, asked.pick);
                ask_give_up(
                    &this.app,
                    &asked,
                    move |failure, cx| {
                        let _gone = section.update(cx, |this, cx| {
                            this.give_up_failure = Some(GiveUpFailure { key, pick, failure });
                            cx.notify();
                        });
                    },
                    window,
                    cx,
                );
            }));
        let body = v_flex().gap_2().child(text).child(h_flex().child(give_up));
        alert_of(IconName::TriangleAlert, cx.theme().warning, body, cx)
    }

    /// The limits of the choice, folded until asked for.
    fn limits(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let open = self.limits_open;
        let toggle = disclosure("automations-default-limits", open, words::LIMITS.get(), cx)
            .probe("automations-default-limits")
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

/// Asks before the Fleet stops waiting for `waited`, and reports a refusal.
///
/// # Arguments
///
/// * `app` - The app.
/// * `waited` - The Machine and displayed scopes captured before confirmation.
/// * `failed` - Told why the daemon refused.
/// * `window` - The window that presents the confirmation.
/// * `cx` - The app context used to open it and submit the captured scopes.
pub(crate) fn ask_give_up(
    app: &Entity<AppState>,
    waited: &Waited,
    failed: impl Fn(String, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let shown = card_of(&app.read(cx).automation_machines(None));
    let asked = GiveUp {
        key: waited.key,
        scopes: waited.scopes.clone(),
        name: waited.name.clone(),
        selected: shown.selected.as_ref().map(|(_, name)| name.clone()),
        unheard: shown.unreached(waited.key),
    };
    let app = app.clone();
    let (key, scopes) = (asked.key, asked.scopes.clone());
    let failed = std::rc::Rc::new(failed);
    dialog::confirm(
        asked.question(),
        move |cx| {
            let answered = app.update(cx, |app, cx| {
                app.give_up_automation_machine(key, scopes, cx)
            });
            cx.spawn(async move |cx| {
                if let Err(failure) = answered.await {
                    cx.update(|cx| failed(failure, cx));
                }
            })
            .detach();
        },
        window,
        cx,
    );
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
            exceptions: Vec::new(),
        };
        let waited = |pick| Waited {
            scopes: Vec::new(),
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
