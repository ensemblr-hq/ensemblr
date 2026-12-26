//! "Copy sign-in to…" (phase 19 §7.3, §7.4): pick `gh`, `glab` for a GitLab
//! host, an Infisical Machine Identity or Linear, and the Environment that gets it. Linear signs the
//! target in itself through the browser here, so no token is copied; the
//! others pass a secret through the app once. A target that keeps secrets in
//! a file says so before the copy.

use std::rc::Rc;

use ensemblr_core::forge::Forge;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::settings_parts::choices::{self, RadioFocus, Radios};
use ensemblr_ui::settings_parts::{alert, note};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window, div,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, v_flex};

use crate::model::trackers::SourceFacet;
use crate::state::app::AppState;
use crate::state::environments::Slot;
use crate::state::environments::copy::{self, DEFAULT_GITLAB_HOST, What, host_of};
use crate::state::environments::list::Choice;
use crate::strings::copy as words;
use crate::strings::integrations::trackers::source;
use crate::ui::environments::targets::{self, Route};
use crate::ui::forge_mark::{forge_tag, self_managed_host};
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
    dialog::open(Size::Medium, &view, window, cx);
    Some(view)
}

/// Whether `app` has a copy target outside the Fleet of the edited
/// Environment, which a shared account can still be copied to, in `cx`.
pub(crate) fn takes_shared(app: &Entity<AppState>, cx: &App) -> bool {
    let shown = app.read(cx);
    let choices = shown.environment_choices();
    let editing = cx.try_global::<Editing>().and_then(|editing| editing.0);
    header::editing(&choices, editing).is_some_and(|from| {
        shown
            .copy_targets(from.id)
            .iter()
            .any(|to| !copy::same_fleet(shown.fleet().view.as_ref(), from.id, to.id))
    })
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

/// GitHub's own host.
const GITHUB_HOST: &str = "github.com";

/// What a row reads.
struct RowText {
    /// The name on the radio: the forge, the tracker or the account.
    name: String,
    /// The forge and host a `gh` or `glab` row signs in to.
    host: Option<(Forge, String)>,
    /// The host written beside the name, when the forge is self-managed.
    beside: Option<String>,
}

/// The forge and host `what` signs in to, `typed` being the GitLab host
/// field's text, which means gitlab.com while it names none; `None` for a
/// sign-in that isn't a forge's.
fn forge_host(what: &What, typed: &str) -> Option<(Forge, String)> {
    match what {
        What::Gh => Some((Forge::Github, GITHUB_HOST.to_owned())),
        What::Glab { .. } => Some((
            Forge::Gitlab,
            host_of(typed).unwrap_or_else(|| DEFAULT_GITLAB_HOST.to_owned()),
        )),
        What::Linear | What::Kaneo { .. } | What::Infisical { .. } => None,
    }
}

/// The brand name of `forge`, from the catalogue.
fn forge_name(forge: Forge) -> &'static str {
    source(match forge {
        Forge::Github => SourceFacet::Github,
        Forge::Gitlab => SourceFacet::Gitlab,
    })
}

/// What `what`'s row reads, from the GitLab host field's `typed` text. A forge
/// row names no login: the CLI's active account, which the copy sends, can have
/// changed since anything here was read.
fn row_of(what: &What, typed: &str) -> RowText {
    let host = forge_host(what, typed);
    let name = match (&host, what) {
        (Some((forge, _)), _) => forge_name(*forge).to_owned(),
        (None, What::Kaneo { label, .. } | What::Infisical { label, .. }) => label.clone(),
        (None, _) => SignInView::what_name(what),
    };
    let beside = host
        .as_ref()
        .and_then(|(forge, host)| self_managed_host(Some(*forge), host))
        .map(str::to_owned);
    RowText { name, host, beside }
}

/// The mark of `what`'s provider, its tooltip naming it, a forge's also the
/// host of `host`, the one its row signs in to. `index` keeps the ids apart and
/// `cx` reads the theme.
fn what_mark(index: usize, what: &What, host: Option<&(Forge, String)>, cx: &App) -> AnyElement {
    let id = ("copy-sign-in-mark", index);
    let ink = cx.theme().muted_foreground;
    let tracker = |path: &'static str, name: &'static str| {
        div()
            .id(id)
            .flex_none()
            .child(Icon::default().path(path).small().text_color(ink))
            .tip(name)
            .into_any_element()
    };
    let signs_in_to = host.map(|(_, host)| host.as_str());
    let forge = |forge, host| forge_tag(id, Some(forge), host, cx).into_any_element();
    let mark = match what {
        What::Gh => forge(Forge::Github, signs_in_to.unwrap_or(GITHUB_HOST)),
        What::Glab { host } => forge(Forge::Gitlab, signs_in_to.unwrap_or(host)),
        What::Linear => tracker("icons/linear.svg", words::LINEAR),
        What::Kaneo { .. } => tracker(
            "icons/kaneo.svg",
            crate::strings::integrations::kaneo::NAME.get(),
        ),
        What::Infisical { .. } => tracker("icons/infisical.svg", words::INFISICAL),
    };
    div()
        .flex_none()
        .debug_selector(|| format!("copy-sign-in-mark-{index}"))
        .child(mark)
        .into_any_element()
}

/// What the dialog holds.
pub(crate) struct SignInView {
    route: Route,
    /// Every sign-in the source holds.
    held: Vec<What>,
    /// The ones offered to the chosen target.
    what: Vec<What>,
    chosen: usize,
    preferred: Option<What>,
    loaded: bool,
    /// The source holds no sign-in to copy, or couldn't say.
    nothing_to_copy: bool,
    /// Whether the chosen target keeps secrets in a file; `None` while the
    /// check is pending, when nothing may be copied yet.
    file_store: Option<bool>,
    what_focus: RadioFocus,
    to_focus: RadioFocus,
    /// The GitLab host field, which shows while the GitLab row is chosen.
    host: Entity<InputState>,
    /// Redraws the GitLab row's host as it is typed.
    _typed: Subscription,
}

impl SignInView {
    /// Selects Kaneo `account` with `label` and `expires_at`, and keeps only
    /// the targets outside the edited Environment's Fleet, which shares its
    /// accounts itself and so would be offered no sign-in; `cx` redraws the
    /// dialog.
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
        self.keep_targets_outside_the_fleet(cx);
        self.offer(cx);
        cx.notify();
    }

    /// Drops the targets in the source's Fleet, and picks the first one left
    /// when the picked one went; `cx` reads the Fleet and asks the new
    /// target where it keeps secrets.
    fn keep_targets_outside_the_fleet(&mut self, cx: &mut Context<'_, Self>) {
        let view = self.route.app.read(cx).fleet().view.as_ref();
        let from = self.route.from.id;
        self.route
            .targets
            .retain(|to| !copy::same_fleet(view, from, to.id));
        if self
            .route
            .targets
            .iter()
            .any(|to| Some(to.id) == self.route.selected)
        {
            return;
        }
        self.route.selected = self.route.targets.first().map(|to| to.id);
        self.file_store = None;
        self.ask_store(cx);
    }

    /// The dialog for `route`; `window` builds the GitLab host field, which
    /// starts as gitlab.com.
    pub(crate) fn new(route: Route, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let host = cx.new(|cx| InputState::new(window, cx).default_value(DEFAULT_GITLAB_HOST));
        let typed = cx.subscribe(&host, |_, _, _: &InputEvent, cx| cx.notify());
        let held = vec![
            What::Gh,
            What::Glab {
                host: DEFAULT_GITLAB_HOST.to_owned(),
            },
            What::Linear,
        ];
        let mut view = Self {
            route,
            host,
            _typed: typed,
            what: held.clone(),
            held,
            chosen: 0,
            preferred: None,
            loaded: false,
            nothing_to_copy: false,
            file_store: None,
            what_focus: RadioFocus::new(cx),
            to_focus: RadioFocus::new(cx),
        };
        view.offer(cx);
        view.ask_sign_ins(cx);
        view.ask_store(cx);
        view
    }

    /// Recomputes what is offered to the chosen target from what the source
    /// holds, keeping the picked sign-in where it stays. `cx` reads the Fleet.
    fn offer(&mut self, cx: &App) {
        let app = self.route.app.read(cx);
        let shared = self.route.selected.is_some_and(|target| {
            copy::same_fleet(app.fleet().view.as_ref(), self.route.from.id, target)
        });
        let picked = self.what.get(self.chosen).cloned();
        self.what = select_sign_ins(copy::offered(&self.held, shared), self.preferred.as_ref());
        self.chosen = picked
            .and_then(|picked| self.what.iter().position(|what| *what == picked))
            .unwrap_or(0);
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
                    let gone = select_sign_ins(found.clone(), this.preferred.as_ref()).is_empty();
                    this.held = found;
                    this.chosen = 0;
                    this.offer(cx);
                    this.nothing_to_copy = this.preferred.is_some() && gone;
                } else {
                    this.held = Vec::new();
                    this.what = Vec::new();
                    this.nothing_to_copy = true;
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

    /// Shows `what` with `chosen` picked, for fixtures: `file_store` is the
    /// target's, and `cx` redraws.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fixture(
        &mut self,
        what: Vec<What>,
        chosen: usize,
        file_store: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.held.clone_from(&what);
        self.what = what;
        self.loaded = true;
        self.chosen = chosen;
        self.file_store = Some(file_store);
        cx.notify();
    }

    /// Fills the GitLab host field with `host`, in `window` and `cx`, for
    /// fixtures.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn type_host(&self, host: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        let host = host.to_owned();
        self.host
            .update(cx, |field, cx| field.set_value(host, window, cx));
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
            What::Gh => forge_name(Forge::Github).to_owned(),
            What::Glab { host } => words::gitlab_named(host),
            What::Linear => words::LINEAR.to_string(),
            What::Infisical { label, .. } => words::infisical(label),
        }
    }

    /// Returns the notes under sign-in `what`: three for GitLab, one for others.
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
    /// typed in the field for GitLab; `None` until the choices are loaded.
    ///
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

    /// The radio for `what`, the `index`th, with `typed` in the GitLab host
    /// field; `cx` reads the theme.
    fn what_row(index: usize, what: &What, typed: &str, cx: &App) -> choices::Marked {
        let row = row_of(what, typed);
        let detail = match what {
            What::Kaneo { expires_at, .. } => {
                crate::strings::integrations::kaneo::expiry(*expires_at).unwrap_or_default()
            }
            _ => row.beside.clone().unwrap_or_default(),
        };
        choices::Marked {
            mark: what_mark(index, what, row.host.as_ref(), cx),
            spoken: Self::spoken(what, &row).into(),
            choice: choices::Choice {
                label: row.name.into(),
                detail: detail.into(),
                enabled: true,
            },
        }
    }

    /// What a screen reader says for `what`'s `row`: the name and the host
    /// beside it, a Kaneo or Infisical row's saying what it is.
    fn spoken(what: &What, row: &RowText) -> String {
        match (what, &row.beside) {
            (What::Kaneo { .. } | What::Infisical { .. }, _) => Self::what_name(what),
            (_, Some(beside)) => [row.name.as_str(), beside].join(" "),
            (_, None) => row.name.clone(),
        }
    }

    /// Renders the confirmed sign-ins and expiry details in `window` and `cx`.
    fn what_rows(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        let typed = self.host.read(cx).value();
        let rows = self
            .what
            .iter()
            .enumerate()
            .map(|(index, what)| Self::what_row(index, what, &typed, cx))
            .collect();
        choices::marked_radios(
            Radios {
                id: "copy-sign-in-what",
                focus: &self.what_focus,
                chosen: Some(self.chosen),
                locked: dialog::working(cx.entity_id()) || self.preferred.is_some(),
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

impl Render for SignInView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let pick: targets::OnPick = Rc::new(move |id, cx| {
            let _gone = this.update(cx, |this, cx| {
                this.route.selected = Some(id);
                this.offer(cx);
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
        let working = dialog::working(cx.entity_id());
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
                        .child(Input::new(&self.host).disabled(working)),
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
                        working,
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
            .children(self.nothing_to_copy.then(|| {
                alert(
                    IconName::TriangleAlert,
                    ensemblr_ui::theme::hues(cx).failed,
                    words::NO_SIGN_INS,
                    cx,
                )
            }))
            .when(
                working && self.what.get(self.chosen) == Some(&What::Linear),
                |column| column.child(note(words::WAITING_BROWSER, cx)),
            )
    }
}

impl Dialog for SignInView {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::SIGN_IN_TITLE.into())
    }

    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let label = if dialog::working(cx.entity_id()) {
            words::COPYING
        } else {
            words::SIGN_IN_OK
        };
        Some(label.into())
    }

    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        self.route.selected.is_some()
            && self.file_store.is_some()
            && self.loaded
            && self.what.get(self.chosen).is_some()
    }

    /// Copies the chosen sign-in to the picked target.
    ///
    /// Linear's page opens in the browser on this computer: the request runs on
    /// the I/O runtime, so the address comes back over a channel.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let what = match self.chosen_what(cx) {
            Ok(what) => what,
            Err(missing) => return Task::ready(Err(missing.into())),
        };
        let (Some(target), Some(what)) = (self.target().cloned(), what) else {
            return Task::ready(Ok(false));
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
            return Task::ready(Ok(false));
        };
        let (url_sender, url) = tokio::sync::oneshot::channel::<String>();
        let name = Self::what_name(&what);
        let linear = what == What::Linear;
        let running = ssh.io.run(async move {
            copy::copy_sign_in(&own, &from, &what, &to, move |address| {
                let _gone = url_sender.send(address.to_owned());
            })
            .await
        });
        if linear {
            cx.spawn(async move |_, cx| {
                if let Ok(address) = url.await {
                    cx.update(|cx| cx.open_url(&address));
                }
            })
            .detach();
        }
        let handle = window.window_handle();
        cx.spawn(async move |_, cx| match running.await {
            Some(Ok(())) => {
                let text = if linear {
                    words::linear_connected(&target.name)
                } else {
                    words::sign_in_copied(&name, &target.name)
                };
                let _closed = handle.update(cx, |_, window, cx| {
                    window.push_notification(Notification::info(text), cx);
                });
                Ok(true)
            }
            Some(Err(error)) => Err(error.to_string().into()),
            None => Err(words::NO_SIGN_INS.into()),
        })
    }
}

#[cfg(test)]
mod tests;
