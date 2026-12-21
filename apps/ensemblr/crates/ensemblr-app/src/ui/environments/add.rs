//! The Add Environment dialog (phase 19 §8.1): host, user, port, key file and
//! an Advanced disclosure with the remote command. Connect dials; a good
//! answer shows the Machine's name and version, and Add keeps the entry. A
//! failure shows `ssh`'s words in place, verbatim.

use std::path::PathBuf;

use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{alert, code, note};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, PathPromptOptions, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme as _, Icon, IconName, WindowExt as _, h_flex, v_flex};

use crate::model::environment::SavedEnvironment;
use crate::state::app::AppState;
use crate::state::environments::add::{AddForm, AddProblem, Adding, Draft, Found, Progress};
use crate::state::environments::askpass;
use crate::strings::environments as words;

/// The port field's width.
const PORT_WIDTH: f32 = 96.;

/// Opens the dialog. With `editing`, it shows that saved entry and replaces
/// it.
pub(crate) fn open(
    app: &Entity<AppState>,
    editing: Option<(usize, SavedEnvironment)>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<AddView> {
    let view = cx.new(|cx| AddView::new(app.clone(), editing, window, cx));
    let host = view.read(cx).host.clone();
    let view_out = view.clone();
    dialog::open(
        Kind::Form,
        Size::Medium,
        window,
        cx,
        move |dialog, _, cx| {
            let title = if view.read(cx).editing.is_some() {
                words::EDIT_TITLE
            } else {
                words::ADD_TITLE
            };
            let enter = view.downgrade();
            // Enter does what the main button does; the dialog stays open,
            // and Add closes it itself once it has kept the entry.
            let dialog = dialog.on_ok(move |_, window, cx| {
                let enter = enter.clone();
                window.defer(cx, move |window, cx| {
                    let _gone = enter.update(cx, |view, cx| view.enter(window, cx));
                });
                false
            });
            (title.into(), dialog.child(view.clone()))
        },
    );
    host.update(cx, |input, cx| input.focus(window, cx));
    view_out
}

/// What the dialog shows and holds.
pub(crate) struct AddView {
    app: Entity<AppState>,
    pub(crate) adding: Entity<Adding>,
    pub(crate) host: Entity<InputState>,
    user: Entity<InputState>,
    port: Entity<InputState>,
    command: Entity<InputState>,
    key: Option<PathBuf>,
    advanced: bool,
    problem: Option<AddProblem>,
    /// The entry being edited, by its place in the list.
    pub(crate) editing: Option<(usize, SavedEnvironment)>,
    /// What was dialed last, for Add to keep.
    dialed: Option<Draft>,
    _adding: Subscription,
}

impl AddView {
    pub(crate) fn new(
        app: Entity<AppState>,
        editing: Option<(usize, SavedEnvironment)>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let form = editing
            .as_ref()
            .map(|(_, saved)| AddForm::of(saved))
            .unwrap_or_default();
        let field = |window: &mut Window,
                     cx: &mut Context<'_, Self>,
                     text: &str,
                     hint: ensemblr_lang::Msg| {
            let text = text.to_owned();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder_following(window, cx, move || hint)
                    .default_value(text)
            })
        };
        let host = field(window, cx, &form.host, words::FIELD_HOST_PLACEHOLDER);
        let user = field(window, cx, &form.user, words::FIELD_OPTIONAL);
        let port = field(window, cx, &form.port, words::FIELD_OPTIONAL);
        let command = field(window, cx, &form.command, words::FIELD_OPTIONAL);
        let adding = cx.new(|_| Adding::new());
        let subscription = cx.observe(&adding, |_, _, cx| cx.notify());
        Self {
            app,
            adding,
            host,
            user,
            port,
            command,
            advanced: !form.command.is_empty(),
            key: form.key,
            problem: None,
            editing,
            dialed: None,
            _adding: subscription,
        }
    }

    fn value(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().to_string()
    }

    /// What the fields hold.
    pub(crate) fn form(&self, cx: &App) -> AddForm {
        AddForm {
            host: Self::value(&self.host, cx),
            user: Self::value(&self.user, cx),
            port: Self::value(&self.port, cx),
            key: self.key.clone(),
            command: Self::value(&self.command, cx),
        }
    }

    /// Dials what the fields say; a field that can't be dialed says why.
    pub(crate) fn connect(&mut self, cx: &mut Context<'_, Self>) {
        match self.form(cx).draft() {
            Err(problem) => self.problem = Some(problem),
            Ok(draft) => {
                self.problem = None;
                self.dialed = Some(draft.clone());
                let app = self.app.clone();
                self.adding
                    .update(cx, |adding, cx| adding.connect(&app, draft, cx));
            }
        }
        cx.notify();
    }

    /// What Enter does: the main button's action. Connect, or Try again,
    /// before a connection; Add once one is found; nothing while dialing.
    pub(crate) fn enter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let progress = self.adding.read(cx).progress.clone();
        match progress {
            Progress::Connected(_) => self.save(window, cx),
            Progress::Dialing => {}
            Progress::Idle | Progress::Failed(_) => self.connect(cx),
        }
    }

    /// Keeps the entry the connection found, and closes the dialog.
    pub(crate) fn save(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (Progress::Connected(found), Some(draft)) =
            (self.adding.read(cx).progress.clone(), self.dialed.clone())
        else {
            return;
        };
        // The fields changed since the dial: dial what they hold now.
        if self.form(cx).draft().ok().as_ref() != Some(&draft) {
            self.connect(cx);
            return;
        }
        // Editing keeps the Fleet entry the Environment already had, unless
        // the probe found another Environment.
        let fleet = self
            .editing
            .as_ref()
            .filter(|(_, entry)| entry.id == found.id)
            .and_then(|(_, entry)| entry.fleet.clone());
        let saved = SavedEnvironment {
            fleet,
            ..SavedEnvironment::over_ssh(
                found.id,
                found.machine.clone(),
                draft.target,
                draft.command,
            )
        };
        let editing = self.editing.as_ref().map(|(index, _)| *index);
        self.app.update(cx, |app, cx| match editing {
            Some(index) => app.edit_environment(index, &saved, cx),
            None => app.add_environment(&saved, cx),
        });
        self.keep_answers(found.id, cx);
        window.close_dialog(cx);
    }

    /// Secrets the user asked to keep while connecting, now that the
    /// Environment has an id to key them by.
    fn keep_answers(&self, env: ensemblr_core::EnvironmentId, cx: &mut Context<'_, Self>) {
        let parked = askpass::take_parked();
        let Some(ssh) = self.app.read(cx).ssh_places() else {
            return;
        };
        if parked.is_empty() {
            return;
        }
        let running = ssh.io.run(async move {
            let Some(store) = askpass::keyring().await else {
                return;
            };
            for (kind, value) in parked {
                if let Some(key) = askpass::key_for(&kind, env) {
                    askpass::remember(&store, &key, "Ensemblr SSH", &value).await;
                }
            }
        });
        cx.spawn(async move |_, _| {
            let _done = running.await;
        })
        .detach();
    }

    fn choose_key(window: &mut Window, cx: &mut Context<'_, Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(words::FIELD_KEY.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.key = paths.into_iter().next();
                cx.notify();
            });
        })
        .detach();
    }

    /// Returns the private key's field, the key chosen and the buttons that
    /// choose or clear it, their clicks handled through `cx`.
    fn key_row(&self, cx: &mut Context<'_, Self>) -> gpui::Div {
        let shown = self.key.as_ref().map_or_else(
            || {
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::KEY_NONE)
            },
            |path| code(path.display().to_string(), cx).truncate().min_w_0(),
        );
        let clear = self.key.is_some().then(|| {
            Button::new("add-key-clear")
                .dense()
                .ghost()
                .icon(IconName::Close)
                .tip(words::KEY_CLEAR_TIP)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.key = None;
                    cx.notify();
                }))
        });
        crate::ui::field_fault::labelled(
            words::FIELD_KEY.get(),
            h_flex()
                .gap_2()
                .items_center()
                .child(div().flex_1().min_w_0().child(shown))
                .children(clear)
                .child(
                    Button::new("add-key-choose")
                        .dense()
                        .outline()
                        .label(words::KEY_CHOOSE)
                        .on_click(cx.listener(|_, _, window, cx| Self::choose_key(window, cx))),
                ),
            cx,
        )
    }

    /// Returns the Advanced toggle and, when open, the fields under it, their
    /// clicks handled through `cx`.
    fn advanced(&self, cx: &mut Context<'_, Self>) -> gpui::Div {
        let open = self.advanced;
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .id("add-advanced")
                    .gap_1()
                    .items_center()
                    .cursor_pointer()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    }))
                    .child(words::ADVANCED)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.advanced = !this.advanced;
                        cx.notify();
                    })),
            )
            .when(open, |column| {
                column
                    .child(crate::ui::field_fault::labelled(
                        words::FIELD_COMMAND.get(),
                        Input::new(&self.command),
                        cx,
                    ))
                    .child(note(words::FIELD_COMMAND_NOTE, cx))
            })
    }

    /// What happened to the last dial, in place.
    fn result(&self, cx: &App) -> Option<gpui::AnyElement> {
        match &self.adding.read(cx).progress {
            Progress::Idle => self.problem.map(|problem| {
                alert(
                    IconName::TriangleAlert,
                    ensemblr_ui::theme::hues(cx).failed,
                    problem.text(),
                    cx,
                )
            }),
            Progress::Dialing => Some(
                h_flex()
                    .gap_2()
                    .items_center()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(crate::ui::status_mark::busy_glyph(cx))
                    .child(words::CONNECTING)
                    .into_any_element(),
            ),
            Progress::Failed(failure) => Some(
                v_flex()
                    .debug_selector(|| "environment-add-failed".to_owned())
                    .gap_2()
                    .child(alert(
                        IconName::TriangleAlert,
                        ensemblr_ui::theme::hues(cx).failed,
                        failure.headline.clone(),
                        cx,
                    ))
                    .when(!failure.detail.is_empty(), |column| {
                        column.child(
                            code(SharedString::from(failure.detail.clone()), cx)
                                .p_3()
                                .rounded_lg()
                                .bg(cx.theme().muted)
                                .text_color(cx.theme().muted_foreground),
                        )
                    })
                    .into_any_element(),
            ),
            Progress::Connected(Found {
                machine, version, ..
            }) => Some(alert(
                IconName::Check,
                ensemblr_ui::theme::hues(cx).finished,
                words::connected_line(machine, version),
                cx,
            )),
        }
    }

    fn buttons(&self, cx: &mut Context<'_, Self>) -> gpui::Div {
        let progress = self.adding.read(cx).progress.clone();
        let cancel = Button::new("add-cancel")
            .dense()
            .outline()
            .label(words::CANCEL)
            .on_click(|_, window, cx| window.close_dialog(cx));
        let main = match progress {
            Progress::Connected(_) => Button::new("add-save")
                .dense()
                .primary()
                .label(if self.editing.is_some() {
                    words::SAVE_EDIT
                } else {
                    words::SAVE
                })
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx))),
            Progress::Dialing => Button::new("add-connect")
                .dense()
                .primary()
                .label(words::CONNECTING)
                .loading(true),
            Progress::Idle | Progress::Failed(_) => Button::new("add-connect")
                .dense()
                .primary()
                .label(if matches!(progress, Progress::Failed(_)) {
                    words::TRY_AGAIN
                } else {
                    words::CONNECT
                })
                .on_click(cx.listener(|this, _, _, cx| this.connect(cx))),
        };
        h_flex()
            .w_full()
            .justify_end()
            .gap_2()
            .child(cancel)
            .child(main)
            .children(dialog::footer_mark())
    }
}

impl Render for AddView {
    /// Returns the dialog's body: the fields, what the last dial found and the
    /// buttons, drawn through `cx`.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .debug_selector(|| "environment-add".to_owned())
            .gap_4()
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::ADD_BODY),
            )
            .child(crate::ui::field_fault::labelled(
                words::FIELD_HOST.get(),
                Input::new(&self.host),
                cx,
            ))
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(crate::ui::field_fault::labelled(
                                words::FIELD_USER.get(),
                                Input::new(&self.user),
                                cx,
                            )),
                    )
                    .child(div().w(px(PORT_WIDTH)).flex_none().child(
                        crate::ui::field_fault::labelled(
                            words::FIELD_PORT.get(),
                            Input::new(&self.port),
                            cx,
                        ),
                    )),
            )
            .child(self.key_row(cx))
            .child(self.advanced(cx))
            .children(self.result(cx))
            .child(self.buttons(cx))
    }
}

#[cfg(test)]
mod tests;
