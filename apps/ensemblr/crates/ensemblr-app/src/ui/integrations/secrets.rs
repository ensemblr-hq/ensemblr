//! The keyring, Infisical Machine Identities and their commands.

use ensemblr_client::integrations::{InfisicalProblem, KeyringState};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::settings_parts::{alert, alert_of, group, note, row, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, IconName, WindowExt as _, h_flex, v_flex,
};

use crate::command::integrations::IntegrationsCommand;
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::ask::said;
use crate::state::secrets::SecretsAccounts;
use crate::strings::integrations::secrets as words;
use crate::ui::field_fault;
use ensemblr_ui::dialog::{Question, confirm};
use gpui_component::button::ButtonVariant;

#[derive(Default)]
struct Panels(Vec<(gpui::EntityId, Entity<AccountsPanel>)>);

impl gpui::Global for Panels {}

struct AccountsPanel {
    state: Entity<SecretsAccounts>,
    _state: Subscription,
}

impl AccountsPanel {
    fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let state = cx.new(|cx| SecretsAccounts::new(app, cx));
        let follow = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state: follow,
        }
    }
}

fn panel(app: &Entity<AppState>, cx: &mut App) -> Entity<AccountsPanel> {
    let app_id = app.entity_id();
    {
        let panels = &mut cx.default_global::<Panels>().0;
        panels.retain(|(id, _)| *id == app_id);
        if let Some(panel) = panels
            .iter()
            .find_map(|(id, panel)| (*id == app_id).then(|| panel.clone()))
        {
            return panel;
        }
    }
    let panel = cx.new(|cx| AccountsPanel::new(app.clone(), cx));
    cx.global_mut::<Panels>().0.push((app_id, panel.clone()));
    panel
}

/// Adds a Machine Identity or shows the selected repository's Secrets pane.
pub(crate) fn run(
    id: IntegrationsCommand,
    app: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) {
    match id {
        IntegrationsCommand::AddInfisicalAccount => add_identity(app, window, cx),
        IntegrationsCommand::ShowRepoSecrets => {
            let project = app
                .read(cx)
                .selected()
                .and_then(|workspace| app.read(cx).store().workspace(workspace))
                .map(|workspace| workspace.project);
            show_repo_secrets(app, project, cx);
        }
        _ => tracing::warn!(?id, "an integration command reached the wrong view owner"),
    }
}

/// Shows the Secrets pane for `project`. Workspace row and card menus
/// pass their own Project instead of changing the selected Workspace.
pub(crate) fn show_repo_secrets(
    app: &Entity<AppState>,
    project: Option<ensemblr_core::ProjectId>,
    cx: &mut App,
) {
    app.update(cx, |app, cx| {
        app.show(
            View::Settings(Route {
                pane: Pane::RepoSecrets,
                project,
            }),
            cx,
        );
    });
}

/// Above a Workspace's composer: what went wrong with its Secrets at its
/// last launch, the Project's Secrets, where it is fixed, and a × that
/// hides it in this Workspace until the app starts again.
pub(crate) fn workspace_notice(
    composer: &Entity<crate::state::chat::composer::ComposerState>,
    notice: String,
    cx: &App,
) -> AnyElement {
    let state = composer.read(cx);
    let (app, workspace) = (state.app().clone(), state.workspace());
    let project = app
        .read(cx)
        .store()
        .workspace(workspace)
        .map(|workspace| workspace.project);
    let fix = Button::new("workspace-secrets-fix")
        .ghost()
        .dense()
        .label(words::OPEN_SECRETS)
        .on_click({
            let app = app.clone();
            move |_, _, cx| show_repo_secrets(&app, project, cx)
        });
    let hide = Button::new("workspace-secrets-hide")
        .ghost()
        .dense()
        .icon(IconName::Close)
        .tip(words::HIDE_NOTICE)
        .probe("workspace-secrets-hide")
        .on_click(move |_, _, cx| {
            app.update(cx, |app, cx| {
                app.dismiss_secrets_notice(workspace);
                cx.notify();
            });
        });
    alert_of(
        IconName::Info,
        cx.theme().warning,
        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().min_w_0().child(notice))
            // Overhangs the text's line, so the icon stays level with it.
            .child(h_flex().flex_none().my_neg_1().child(fix).child(hide)),
        cx,
    )
}

/// The keyring's and Machine Identities' sections of Settings → Integrations.
pub(crate) fn sections(
    app: &Entity<AppState>,
    _window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    vec![panel(app, cx).into_any_element()]
}

impl Render for AccountsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        v_flex()
            .gap_6()
            .child(self.keyring_section(state, cx))
            .child(self.identities_section(state, cx))
    }
}

impl AccountsPanel {
    fn keyring_section(&self, state: &SecretsAccounts, cx: &App) -> AnyElement {
        let keyring = match state.keyring {
            Some(KeyringState::SecretService | KeyringState::Keychain) => words::SYSTEM_KEYRING,
            Some(KeyringState::WeakFile) => words::WEAK_FILE,
            Some(KeyringState::Memory) => words::MEMORY,
            Some(KeyringState::Unavailable { .. }) => words::UNAVAILABLE,
            None => words::LOADING,
        };
        let weak = matches!(state.keyring, Some(KeyringState::Unavailable { .. }));
        let target = self.state.clone();
        let control = h_flex()
            .flex_wrap()
            .gap_2()
            .gap_y_2()
            .child(note(keyring, cx))
            .when(weak, |controls| {
                controls.child(
                    Button::new("accept-weak-secret-store")
                        .outline()
                        .dense()
                        .label(words::ACCEPT_WEAK)
                        .disabled(state.busy)
                        .on_click(move |_, window, cx| {
                            let target = target.clone();
                            confirm(
                                Question {
                                    title: words::WEAK_QUESTION.into(),
                                    description: words::WEAK_WARNING.into(),
                                    ok: words::CONFIRM_WEAK.into(),
                                    variant: ButtonVariant::Danger,
                                },
                                move |cx| target.update(cx, SecretsAccounts::accept_weak),
                                window,
                                cx,
                            );
                        }),
                )
            })
            .into_any_element();
        // The explanation sits by the heading; the card holds the status.
        let row = row(
            words::STORED_IN,
            None,
            control,
            weak.then(|| note(words::WEAK_WARNING, cx).into_any_element()),
            cx,
        );
        section(
            words::KEYRING.get(),
            Some(words::KEYRING_LINE.get()),
            group(vec![row], cx),
            cx,
        )
        .into_any_element()
    }

    fn identities_section(&self, state: &SecretsAccounts, cx: &App) -> AnyElement {
        let rows = state.accounts.iter().map(|account| {
            let id = account.id;
            let check = self.state.clone();
            let remove = self.state.clone();
            let status = match account.problem {
                None => words::CONNECTED,
                Some(InfisicalProblem::AuthFailed) => words::AUTH_FAILED,
                Some(InfisicalProblem::Unreachable) => words::UNREACHABLE,
                Some(InfisicalProblem::KeyringUnavailable) => words::KEYRING_UNAVAILABLE,
                Some(InfisicalProblem::SecretMissing) => words::SECRET_MISSING,
            };
            row(
                account.label.clone(),
                Some(format!("{} · {}", account.site_url, account.client_id).into()),
                identity_controls(
                    id,
                    account.label.clone(),
                    (state.busy, state.checking == Some(id)),
                    (check, remove),
                    cx,
                ),
                Some(
                    note(status, cx)
                        // An identity that can't log in reads as a failure.
                        .when(account.problem.is_some(), |note| {
                            note.text_color(cx.theme().danger)
                        })
                        .into_any_element(),
                ),
                cx,
            )
        });
        let failure = state
            .failure
            .as_ref()
            .map(|failure| alert(IconName::CircleX, cx.theme().danger, failure.clone(), cx));
        let add = Button::new("infisical-add-from-settings")
            .probe("infisical-add-from-settings")
            .outline()
            .dense()
            .label(words::ADD_IDENTITY)
            .on_click(|_, window, cx| {
                window.dispatch_action(
                    Box::new(crate::command::integrations::AddInfisicalAccount),
                    cx,
                );
            });
        // Inside the card, as Linear's Connect is: on the empty line while
        // there is none, else the list's last row.
        let empty = state.accounts.is_empty();
        let add_row = h_flex()
            .px(px(ensemblr_ui::space::CARD))
            .py_2()
            .gap_4()
            .when(empty, |line| {
                line.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::NO_IDENTITIES),
                )
            })
            .child(add)
            .into_any_element();
        section(
            words::IDENTITIES.get(),
            Some(words::IDENTITIES_LINE.get()),
            v_flex()
                .gap_2()
                .children(failure)
                .child(group(rows.chain(std::iter::once(add_row)).collect(), cx)),
            cx,
        )
        .into_any_element()
    }
}

fn identity_controls(
    id: ensemblr_core::integrations::InfisicalAccountId,
    label: String,
    (busy, checking): (bool, bool),
    (check, remove): (Entity<SecretsAccounts>, Entity<SecretsAccounts>),
    cx: &App,
) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap_1()
        .gap_y_1()
        .child(
            Refresh::new(
                SharedString::from(format!("infisical-check-{id}")),
                checking,
            )
            .map(|button| button.ghost().dense().tip(words::RECHECK).disabled(busy))
            .on_click(move |_, _, cx| check.update(cx, |state, cx| state.check(id, cx))),
        )
        .child(
            crate::ui::destructive::quiet_ghost(
                Button::new(SharedString::from(format!("infisical-remove-{id}"))),
                cx,
            )
            .dense()
            .label(words::REMOVE)
            .disabled(busy)
            .on_click(move |_, window, cx| {
                let remove = remove.clone();
                confirm(
                    Question {
                        title: words::remove_question(&label).into(),
                        description: words::REMOVE_LINE.into(),
                        ok: words::REMOVE.into(),
                        variant: ButtonVariant::Danger,
                    },
                    move |cx| remove.update(cx, |state, cx| state.remove(id, cx)),
                    window,
                    cx,
                );
            }),
        )
        .into_any_element()
}

struct AddIdentity {
    accounts: Entity<SecretsAccounts>,
    label: Entity<InputState>,
    site: Entity<InputState>,
    client_id: Entity<InputState>,
    secret: Entity<InputState>,
    /// Which field the last Add was refused for, and why: said under it.
    refused: Option<(IdentityField, &'static str)>,
    /// The daemon is logging in with what was typed.
    adding: bool,
    /// Why the last Add didn't log in, said above the buttons.
    failure: Option<SharedString>,
}

/// A field of the Add Machine Identity form a refusal can be about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IdentityField {
    Site,
    ClientId,
    Secret,
}

/// Which field stops an identity with this `site`, `client_id` and
/// `secret` being added, and why, if one does.
fn identity_refusal(
    site: &str,
    client_id: &str,
    secret: &str,
) -> Option<(IdentityField, &'static str)> {
    if !site.starts_with("https://") {
        Some((IdentityField::Site, words::SITE_NEEDS_HTTPS.get()))
    } else if client_id.is_empty() {
        Some((IdentityField::ClientId, words::NEEDS_CLIENT_ID.get()))
    } else if secret.trim().is_empty() {
        Some((IdentityField::Secret, words::NEEDS_SECRET.get()))
    } else {
        None
    }
}

impl AddIdentity {
    fn new(
        accounts: Entity<SecretsAccounts>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let field = |placeholder: ensemblr_lang::Msg,
                     window: &mut Window,
                     cx: &mut Context<'_, Self>| {
            cx.new(|cx| {
                InputState::new(window, cx).placeholder_following(window, cx, move || placeholder)
            })
        };
        Self {
            accounts,
            label: field(words::LABEL_PLACEHOLDER, window, cx),
            site: cx.new(|cx| InputState::new(window, cx).default_value(words::US_CLOUD)),
            client_id: field(words::CLIENT_ID_PLACEHOLDER, window, cx),
            secret: cx.new(|cx| InputState::new(window, cx).masked(true)),
            refused: None,
            adding: false,
            failure: None,
        }
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let label = self.label.read(cx).value().trim().to_owned();
        let label = (!label.is_empty()).then_some(label);
        let site = self.site.read(cx).value().trim().to_owned();
        let client_id = self.client_id.read(cx).value().trim().to_owned();
        let secret = self.secret.read(cx).value().to_string();
        self.refused = identity_refusal(&site, &client_id, &secret);
        if self.refused.is_some() {
            cx.notify();
            return;
        }
        if self.adding {
            return;
        }
        // The dialog closes only once the daemon logged in and kept the
        // identity; a failure keeps it open with every field as typed.
        let form = cx.entity().downgrade();
        let dialog = window.window_handle();
        self.adding = true;
        self.failure = None;
        let asked = self.accounts.update(cx, |accounts, cx| {
            accounts.add(
                label,
                site,
                client_id,
                secret,
                move |outcome, cx| {
                    let open = form.update(cx, |form, cx| {
                        form.adding = false;
                        form.failure = outcome.err();
                        cx.notify();
                        form.failure.is_none()
                    });
                    // A form already cancelled has no dialog left to close.
                    if matches!(open, Ok(true)) {
                        let _gone = dialog.update(cx, |_, window, cx| window.close_dialog(cx));
                    }
                },
                cx,
            )
        });
        if !asked {
            self.adding = false;
            self.failure = Some(said(&ensemblr_client::ClientError::Disconnected));
        }
        cx.notify();
    }
}

impl Render for AddIdentity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let refused = self.refused;
        let fault =
            |field: IdentityField| refused.and_then(|(at, why)| (at == field).then_some(why));
        let input = |state: &Entity<InputState>, field: IdentityField| {
            field_fault::field(Input::new(state).dense(), fault(field).is_some(), cx)
        };
        // Why a field was refused sits right under that field.
        let why = |field: IdentityField| fault(field).map(|why| field_fault::message(why, cx));
        // The dialog is the card: its fields sit on it, with no second
        // border inside.
        v_flex()
            .gap_3()
            .child(note(words::ADD_IDENTITY_LINE, cx))
            .child(v_flex().children([
                row(
                    words::LABEL,
                    None,
                    Input::new(&self.label).dense().into_any_element(),
                    None,
                    cx,
                ),
                row(
                    words::SITE,
                    Some(words::site_hint().into()),
                    input(&self.site, IdentityField::Site),
                    why(IdentityField::Site),
                    cx,
                ),
                row(
                    words::CLIENT_ID,
                    None,
                    input(&self.client_id, IdentityField::ClientId),
                    why(IdentityField::ClientId),
                    cx,
                ),
                row(
                    words::CLIENT_SECRET,
                    Some(words::SECRET_ONCE.into()),
                    input(&self.secret, IdentityField::Secret),
                    why(IdentityField::Secret),
                    cx,
                ),
            ]))
            .children(
                self.failure
                    .clone()
                    .map(|failure| alert(IconName::CircleX, cx.theme().danger, failure, cx)),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("infisical-add-cancel")
                            .ghost()
                            .dense()
                            .label(words::CANCEL)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("infisical-add-confirm")
                            .probe("infisical-add-confirm")
                            .primary()
                            .dense()
                            .label(words::ADD)
                            .loading(self.adding)
                            .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
                    ),
            )
    }
}

fn add_identity(app: &Entity<AppState>, window: &mut Window, cx: &mut App) {
    let accounts = panel(app, cx).read(cx).state.clone();
    let form = cx.new(|cx| AddIdentity::new(accounts, window, cx));
    ensemblr_ui::dialog::open(
        ensemblr_ui::dialog::Kind::Form,
        ensemblr_ui::dialog::Size::Medium,
        window,
        cx,
        move |dialog, _, _| {
            let adding = form.clone();
            (
                words::ADD_IDENTITY.into(),
                dialog
                    // Enter adds, as the Add button does; a refusal keeps it open.
                    .on_ok(move |_, window, cx| {
                        adding.update(cx, |form, cx| form.add(window, cx));
                        false
                    })
                    .child(form.clone()),
            )
        },
    );
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::show_repo_secrets;
    use crate::model::View;
    use crate::model::settings::{Pane, Route};
    use crate::model::workspaces::testing::project_id;
    use crate::state::app::AppState;

    #[test]
    fn an_identity_refusal_names_the_field_at_fault_and_why() {
        use super::{IdentityField, identity_refusal, words};
        assert_eq!(
            identity_refusal("http://x", "id", "s"),
            Some((IdentityField::Site, words::SITE_NEEDS_HTTPS.get()))
        );
        // The refusal names the field it is about, to be said under it.
        assert_eq!(
            identity_refusal("https://x", "", "s"),
            Some((IdentityField::ClientId, words::NEEDS_CLIENT_ID.get()))
        );
        assert_eq!(
            identity_refusal("https://x", "id", " "),
            Some((IdentityField::Secret, words::NEEDS_SECRET.get()))
        );
        assert_eq!(identity_refusal("https://x", "id", "s"), None);
    }

    #[gpui::test]
    fn a_workspace_menu_opens_that_projects_secrets(cx: &mut TestAppContext) {
        let app = cx.new(|_| AppState::default());
        let project = project_id(7);
        cx.update(|cx| show_repo_secrets(&app, Some(project), cx));
        assert_eq!(
            app.read_with(cx, |app, _| app.view()),
            View::Settings(Route {
                pane: Pane::RepoSecrets,
                project: Some(project),
            })
        );
    }
}
