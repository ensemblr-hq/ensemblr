//! Issues at once: how many issues of one repository each Machine works on
//! (ADR 0276).

use ensemblr_core::EnvironmentId;
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{PickRow, pick_button};
use ensemblr_ui::settings_parts::{alert, group, row, section};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    Anchor, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, IconName};

use super::YouAutomations;
use crate::model::automation_machines::limits::{Limit, LimitRow, limits};
use crate::strings::automation_machines as words;
use crate::strings::automations_page as page_words;
use crate::strings::fleet::MEMBER_YOU;

impl YouAutomations {
    /// The section.
    pub(super) fn at_once(&self, cx: &Context<'_, Self>) -> AnyElement {
        let machines = self.app.read(cx).automation_machines(None);
        let rows = limits(&machines)
            .iter()
            .enumerate()
            .map(|(index, limit_row)| self.limit_row(index, limit_row, cx))
            .collect();
        let body = group(rows, cx).probe("automations-at-once");
        section(
            page_words::AT_ONCE.get(),
            Some(page_words::AT_ONCE_LINE.get()),
            body,
            cx,
        )
        .into_any_element()
    }

    /// One Machine's row.
    fn limit_row(&self, index: usize, limit_row: &LimitRow, cx: &Context<'_, Self>) -> AnyElement {
        let (limit, held) = match limit_row.limit {
            Limit::Open(limit) => (limit, None),
            Limit::Held(limit, off) => (limit, Some(off)),
        };
        let off = held.is_some() || self.saving.contains(&limit_row.env);
        let shown = limit.map_or_else(
            || words::AS_SET.get().to_owned(),
            |limit| limit.get().to_string(),
        );
        let choices: Vec<Option<PickupLimit>> = std::iter::once(None)
            .chain((PickupLimit::MIN..=PickupLimit::MAX).map(PickupLimit::new))
            .collect();
        let (env, this) = (limit_row.env, cx.entity().downgrade());
        let button = Button::new(("automations-limit", index))
            .probe(format!("automations-limit-{index}"))
            .dense()
            .outline();
        let picker = pick_button(
            button,
            shown,
            Anchor::TopRight,
            off,
            choices,
            move |_, choice: &Option<PickupLimit>, _| match choice {
                None => PickRow::plain(words::AS_SET.get(), limit.is_none()),
                Some(one) => PickRow::plain(one.get().to_string(), limit == Some(*one)),
            },
            move |choice: &Option<PickupLimit>, _, cx| {
                let choice = *choice;
                let _gone = this.update(cx, |this, cx| this.set_limit(env, choice, cx));
            },
        );
        let wrapped = div().id(("automations-limit-tip", index)).child(picker);
        let control = match held {
            Some(held) => wrapped
                .tip(words::off(held, &limit_row.name))
                .into_any_element(),
            None => wrapped.into_any_element(),
        };
        let this_one = limit_row.this.then(|| SharedString::from(MEMBER_YOU.get()));
        let refused = self
            .failures
            .get(&env)
            .map(|failure| alert(IconName::CircleX, cx.theme().danger, failure.clone(), cx));
        row(limit_row.name.clone(), this_one, control, refused, cx)
    }

    /// Saves a Machine's limit.
    fn set_limit(
        &mut self,
        env: EnvironmentId,
        limit: Option<PickupLimit>,
        cx: &mut Context<'_, Self>,
    ) {
        self.failures.remove(&env);
        self.saving.insert(env);
        let asked = self
            .app
            .update(cx, |app: &mut crate::state::app::AppState, cx| {
                app.set_automation_limit(env, limit, cx)
            });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let answer = asked.await;
            let _gone = this.update(cx, |this, cx| {
                this.saving.remove(&env);
                if let Err(failure) = answer {
                    this.failures.insert(env, failure);
                }
                cx.notify();
            });
        })
        .detach();
    }
}
