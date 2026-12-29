//! What the choosing dialog says of the choice it asks about: its title, its
//! first sentence and the repositories that don't move.

use ensemblr_core::EnvironmentId;
use ensemblr_ui::settings_parts::note;
use gpui::{AnyElement, App, Context, IntoElement as _, ParentElement as _, Styled as _};
use gpui_component::v_flex;

use super::ChooseMachine;
use crate::model::automation_machines::card::{Exception, card};
use crate::model::automation_machines::scope::Scope;
use crate::model::automation_machines::{fleet_host, said};
use crate::strings::automation_machines as words;

impl ChooseMachine {
    /// What the chosen Machine is called.
    pub(super) fn target_name(&self, cx: &App) -> String {
        card(&self.app.read(cx).automation_machines(None))
            .members
            .into_iter()
            .find(|member| member.env == self.env)
            .map(|member| member.name)
            .unwrap_or_default()
    }

    /// The names of the repositories the choice names, joined; none for the
    /// default.
    pub(super) fn moved_names(&self, cx: &App) -> String {
        let app = self.app.read(cx);
        self.scope
            .named()
            .iter()
            .map(|key| app.repository_name(key))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The question the title asks.
    pub(super) fn question(&self, cx: &App) -> String {
        let machine = self.target_name(cx);
        match &self.scope {
            Scope::Default => words::choose_title(&machine),
            Scope::Repositories { follow: true, .. } => {
                words::follow_title(&self.moved_names(cx), &machine)
            }
            Scope::Repositories { follow: false, .. } => {
                words::choose_repository_title(&self.moved_names(cx), &machine)
            }
        }
    }

    /// The Machines that run what moves now, by Environment and name.
    fn current(&self, cx: &App) -> Vec<(EnvironmentId, String)> {
        let machines = self.app.read(cx).automation_machines(None);
        let Some(host) = fleet_host(&machines) else {
            return Vec::new();
        };
        let keys: Vec<Option<&str>> = match &self.scope {
            Scope::Default => vec![None],
            Scope::Repositories { keys, .. } => keys.iter().map(|key| Some(key.as_str())).collect(),
        };
        let mut current: Vec<(EnvironmentId, String)> = keys
            .into_iter()
            .filter_map(|key| said(host, key).selected)
            .map(|machine| (machine.environment, machine.name.clone()))
            .collect();
        current.sort_by(|a, b| a.1.cmp(&b.1));
        current.dedup();
        current
    }

    /// The first sentence, and the Machine the plan couldn't read when it
    /// says so.
    pub(super) fn lead(&self, cx: &App) -> (String, Option<String>) {
        let current = self.current(cx);
        let stopping: Vec<&str> = current
            .iter()
            .filter(|(env, _)| *env != self.env)
            .map(|(_, name)| name.as_str())
            .collect();
        let unread = stopping.first().map(|name| (*name).to_owned());
        if !stopping.is_empty() {
            let named = self.moved_names(cx);
            let named = Some(named.as_str()).filter(|named| !named.is_empty());
            let said = words::moves_from(&stopping.join(", "), stopping.len(), named);
            return (said, unread);
        }
        let Scope::Repositories { follow, .. } = &self.scope else {
            return (words::FIRST.get().to_owned(), unread);
        };
        let moved = self.moved_names(cx);
        let said = if *follow {
            words::follows_default(&moved)
        } else if current.is_empty() {
            words::first_of(&moved)
        } else {
            words::stays(&moved, &self.target_name(cx))
        };
        (said, unread)
    }

    /// The repositories the choice names that the chosen Machine has no clone
    /// of.
    pub(super) fn uncloned(&self, cx: &App) -> Vec<String> {
        let app = self.app.read(cx);
        let Some(store) = app.store_for(self.env) else {
            return Vec::new();
        };
        self.scope
            .named()
            .iter()
            .filter(|key| {
                !store
                    .projects()
                    .any(|project| project.origin.as_deref() == Some(key.as_str()))
            })
            .map(|key| app.repository_name(key))
            .collect()
    }

    /// Under the default's choice, the repositories that stay on a Machine of
    /// their own.
    pub(super) fn staying(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if self.scope != Scope::Default {
            return None;
        }
        let app = self.app.read(cx);
        let exceptions = card(&app.automation_machines(None)).exceptions;
        let lines = stays(&exceptions, |key| app.repository_name(key));
        (!lines.is_empty()).then(|| {
            v_flex()
                .gap_1()
                .children(lines.into_iter().map(|line| note(line, cx)))
                .into_any_element()
        })
    }
}

/// What the default's choice says of the repositories it doesn't move:
/// `exceptions`, each called what `named` says.
fn stays(exceptions: &[Exception], named: impl Fn(&str) -> String) -> Vec<String> {
    exceptions
        .iter()
        .map(|exception| words::stays_own(&named(&exception.repository), exception.runs_on()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Exception, stays};
    use crate::model::automation_machines::testing::named;

    #[test]
    fn the_defaults_choice_says_which_repositories_stay_behind() {
        let exceptions = [Some(named(3, "build-box")), None].map(|machine| Exception {
            repository: "api".to_owned(),
            machine,
        });

        assert_eq!(
            stays(&exceptions, str::to_owned),
            [
                "api stays on build-box, its own Machine.",
                "api stays stopped until you choose another Machine for it.",
            ]
        );
    }
}
