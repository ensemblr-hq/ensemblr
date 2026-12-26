//! Repository → Secrets: the Infisical link and write-only Secret rows.

use crate::model::View;
use crate::model::settings::{Pane, Route};
use ensemblr_client::integrations::{AccountMatch, LinkOrigin, SecretRow, SecretRowReach};
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_core::settings::Infisical;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::{alert, alert_of, chips, group, note, row, section};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, Div, Entity, Focusable as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::super::pane::PaneContext;
use crate::model::secrets::{RowScope, masked};
use crate::state::secrets::RepoSecrets;
use crate::strings::integrations::secrets as words;

const FIELD: f32 = 260.;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| SecretsPane::new(context, window, cx)).into()
}

struct SecretsPane {
    app: Entity<crate::state::app::AppState>,
    state: Entity<RepoSecrets>,
    project: Option<usize>,
    environment: Option<usize>,
    path: Entity<InputState>,
    /// The path the pane last put in `path`; `None` before the answer.
    path_shown: Option<String>,
    name: Entity<InputState>,
    value: Entity<InputState>,
    _state: Subscription,
}

impl SecretsPane {
    fn new(context: &PaneContext, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let state = cx.new(|cx| RepoSecrets::new(context.app.clone(), context.project, cx));
        let path = cx.new(|cx| InputState::new(window, cx).placeholder("/"));
        let name = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || words::NAME)
        });
        let value = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::VALUE)
                .masked(true)
        });
        let followed = cx.observe_in(&state, window, |this, _, window, cx| {
            this.sync_path(window, cx);
            cx.notify();
        });
        let mut pane = Self {
            app: context.app.clone(),
            state,
            project: None,
            environment: None,
            path,
            path_shown: None,
            name,
            value,
            _state: followed,
        };
        pane.sync_path(window, cx);
        pane
    }

    /// The path the loaded link holds, once the link's answer came.
    fn loaded_path(&self, cx: &App) -> Option<String> {
        let status = self.state.read(cx).link.as_ref()?;
        Some(
            status
                .link
                .as_ref()
                .and_then(|link| link.path.as_deref())
                .unwrap_or("/")
                .to_owned(),
        )
    }

    /// Whether the user left the path field as the pane last filled it.
    fn path_untouched(&self, cx: &App) -> bool {
        untouched(&self.path.read(cx).value(), self.path_shown.as_deref())
    }

    /// Fills an untouched path field with the loaded path: before the
    /// answer, "/" would be saved over the real path, and another
    /// Workspace's answer replaces the last one's.
    fn sync_path(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.path.read(cx).focus_handle(cx).is_focused(window) || !self.path_untouched(cx) {
            return;
        }
        let Some(path) = self.loaded_path(cx) else {
            return;
        };
        if self.path.read(cx).value().as_ref() != path {
            self.path
                .update(cx, |field, cx| field.set_value(&path, window, cx));
        }
        self.path_shown = Some(path);
    }

    fn project_index(&self, state: &RepoSecrets) -> Option<usize> {
        self.project.or_else(|| {
            let link = state.link.as_ref()?.link.as_ref()?;
            state
                .projects
                .iter()
                .position(|project| project.id == link.project_id)
        })
    }

    fn environment_index(&self, state: &RepoSecrets, project: usize) -> Option<usize> {
        self.environment.or_else(|| {
            let link = state.link.as_ref()?.link.as_ref()?;
            state
                .projects
                .get(project)?
                .environments
                .iter()
                .position(|env| env.slug == link.environment)
        })
    }

    fn save(&mut self, cx: &mut Context<'_, Self>) {
        let state = self.state.read(cx);
        let Some(project_index) = self.project_index(state) else {
            return;
        };
        let Some(project) = state.projects.get(project_index) else {
            return;
        };
        let Some(environment_index) = self.environment_index(state, project_index) else {
            return;
        };
        let Some(environment) = project.environments.get(environment_index) else {
            return;
        };
        let Some(account) = state
            .accounts
            .iter()
            .find(|account| account.id == project.account)
        else {
            return;
        };
        // Untouched, the field may not show the answer yet: the answer's
        // path is saved, never a blank field's root.
        let raw_path = if self.path_untouched(cx) {
            let Some(loaded) = self.loaded_path(cx) else {
                return;
            };
            loaded
        } else {
            self.path.read(cx).value().trim().to_owned()
        };
        let path = (!raw_path.is_empty() && raw_path != "/").then_some(raw_path);
        let recursive = state
            .link
            .as_ref()
            .and_then(|status| status.link.as_ref())
            .and_then(|link| link.recursive);
        let link = Infisical {
            project_id: project.id.clone(),
            environment: environment.slug.clone(),
            path,
            recursive,
            site_url: Some(account.site_url.clone()),
            project_name: Some(project.name.clone()),
        };
        // What is saved is the pane's now: the next answer may replace it.
        self.path_shown = Some(self.path.read(cx).value().to_string());
        self.state.update(cx, |state, cx| state.save_link(link, cx));
    }

    /// Writes the typed Secret row into the shown scope, then clears both
    /// fields of `window`. They keep their text when a field is blank or the
    /// pane has nothing to write the scope into. `cx` sends the request.
    fn add_row(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        let value = self.value.read(cx).value().to_string();
        if name.is_empty() || value.is_empty() || self.state.read(cx).selected_scope().is_none() {
            return;
        }
        self.state
            .update(cx, |state, cx| state.set_row(name, value, cx));
        self.name
            .update(cx, |field, cx| field.set_value("", window, cx));
        self.value
            .update(cx, |field, cx| field.set_value("", window, cx));
    }
}

/// The pane's views: the link, its pickers and the rows.
impl SecretsPane {
    fn link_picker(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let chosen = self.project_index(state);
        let shown: SharedString = chosen
            .and_then(|index| state.projects.get(index))
            .map_or_else(
                || words::LINK_PROJECT.into(),
                |project| project.name.clone().into(),
            );
        let picks = state
            .projects
            .iter()
            .enumerate()
            .map(|(index, project)| Pick {
                label: project.name.clone().into(),
                detail: account_label(state, project.account).into(),
                checked: chosen == Some(index),
            })
            .collect();
        let pane = cx.entity().downgrade();
        picker(
            "secrets-link-project",
            shown,
            state.busy,
            picks,
            move |index, _, cx| {
                let _gone = pane.update(cx, |pane, cx| {
                    pane.project = Some(index);
                    pane.environment = None;
                    cx.notify();
                });
            },
        )
        .into_any_element()
    }

    fn environment_picker(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let project = self.project_index(state);
        let chosen = project.and_then(|project| self.environment_index(state, project));
        let environments: &[ensemblr_client::integrations::InfisicalEnvironment] = project
            .and_then(|project| state.projects.get(project))
            .map_or(&[], |project| project.environments.as_slice());
        let shown: SharedString = chosen
            .and_then(|index| environments.get(index))
            .map_or_else(
                || words::LINK_ENVIRONMENT.into(),
                |env| env.name.clone().into(),
            );
        let picks = environments
            .iter()
            .enumerate()
            .map(|(index, environment)| Pick {
                label: environment.name.clone().into(),
                detail: environment.slug.clone().into(),
                checked: chosen == Some(index),
            })
            .collect();
        let pane = cx.entity().downgrade();
        picker(
            "secrets-link-environment",
            shown,
            state.busy,
            picks,
            move |index, _, cx| {
                let _gone = pane.update(cx, |pane, cx| {
                    pane.environment = Some(index);
                    cx.notify();
                });
            },
        )
        .into_any_element()
    }

    fn workspace_picker(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let targets: Vec<_> = state
            .project
            .into_iter()
            .flat_map(|project| {
                state
                    .app()
                    .read(cx)
                    .store()
                    .workspaces()
                    .filter(move |workspace| workspace.project == project)
            })
            .map(|workspace| (workspace.id, workspace.name.as_str().to_owned()))
            .collect();
        let picks = targets
            .iter()
            .map(|(id, name)| Pick {
                label: name.clone().into(),
                detail: SharedString::default(),
                checked: state.workspace == Some(*id),
            })
            .collect();
        let shown: SharedString = targets
            .iter()
            .find(|(id, _)| state.workspace == Some(*id))
            .map_or_else(|| words::WORKSPACE.into(), |(_, name)| name.clone().into());
        let ids: Vec<_> = targets.iter().map(|(id, _)| *id).collect();
        let pane = cx.entity().downgrade();
        picker(
            "secrets-link-workspace",
            shown,
            false,
            picks,
            move |index, window, cx| {
                let Some(workspace) = ids.get(index).copied() else {
                    return;
                };
                // What was picked or typed for the last Workspace isn't this one's.
                let _gone = pane.update(cx, |pane, cx| {
                    pane.project = None;
                    pane.environment = None;
                    pane.path
                        .update(cx, |field, cx| field.set_value("", window, cx));
                    pane.path_shown = Some(String::new());
                    pane.state
                        .update(cx, |state, cx| state.set_workspace(workspace, cx));
                });
            },
        )
        .into_any_element()
    }

    fn account_chooser(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let state = self.state.read(cx);
        let AccountMatch::Ambiguous { accounts } = &state.link.as_ref()?.account else {
            return None;
        };
        let choices: Vec<_> = accounts
            .iter()
            .filter_map(|id| {
                state
                    .accounts
                    .iter()
                    .find(|account| account.id == *id)
                    .map(|account| (*id, account))
            })
            .collect();
        let picks = choices
            .iter()
            .map(|(_, account)| Pick {
                label: account.label.clone().into(),
                detail: account.site_url.clone().into(),
                checked: false,
            })
            .collect();
        let ids: Vec<InfisicalAccountId> = choices.iter().map(|(id, _)| *id).collect();
        let busy = state.busy;
        let target = self.state.clone();
        Some(row(
            words::CHOOSE_IDENTITY,
            Some(words::AMBIGUOUS_IDENTITY.into()),
            picker(
                "secrets-link-account",
                words::CHOOSE_IDENTITY,
                busy,
                picks,
                move |index, _, cx| {
                    if let Some(account) = ids.get(index) {
                        target.update(cx, |state, cx| state.choose_account(*account, cx));
                    }
                },
            )
            .into_any_element(),
            None,
            cx,
        ))
    }

    /// Returns the Secrets link's section: the Workspace written through, the
    /// link's pickers and its buttons, drawn with `cx`.
    ///
    /// Save link is on only when a click saves something: with a Workspace,
    /// a project, an environment and its account.
    fn link_section(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let origin =
            state
                .link
                .as_ref()
                .and_then(|status| status.origin)
                .map(|origin| match origin {
                    LinkOrigin::Committed => words::COMMITTED,
                    LinkOrigin::Detected => words::DETECTED,
                });
        let detected = matches!(
            state.link.as_ref().and_then(|status| status.origin),
            Some(LinkOrigin::Detected)
        );
        let busy = state.busy;
        let no_link = state
            .link
            .as_ref()
            .is_some_and(|status| status.link.is_none());
        let no_projects = state.projects.is_empty();
        let narrowed = state.narrowed.clone();
        let unmatched = state.link.as_ref().is_some_and(|status| {
            status.link.is_some() && matches!(status.account, AccountMatch::None)
        });
        let resolved_names: Vec<String> = state
            .link
            .as_ref()
            .map(|status| status.names.iter().map(|name| masked(name)).collect())
            .unwrap_or_default();
        let dismiss = self.state.clone();
        let save = Button::new("secrets-link-save")
            .primary_action(!busy && !no_projects && self.can_save(cx), cx)
            .dense()
            .label(words::SAVE_LINK)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        let mut rows = vec![
            row(
                words::WORKSPACE,
                state.workspace.is_none().then(no_workspace),
                self.workspace_picker(cx),
                None,
                cx,
            ),
            row(
                words::LINK_PROJECT,
                origin.map(SharedString::from),
                self.link_picker(cx),
                None,
                cx,
            ),
            row(
                words::LINK_ENVIRONMENT,
                None,
                self.environment_picker(cx),
                None,
                cx,
            ),
            row(
                words::LINK_PATH,
                Some(words::LINK_PATH_LINE.into()),
                field(Input::new(&self.path).dense()),
                None,
                cx,
            ),
        ];
        rows.extend(self.account_chooser(cx));
        if !resolved_names.is_empty() {
            rows.push(row(
                words::RESOLVED_NAMES,
                Some(crate::strings::appearance::SECRETS_READ_ONLY.into()),
                chips(&resolved_names, cx).into_any_element(),
                None,
                cx,
            ));
        }
        rows.push(row(
            words::REPO_LINK,
            if detected {
                Some(words::SAVE_DETECTED_LINE.into())
            } else {
                no_link.then(|| SharedString::from(words::NO_LINK))
            },
            h_flex()
                .flex_wrap()
                .gap_2()
                .gap_y_2()
                .when(detected, |controls| {
                    controls.child(
                        Button::new("secrets-link-dismiss")
                            .ghost()
                            .dense()
                            .label(words::DISMISS)
                            .disabled(busy)
                            .on_click(move |_, _, cx| {
                                dismiss.update(cx, RepoSecrets::dismiss_detected);
                            }),
                    )
                })
                .child(save)
                .into_any_element(),
            None,
            cx,
        ));
        let unmatched = unmatched.then(|| no_identity(&self.app, cx));
        link_content(rows, &narrowed, unmatched, cx)
    }

    /// Returns the Secret rows' section: the scope picker, its rows and the
    /// row that adds one, drawn with `cx`. A scope with nothing to write into
    /// says so and can't be added to.
    fn rows_section(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let writable = state.selected_scope().is_some();
        let selected = state.scope;
        let busy = state.busy;
        let secrets = state.shown_rows().to_vec();
        let shown = scope_label(selected);
        let picks = RowScope::ALL
            .iter()
            .map(|scope| Pick {
                label: scope_label(*scope).into(),
                detail: scope_line(*scope).into(),
                checked: *scope == selected,
            })
            .collect();
        let pane = cx.entity().downgrade();
        let scope_picker = picker(
            "secrets-row-scope",
            shown,
            busy,
            picks,
            move |index, _, cx| {
                if let Some(scope) = RowScope::ALL.get(index) {
                    let _gone = pane.update(cx, |pane, cx| {
                        pane.state
                            .update(cx, |state, cx| state.set_scope(*scope, cx));
                    });
                }
            },
        )
        .into_any_element();
        let line = if writable {
            scope_line(selected).into()
        } else {
            no_workspace()
        };
        let mut rows = vec![row(
            crate::strings::appearance::SCOPE,
            Some(line),
            scope_picker,
            None,
            cx,
        )];
        rows.extend(
            secrets
                .iter()
                .enumerate()
                .map(|(index, secret)| secret_row(index, secret, busy, cx)),
        );
        rows.push(row(
            words::ADD,
            Some(words::NAME_REPLACES.into()),
            h_flex()
                .flex_wrap()
                .gap_2()
                .gap_y_2()
                .child(field(Input::new(&self.name).dense()))
                .child(field(Input::new(&self.value).dense()))
                .child(
                    Button::new("secret-row-add")
                        .probe("secret-row-add")
                        .outline()
                        .dense()
                        .label(words::ADD)
                        .disabled(busy || !writable)
                        .on_click(cx.listener(|this, _, window, cx| this.add_row(window, cx))),
                )
                .into_any_element(),
            None,
            cx,
        ));
        section(
            words::SECRET_ROWS.get(),
            Some(words::SECRET_ROWS_LINE.get()),
            group(rows, cx),
            cx,
        )
        .into_any_element()
    }
}

/// The "Only on this Machine" switch of a Secret row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OnlyHere {
    /// Whether it is on.
    on: bool,
    /// Whether turning it off asks first, because it replaces the Fleet's
    /// row of that name.
    asks: bool,
}

/// Returns the switch of a row that reaches `reach`; `None` when there is
/// nothing to share the row with.
fn only_here_switch(reach: SecretRowReach) -> Option<OnlyHere> {
    match reach {
        SecretRowReach::Shared => Some(OnlyHere {
            on: false,
            asks: false,
        }),
        SecretRowReach::OnlyHere { covers_shared } => Some(OnlyHere {
            on: true,
            asks: covers_shared,
        }),
        SecretRowReach::Alone => None,
    }
}

/// Returns the Settings row of `secret`, the `index`th shown: how far it
/// goes, its switch and Delete, both off while `busy`. `cx` sends their
/// requests and styles the row.
fn secret_row(
    index: usize,
    secret: &SecretRow,
    busy: bool,
    cx: &mut Context<'_, SecretsPane>,
) -> AnyElement {
    let shared = secret.reach == SecretRowReach::Shared;
    let line = match secret.reach {
        SecretRowReach::Shared => words::STORED_SHARED,
        SecretRowReach::OnlyHere { .. } => words::STORED_ONLY_HERE,
        SecretRowReach::Alone => words::STORED_HERE,
    };
    let pane = cx.entity().downgrade();
    let switch = only_here_switch(secret.reach).map(|switch| {
        let (pane, name) = (pane.clone(), secret.name.clone());
        Switch::new(SharedString::from(format!("secret-only-here-{index}")))
            .checked(switch.on)
            .disabled(busy)
            .label(words::ONLY_HERE.get())
            .on_click(move |on, window, cx| {
                let (pane, name, on) = (pane.clone(), name.clone(), *on);
                if !on && switch.asks {
                    confirm_share(pane, name, window, cx);
                } else {
                    let _gone = pane.update(cx, |pane, cx| {
                        pane.state
                            .update(cx, |state, cx| state.share_row(name, on, cx));
                    });
                }
            })
    });
    let name = secret.name.clone();
    let delete = Button::new(SharedString::from(format!("secret-delete-{index}")))
        .ghost()
        .dense()
        .label(words::DELETE)
        .disabled(busy)
        .on_click(move |_, window, cx| {
            let (pane, doomed) = (pane.clone(), name.clone());
            ensemblr_ui::dialog::confirm(
                ensemblr_ui::dialog::Question {
                    title: words::delete_question(&masked(&name)).into(),
                    description: if shared {
                        words::DELETE_LINE_FLEET.into()
                    } else {
                        words::DELETE_LINE.into()
                    },
                    ok: words::DELETE.into(),
                    variant: ButtonVariant::Danger,
                },
                move |cx| {
                    let _gone = pane.update(cx, |pane, cx| {
                        pane.state
                            .update(cx, |state, cx| state.delete_row(doomed.clone(), cx));
                    });
                },
                window,
                cx,
            );
        });
    row(
        masked(&secret.name),
        Some(line.into()),
        h_flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap_3()
            .gap_y_2()
            .children(switch)
            .child(delete)
            .into_any_element(),
        None,
        cx,
    )
}

/// Asks in `window` before the marked row `name` of `pane` replaces the
/// Fleet's row of that name, then shares it. `cx` opens the dialog.
fn confirm_share(
    pane: gpui::WeakEntity<SecretsPane>,
    name: String,
    window: &mut Window,
    cx: &mut App,
) {
    ensemblr_ui::dialog::confirm(
        ensemblr_ui::dialog::Question {
            title: words::share_question(&masked(&name)).into(),
            description: words::SHARE_LINE.into(),
            ok: words::SHARE_OK.into(),
            variant: ButtonVariant::Danger,
        },
        move |cx| {
            let _gone = pane.update(cx, |pane, cx| {
                pane.state
                    .update(cx, |state, cx| state.share_row(name.clone(), false, cx));
            });
        },
        window,
        cx,
    );
}

/// Returns a warning notice saying `notice`, with `trailing`, its buttons,
/// at its right, drawn in `cx`'s theme. The buttons overhang the text's line,
/// so the icon stays level with it.
pub(crate) fn trailing_notice(notice: impl IntoElement, trailing: Div, cx: &App) -> AnyElement {
    alert_of(
        IconName::Info,
        cx.theme().warning,
        h_flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().min_w_0().child(notice))
            .child(trailing.my_neg_1()),
        cx,
    )
}

/// The link no Machine Identity here can read, and where one is added: back
/// in Repository, the picked Project stays.
fn no_identity(app: &Entity<crate::state::app::AppState>, cx: &App) -> AnyElement {
    let app = app.clone();
    trailing_notice(
        words::NO_IDENTITY,
        div().child(
            Button::new("secrets-add-identity")
                .ghost()
                .dense()
                .label(words::ADD_IDENTITY)
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| {
                        let route = Route::opened_from(app.view(), Pane::Integrations);
                        app.show(View::Settings(route), cx);
                    });
                }),
        ),
        cx,
    )
}

fn link_content(
    rows: Vec<AnyElement>,
    narrowed: &[ensemblr_client::integrations::InfisicalNarrowed],
    unmatched: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let failures = narrowed.iter().map(|narrowed| {
        alert(
            IconName::CircleX,
            cx.theme().danger,
            words::narrowed(narrowed),
            cx,
        )
    });
    section(
        words::REPO_LINK.get(),
        Some(words::REPO_LINK_LINE.get()),
        v_flex()
            .gap_2()
            .children(failures)
            .children(unmatched)
            .child(group(rows, cx)),
        cx,
    )
    .into_any_element()
}

impl Render for SecretsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        if state.project.is_none() {
            return v_flex()
                .child(note(words::CHOOSE_PROJECT, cx))
                .into_any_element();
        }
        let failure = state
            .shown_failure()
            .map(|failure| alert(IconName::CircleX, cx.theme().danger, failure.clone(), cx));
        v_flex()
            .gap_6()
            .children(failure)
            .child(self.link_section(cx))
            .child(self.rows_section(cx))
            .into_any_element()
    }
}

fn field(input: impl IntoElement) -> AnyElement {
    div()
        .w(gpui::px(FIELD))
        .max_w_full()
        .child(input)
        .into_any_element()
}

/// Returns the line that says there is no Workspace to write to.
fn no_workspace() -> SharedString {
    crate::strings::repo_settings::NO_WORKSPACE_TITLE
        .get()
        .into()
}

fn account_label(state: &RepoSecrets, id: InfisicalAccountId) -> String {
    state
        .accounts
        .iter()
        .find(|account| account.id == id)
        .map_or_else(
            || words::UNKNOWN_IDENTITY.get().to_owned(),
            |account| account.label.clone(),
        )
}

fn scope_label(scope: RowScope) -> &'static str {
    match scope {
        RowScope::App => words::APP_SCOPE.get(),
        RowScope::Repository => words::REPOSITORY_SCOPE.get(),
        RowScope::Workspace => words::WORKSPACE_SCOPE.get(),
    }
}

fn scope_line(scope: RowScope) -> &'static str {
    match scope {
        RowScope::App => words::SCOPE_EVERYWHERE.get(),
        RowScope::Repository => words::SCOPE_PROJECT.get(),
        RowScope::Workspace => words::SCOPE_WORKSPACE.get(),
    }
}

impl SecretsPane {
    /// Whether Save link has a Workspace to write through, and a project, an
    /// environment and its account to save.
    fn can_save(&self, cx: &App) -> bool {
        let state = self.state.read(cx);
        let project = state.workspace.and(self.project_index(state));
        project.is_some_and(|project| {
            self.environment_index(state, project).is_some()
                && state.projects.get(project).is_some_and(|chosen| {
                    state
                        .accounts
                        .iter()
                        .any(|account| account.id == chosen.account)
                })
        })
    }
}

/// Whether a field holding `value` is as the pane last filled it with
/// `shown`; before any fill, only an empty one is.
fn untouched(value: &str, shown: Option<&str>) -> bool {
    shown.map_or(value.is_empty(), |shown| value == shown)
}

#[cfg(test)]
mod tests {
    /// Returns the Secrets pane of a Project that has no Workspace, in a new
    /// window of `cx`, after the fake daemon and the I/O runtime behind it,
    /// which the caller keeps alive, and before the window's context.
    fn open_pane(
        cx: &mut gpui::TestAppContext,
    ) -> (
        (
            crate::state::fake_daemon::FakeDaemon,
            tokio::runtime::Runtime,
        ),
        gpui::Entity<super::SecretsPane>,
        &mut gpui::VisualTestContext,
    ) {
        use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
        use gpui::AppContext as _;
        use serde_json::json;
        FakeDaemon::allow(cx);
        let fake = FakeDaemon::start(|request| {
            if request["type"] == "subscribe_workspaces" {
                subscribed(
                    &json!([crate::model::workspaces::testing::project(1, "repo")]),
                    &json!([]),
                )
            } else {
                done()
            }
        });
        let runtime = crate::runtime::start().expect("runtime");
        let io = crate::runtime::Io::new(runtime.handle().clone());
        let app = cx.new(|cx| {
            crate::state::app::AppState::connect(
                &io,
                crate::state::app::tests::places(fake.socket()),
                cx,
            )
        });
        wait_until(cx, |cx| app.read_with(cx, |app, _| app.client().is_some()));
        cx.update(ensemblr_ui::theme::init);
        let mut pane = None;
        let (_, window) = cx.add_window_view(|window, cx| {
            let context = super::PaneContext {
                app: app.clone(),
                project: Some(crate::model::workspaces::testing::project_id(1)),
                scroll: gpui::ScrollHandle::new(),
                config: None,
            };
            let view = cx.new(|cx| super::SecretsPane::new(&context, window, cx));
            pane = Some(view.clone());
            gpui_component::Root::new(view, window, cx)
        });
        ((fake, runtime), pane.expect("pane"), window)
    }

    #[gpui::test]
    fn add_keeps_a_secret_the_shown_scope_cannot_take(cx: &mut gpui::TestAppContext) {
        let (_daemon, pane, window) = open_pane(cx);
        let kept = window.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                pane.state.update(cx, |state, cx| {
                    state.set_scope(super::RowScope::Workspace, cx);
                });
                pane.name
                    .update(cx, |field, cx| field.set_value("TOKEN", window, cx));
                pane.value
                    .update(cx, |field, cx| field.set_value("hunter2", window, cx));
                pane.add_row(window, cx);
                (pane.name.read(cx).value(), pane.value.read(cx).value())
            })
        });
        assert_eq!(kept, ("TOKEN".into(), "hunter2".into()));
    }

    #[gpui::test]
    fn save_link_needs_a_workspace_to_write_to(cx: &mut gpui::TestAppContext) {
        use ensemblr_client::integrations::{
            InfisicalAccountInfo, InfisicalEnvironment, InfisicalProject,
        };
        let (_daemon, pane, window) = open_pane(cx);
        let account =
            ensemblr_core::integrations::InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(5));
        let can_save = window.update(|_, cx| {
            pane.update(cx, |pane, cx| {
                pane.state.update(cx, |state, _| {
                    state.accounts = vec![InfisicalAccountInfo {
                        id: account,
                        label: "Production".to_owned(),
                        site_url: "https://app.infisical.com".to_owned(),
                        client_id: "identity".to_owned(),
                        checked_at: None,
                        problem: None,
                    }];
                    state.projects = vec![InfisicalProject {
                        account,
                        id: "project-web".to_owned(),
                        name: "Web".to_owned(),
                        environments: vec![InfisicalEnvironment {
                            slug: "prod".to_owned(),
                            name: "Production".to_owned(),
                        }],
                    }];
                });
                (pane.project, pane.environment) = (Some(0), Some(0));
                let without = pane.can_save(cx);
                pane.state.update(cx, |state, _| {
                    state.workspace = Some(crate::model::workspaces::testing::workspace_id(2));
                });
                (without, pane.can_save(cx))
            })
        });
        assert_eq!(can_save, (false, true));
    }

    #[gpui::test]
    fn overwriting_a_fleet_secret_requires_the_guarded_button(cx: &mut gpui::TestAppContext) {
        use crate::state::fake_daemon::wait_until;
        let ((fake, _runtime), pane, window) = open_pane(cx);
        for explicit in [false, true] {
            window.update(|window, cx| {
                super::confirm_share(pane.downgrade(), "TOKEN".into(), window, cx);
            });
            window.run_until_parked();
            window.update(|window, cx| window.draw(cx).clear(cx));
            if explicit {
                window.simulate_keystrokes("tab");
            }
            let keystroke = gpui::Keystroke::parse("enter").expect("Enter");
            window.simulate_event(gpui::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            window.simulate_event(gpui::KeyUpEvent { keystroke });
            window.run_until_parked();
            if explicit {
                wait_until(window, |_| {
                    fake.requests("integrations")
                        .iter()
                        .any(|r| r["integrations"] == "share_secret_row")
                });
            } else {
                assert!(
                    !fake
                        .requests("integrations")
                        .iter()
                        .any(|r| r["integrations"] == "share_secret_row")
                );
                assert!(!window.update(gpui_component::WindowExt::has_active_dialog));
            }
        }
    }

    #[test]
    fn a_row_with_nothing_to_share_with_shows_no_switch() {
        assert_eq!(super::only_here_switch(super::SecretRowReach::Alone), None);
    }

    #[test]
    fn sharing_a_marked_row_asks_when_the_fleet_has_that_name() {
        let asks = |covers_shared| {
            super::only_here_switch(super::SecretRowReach::OnlyHere { covers_shared })
                .map(|switch| (switch.on, switch.asks))
        };
        assert_eq!(asks(true), Some((true, true)));
        assert_eq!(asks(false), Some((true, false)));
    }

    use super::untouched;

    #[test]
    fn a_path_field_is_untouched_only_as_the_pane_filled_it() {
        assert!(untouched("", None), "blank before the answer");
        assert!(!untouched("/payments", None), "typed before the answer");
        assert!(untouched("/payments", Some("/payments")));
        assert!(!untouched("/support", Some("/payments")));
    }
}
