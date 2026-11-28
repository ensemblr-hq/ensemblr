//! Repository → Security: the Project's Permission mode, Personal (phase
//! 15 §1.10, Builder A): follow config.json's layers, or one of the three
//! modes for this Project on this Machine. Phase 6's `effective_mode`
//! takes it as the Project's layer, under a Workspace's own.

use ensemblr_client::settings::RepoKey;
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::permission::PermissionMode;
use ensemblr_ui::settings_parts::choices::{Choice, RadioFocus, Radios, radios};
use ensemblr_ui::settings_parts::section;
use gpui::{Context, Entity, IntoElement, Render, Subscription, Window};

use super::{column, follow, last_failure, loaded};
use crate::model::settings::repo::{permission_mode, row};
use crate::state::repo_settings::RepoSettings;
use crate::strings::repo_settings as words;

/// The pane.
pub(in super::super) struct SecurityPane {
    state: Entity<RepoSettings>,
    focus: RadioFocus,
    _subscriptions: Vec<Subscription>,
}

impl SecurityPane {
    pub(in super::super) fn new(state: Entity<RepoSettings>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![follow(&state, cx)];
        Self {
            state,
            focus: RadioFocus::new(cx),
            _subscriptions: subscriptions,
        }
    }
}

impl Render for SecurityPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let view = match loaded(state, cx) {
            Ok(view) => view,
            Err(empty) => return column(vec![empty]),
        };
        let shown = row(view, RepoKey::PermissionMode);
        let yours = shown.personal.as_ref().and_then(permission_mode);
        let fallback = shown
            .fallback
            .as_ref()
            .and_then(|layer| permission_mode(&layer.value));
        let (follow_label, follow_line) = words::follow_mode(fallback);
        let choices = std::iter::once(Choice {
            label: follow_label.into(),
            detail: follow_line.into(),
            enabled: true,
        })
        .chain(PermissionMode::ALL.map(|mode| {
            let (label, detail) = words::permission_mode(mode);
            Choice {
                label: label.into(),
                detail: detail.into(),
                enabled: true,
            }
        }))
        .collect();
        let chosen = yours.map_or(Some(0), |mode| {
            PermissionMode::ALL
                .iter()
                .position(|known| *known == mode)
                .map(|at| at + 1)
        });
        let writer = self.state.clone();
        let list = radios(
            Radios {
                id: "repo-permission-mode",
                focus: &self.focus,
                chosen,
                locked: state.pending(),
            },
            choices,
            move |index, _, cx| {
                let mode = index
                    .checked_sub(1)
                    .and_then(|at| PermissionMode::ALL.get(at).copied());
                writer.update(cx, |state, cx| {
                    state.set_personal(PersonalSetting::PermissionMode(mode), cx);
                });
            },
            window,
            cx,
        );
        // The mode is never committed, so no file line over it.
        let mut sections: Vec<gpui::AnyElement> = last_failure(state, cx).into_iter().collect();
        sections.push(
            section(
                words::PERMISSION_MODE.get(),
                Some(words::PERMISSION_LINE.get()),
                list,
                cx,
            )
            .into_any_element(),
        );
        column(sections)
    }
}
