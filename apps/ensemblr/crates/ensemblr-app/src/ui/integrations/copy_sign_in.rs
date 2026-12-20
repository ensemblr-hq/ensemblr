//! "Copy sign-in to…" (phase 19 §7.3, §7.4): pick `gh`, `glab` for a GitLab
//! host, an Infisical Machine Identity or Linear, and the Environment that gets it. Linear signs the
//! target in itself through the browser here, so no token is copied; the
//! others pass a secret through the app once. A target that keeps secrets in
//! a file says so before the copy.

use std::rc::Rc;

use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::{self, RadioFocus, Radios};
use ensemblr_ui::settings_parts::{alert, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, WindowExt as _, h_flex, v_flex,
};

use crate::state::app::AppState;
use crate::state::environments::Slot;
use crate::state::environments::copy::{self, DEFAULT_GITLAB_HOST, What, host_of};
use crate::state::environments::list::Choice;
use crate::strings::copy as words;
use crate::ui::environments::targets::{self, Route};
use crate::ui::settings::header::{self, Editing};

/// Opens the dialog for the Environment Settings names, or this computer's.
/// `None` while there is nowhere to copy to.
pub(crate) fn open(
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<SignInView>> {
    let editing = cx.try_global::<Editing>().and_then(|editing| editing.0);
    let choices = app.read(cx).environment_choices();
    let from = header::editing(&choices, editing)?.clone();
    let targets = app.read(cx).copy_targets(from.id);
    if targets.is_empty() {
        return None;
    }
    let view = cx.new(|cx| SignInView::new(Route::new(app.clone(), from, targets), window, cx));
    let shown = view.clone();
    dialog::open(Kind::Form, Size::Medium, window, cx, move |dialog, _, _| {
        let copying = shown.clone();
        (
            words::SIGN_IN_TITLE.into(),
            dialog
                .on_ok(move |_, window, cx| {
                    copying.update(cx, |view, cx| view.copy(window, cx));
                    false
                })
                .child(shown.clone()),
        )
    });
    Some(view)
}

/// Whether `app` has a reachable copy target for the currently edited Environment in `cx`.
pub(crate) fn available(app: &Entity<AppState>, cx: &App) -> bool {
    let choices = app.read(cx).environment_choices();
    let editing = cx.try_global::<Editing>().and_then(|editing| editing.0);
    header::editing(&choices, editing)
        .is_some_and(|from| !app.read(cx).copy_targets(from.id).is_empty())
}

/// Keeps the requested account from `available`, or every sign-in without a `preferred` account.
fn select_sign_ins(available: Vec<What>, preferred: Option<&What>) -> Vec<What> {
    match preferred {
        Some(What::Kaneo { account, .. }) => available
            .into_iter()
            .filter(|what| matches!(what,What::Kaneo { account: found,.. } if found==account))
            .collect(),
        _ => available,
    }
}

/// What the dialog holds.
pub(crate) struct SignInView {
    route: Route,
    what: Vec<What>,
    chosen: usize,
    preferred: Option<What>,
    loaded: bool,
    /// Whether the chosen target keeps secrets in a file; `None` while the
    /// check is pending, when nothing may be copied yet.
    file_store: Option<bool>,
    what_focus: RadioFocus,
    to_focus: RadioFocus,
    /// The GitLab host field, which shows while the GitLab row is chosen.
    host: Entity<InputState>,
}

impl SignInView {
    /// Selects Kaneo `account` with `label` and `expires_at`; `cx` redraws the dialog.
    pub(crate) fn prefer_kaneo(
        &mut self,
        account: ensemblr_core::integrations::KaneoAccountId,
        label: String,
        expires_at: Option<i64>,
        cx: &mut Context<'_, Self>,
    ) {
        self.preferred = Some(What::Kaneo {
            account,
            label,
            expires_at,
        });
        self.what = select_sign_ins(std::mem::take(&mut self.what), self.preferred.as_ref());
        self.chosen = 0;
        cx.notify();
    }

    /// The dialog for `route`; `window` builds the GitLab host field, which
    /// starts as gitlab.com.
    pub(crate) fn new(route: Route, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let host = cx.new(|cx| InputState::new(window, cx).default_value(DEFAULT_GITLAB_HOST));
        let view = Self {
            route,
            host,
            what: vec![
                What::Gh,
                What::Glab {
                    host: DEFAULT_GITLAB_HOST.to_owned(),
                },
                What::Linear,
            ],
            chosen: 0,
            preferred: None,
            loaded: false,
            file_store: None,
            what_focus: RadioFocus::new(cx),
            to_focus: RadioFocus::new(cx),
        };
        view.ask_sign_ins(cx);
        view.ask_store(cx);
        view
    }

    /// Reads the available sign-ins using `cx` and refreshes the choices.
    fn ask_sign_ins(&self, cx: &mut Context<'_, Self>) {
        let app = self.route.app.read(cx);
        let (Some(client), Some(ssh)) = (
            app.client_for(self.route.from.id).cloned(),
            app.ssh_places(),
        ) else {
            return;
        };
        let running = ssh.io.run(async move { copy::sign_ins(&client).await });
        cx.spawn(async move |this, cx| {
            let found = running.await;
            let _gone = this.update(cx, |this, cx| {
                this.loaded = true;
                if let Some(Ok(found)) = found {
                    this.what = select_sign_ins(found.what, this.preferred.as_ref());
                    this.chosen = 0;
                    if this.preferred.is_some() && this.what.is_empty() {
                        this.route.error = Some(words::NO_SIGN_INS.to_string());
                    }
                } else {
                    this.what = Vec::new();
                    this.route.error = Some(words::NO_SIGN_INS.to_string());
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ask_store(&self, cx: &mut Context<'_, Self>) {
        let app = self.route.app.read(cx);
        let Some(target) = self.route.selected else {
            return;
        };
        let (Some(client), Some(ssh)) = (app.client_for(target).cloned(), app.ssh_places()) else {
            return;
        };
        let running = ssh
            .io
            .run(async move { copy::keeps_in_file(&client).await });
        cx.spawn(async move |this, cx| {
            // A check that failed warns, as a weak store does.
            let file = !matches!(running.await, Some(Ok(false)));
            let _gone = this.update(cx, |this, cx| {
                if this.route.selected == Some(target) {
                    this.file_store = Some(file);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Shows what a Linear or `gh` copy would say, for fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fixture(
        &mut self,
        what: Vec<What>,
        chosen: usize,
        file_store: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.what = what;
        self.loaded = true;
        self.chosen = chosen;
        self.file_store = Some(file_store);
        cx.notify();
    }

    fn target(&self) -> Option<&Choice> {
        self.route
            .targets
            .iter()
            .find(|target| Some(target.id) == self.route.selected)
    }

    /// Returns the label for the selected sign-in `what`.
    fn what_name(what: &What) -> String {
        match what {
            What::Kaneo { label, .. } => crate::strings::integrations::kaneo::copy_name(label),
            What::Gh => words::GITHUB.to_string(),
            What::Glab { host } => words::gitlab_named(host),
            What::Linear => words::LINEAR.to_string(),
            What::Infisical { label, .. } => words::infisical(label),
        }
    }

    /// What the dialog says under the chosen sign-in: GitLab's has three
    /// notes, the others one.
    /// Returns explanatory lines for the sign-in `what`.
    fn notes_of(what: &What) -> Vec<&'static str> {
        match what {
            What::Kaneo { .. } => vec![crate::strings::integrations::kaneo::COPY_NOTE.get()],
            What::Gh => vec![words::GITHUB_NOTE.get()],
            What::Glab { .. } => vec![
                words::GITLAB_NOTE.get(),
                words::GITLAB_OAUTH_NOTE.get(),
                words::GITLAB_ENVIRONMENT_NOTE.get(),
            ],
            What::Linear => vec![words::LINEAR_NOTE.get()],
            What::Infisical { .. } => vec![words::INFISICAL_NOTE.get()],
        }
    }

    /// The sign-in the dialog would copy: the chosen row, with the host
    /// typed in the field when it is GitLab's. `Err` carries what to tell
    /// the user when the field holds no host.
    /// # Errors
    /// Returns the localized validation message when a GitLab host is absent.
    fn chosen_what(&self, cx: &App) -> Result<Option<What>, &'static str> {
        if !self.loaded {
            return Ok(None);
        }
        Ok(match self.what.get(self.chosen) {
            Some(What::Glab { .. }) => {
                let typed = self.host.read(cx).value();
                let host = host_of(&typed).ok_or(words::GITLAB_HOST_MISSING.get())?;
                Some(What::Glab { host })
            }
            other => other.cloned(),
        })
    }

    fn copy(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let what = match self.chosen_what(cx) {
            Ok(what) => what,
            Err(missing) => {
                self.route.error = Some(missing.to_owned());
                cx.notify();
                return;
            }
        };
        let (Some(target), Some(what), false) = (
            self.target().cloned(),
            what,
            self.route.busy || self.file_store.is_none(),
        ) else {
            return;
        };
        let (own, from, to, ssh) = {
            let app = self.route.app.read(cx);
            (
                app.client_in(Slot::Own),
                app.client_for(self.route.from.id).cloned(),
                app.client_for(target.id).cloned(),
                app.ssh_places(),
            )
        };
        let (Some(own), Some(from), Some(to), Some(ssh)) = (own, from, to, ssh) else {
            return;
        };
        self.route.busy = true;
        self.route.error = None;
        // Linear's page opens in the browser here: the request runs on the
        // I/O runtime, so the address comes back over a channel.
        let (url_sender, url) = tokio::sync::oneshot::channel::<String>();
        let name = Self::what_name(&what);
        let linear = what == What::Linear;
        let running = ssh.io.run({
            let what = what.clone();
            async move {
                copy::copy_sign_in(&own, &from, &what, &to, move |address| {
                    let _gone = url_sender.send(address.to_owned());
                })
                .await
            }
        });
        let handle = window.window_handle();
        if linear {
            cx.spawn(async move |_, cx| {
                if let Ok(address) = url.await {
                    cx.update(|cx| cx.open_url(&address));
                }
            })
            .detach();
        }
        cx.spawn(async move |this, cx| {
            let result = running.await;
            let _gone = this.update(cx, |this, cx| {
                this.route.busy = false;
                match result {
                    Some(Ok(())) => {
                        let text = if linear {
                            words::linear_connected(&target.name)
                        } else {
                            words::sign_in_copied(&name, &target.name)
                        };
                        let _closed = handle.update(cx, |_, window, cx| {
                            window.close_dialog(cx);
                            window.push_notification(Notification::info(text), cx);
                        });
                    }
                    Some(Err(error)) => this.route.error = Some(error.to_string()),
                    None => this.route.error = Some(words::NO_SIGN_INS.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Renders the confirmed sign-ins and expiry details in `window` and `cx`.
    fn what_rows(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let rows = self
            .what
            .iter()
            .map(|what| choices::Choice {
                label: Self::what_name(what).into(),
                detail: match what {
                    What::Kaneo { expires_at, .. } => {
                        crate::strings::integrations::kaneo::expiry(*expires_at)
                            .unwrap_or_default()
                            .into()
                    }
                    _ => SharedString::default(),
                },
                enabled: true,
            })
            .collect();
        choices::radios(
            Radios {
                id: "copy-sign-in-what",
                focus: &self.what_focus,
                chosen: Some(self.chosen),
                locked: self.route.busy || self.preferred.is_some(),
            },
            rows,
            move |index, _, cx| {
                let _gone = this.update(cx, |this, cx| {
                    this.chosen = index;
                    cx.notify();
                });
            },
            window,
            cx,
        )
    }
}

impl SignInView {
    /// The dialog's button row: Cancel and the confirm button.
    ///
    /// `cx` styles and listens; the result is the footer element.
    fn footer(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .w_full()
            .justify_end()
            .gap_2()
            .child(
                Button::new("copy-sign-in-cancel")
                    .dense()
                    .outline()
                    .label(words::CANCEL)
                    .on_click(|_, window, cx| window.close_dialog(cx)),
            )
            .child(
                Button::new("copy-sign-in-ok")
                    .dense()
                    .primary()
                    .label(if self.route.busy {
                        words::COPYING
                    } else {
                        words::SIGN_IN_OK
                    })
                    .disabled(
                        self.route.busy
                            || self.route.selected.is_none()
                            || self.file_store.is_none()
                            || !self.loaded
                            || self.what.get(self.chosen).is_none(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx))),
            )
            .children(dialog::footer_mark())
    }
}

impl Render for SignInView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let pick: targets::OnPick = Rc::new(move |id, cx| {
            let _gone = this.update(cx, |this, cx| {
                this.route.selected = Some(id);
                this.file_store = None;
                this.ask_store(cx);
                cx.notify();
            });
        });
        let notes = self
            .what
            .get(self.chosen)
            .map(Self::notes_of)
            .unwrap_or_default();
        let gitlab = matches!(self.what.get(self.chosen), Some(What::Glab { .. }));
        let warning = (self.file_store == Some(true))
            .then(|| self.target().map(|target| words::file_store(&target.name)))
            .flatten();
        let what_rows = self.what_rows(window, cx);
        let heading = |text: &'static str| {
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(text)
        };
        v_flex()
            .debug_selector(|| "environment-copy-sign-in".to_owned())
            .gap_4()
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::sign_in_body(&self.route.from.name)),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(heading(words::WHAT.get()))
                    .child(what_rows),
            )
            .children(notes.into_iter().map(|text| note(text, cx)))
            .when(gitlab, |column| {
                column.child(
                    v_flex()
                        .gap_2()
                        .child(heading(words::GITLAB_HOST.get()))
                        .child(Input::new(&self.host).disabled(self.route.busy)),
                )
            })
            .child(
                v_flex()
                    .gap_2()
                    .child(heading(words::COPY_TO.get()))
                    .child(targets::list(
                        "copy-sign-in-to",
                        &self.route,
                        &self.to_focus,
                        &pick,
                        window,
                        cx,
                    )),
            )
            .children(warning.map(|text| {
                alert(
                    IconName::TriangleAlert,
                    ensemblr_ui::theme::hues(cx).attention,
                    text,
                    cx,
                )
            }))
            .children(self.route.error.as_ref().map(|error| {
                alert(
                    IconName::TriangleAlert,
                    ensemblr_ui::theme::hues(cx).failed,
                    error.clone(),
                    cx,
                )
            }))
            .when(
                self.route.busy && self.what.get(self.chosen) == Some(&What::Linear),
                |column| column.child(note(words::WAITING_BROWSER, cx)),
            )
            .child(self.footer(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_sign_in_is_named_and_explained_by_what_it_is() {
        let infisical = What::Infisical {
            account: ensemblr_core::integrations::InfisicalAccountId::from_uuid(
                uuid::Uuid::from_u128(1),
            ),
            label: "Acme".to_owned(),
        };
        assert_eq!(SignInView::what_name(&What::Gh), "GitHub");
        assert_eq!(SignInView::what_name(&infisical), "Infisical: Acme");
        assert!(SignInView::notes_of(&What::Linear)[0].contains("Tokens are never copied"));
        assert!(SignInView::notes_of(&What::Gh)[0].contains("never saved"));
    }

    #[test]
    fn gitlab_is_named_by_its_host_and_carries_two_notes_more_than_a_token_note() {
        let gitlab = What::Glab {
            host: "git.acme.dev".to_owned(),
        };
        assert_eq!(SignInView::what_name(&gitlab), "GitLab (git.acme.dev)");
        let notes = SignInView::notes_of(&gitlab);
        assert_eq!(notes.len(), 3);
        assert!(notes[1].contains("expires within hours"));
        assert!(notes[2].contains("GITLAB_TOKEN"));
    }

    /// A vanished preferred account cannot select another credential; returns nothing.
    #[test]
    fn kaneo_copy_missing_account_has_no_fallback() {
        let preferred = What::Kaneo {
            account: ensemblr_core::integrations::KaneoAccountId::default(),
            label: "Alex".into(),
            expires_at: Some(1_801_000_000_000),
        };
        assert_eq!(
            select_sign_ins(vec![What::Gh, What::Linear], Some(&preferred)),
            vec![]
        );
    }

    /// Selection compares stable account ids and retains current expiry; returns nothing.
    #[test]
    fn kaneo_copy_uses_current_identity_and_expiry() {
        let preferred = What::Kaneo {
            account: ensemblr_core::integrations::KaneoAccountId::default(),
            label: "Old name".into(),
            expires_at: None,
        };
        let current = What::Kaneo {
            account: ensemblr_core::integrations::KaneoAccountId::default(),
            label: "Alex".into(),
            expires_at: Some(1_801_000_000_000),
        };
        assert_eq!(
            select_sign_ins(vec![What::Gh, current.clone()], Some(&preferred)),
            vec![current]
        );
    }
}
