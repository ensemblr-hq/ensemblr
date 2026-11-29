//! `ssh`'s questions in the app (phase 19 §8.2): a password or passphrase
//! from the keyring when it has one, else a dialog with "Remember in the
//! keychain" ticked; a new host's key in a dialog with `ssh`'s own text and
//! fingerprint; anything else (a second factor) as `ssh` words it, with a
//! field. Closing a dialog without answering refuses, and `ssh` fails the
//! login.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{code, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};

use crate::state::app::AppState;
use crate::state::environments::askpass::{self, Broker, Incoming, PromptKind};
use crate::strings::environments as words;

/// The question being answered; dropped unanswered, it refuses.
struct Waiting(Option<Incoming>);

impl Waiting {
    fn answer(&mut self, answer: Option<String>) {
        if let Some(incoming) = self.0.take() {
            incoming.answer(answer);
        }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.answer(None);
    }
}

/// Starts answering `ssh`'s questions in this window. Does nothing without a
/// daemon to follow (a snapshot, a test).
pub(crate) fn serve(app: &Entity<AppState>, window: &Window, cx: &mut App) {
    let Some(ssh) = app.read(cx).ssh_places() else {
        return;
    };
    let Some(mut requests) = Broker::global(&ssh.folder).and_then(Broker::take_requests) else {
        return;
    };
    let (app, captured) = (app.clone(), window.window_handle());
    cx.spawn(async move |cx| {
        let mut recalls = askpass::Recalls::default();
        while let Some(incoming) = requests.recv().await {
            let recalled = recall(&app, &incoming, &mut recalls, cx).await;
            if let Some(answer) = recalled {
                incoming.answer(Some(answer));
            } else {
                let (app, waiting) = (app.clone(), Rc::new(RefCell::new(Waiting(Some(incoming)))));
                // The Main window may have closed and reopened since.
                let handle = cx
                    .update(|cx| crate::app::main_window(cx))
                    .unwrap_or(captured);
                let _gone = handle.update(cx, move |_, window, cx| ask(&app, waiting, window, cx));
            }
        }
    })
    .detach();
}

/// What the keyring holds for `incoming`, when it is a password or
/// passphrase of an Environment it knows. One it sent just before was
/// refused: it is forgotten, and the user is asked instead.
async fn recall(
    app: &Entity<AppState>,
    incoming: &Incoming,
    recalls: &mut askpass::Recalls,
    cx: &mut gpui::AsyncApp,
) -> Option<String> {
    let env = incoming.context.env?;
    let key = askpass::key_for(&incoming.kind, env)?;
    let io = cx.update(|cx| app.read(cx).ssh_places())?.io;
    let looked_up = key.clone();
    let held = io
        .run(async move {
            let store = askpass::keyring().await?;
            askpass::recalled(&store, &looked_up).await
        })
        .await
        .flatten()?;
    if recalls.may_send(
        &incoming.token,
        incoming.ssh,
        &key,
        std::time::Instant::now(),
    ) {
        return Some(held);
    }
    let running = io.run(async move {
        if let Some(store) = askpass::keyring().await {
            askpass::forget(&store, &key).await;
        }
    });
    cx.spawn(async move |_| {
        let _done = running.await;
    })
    .detach();
    None
}

/// Opens the dialog for `incoming`, for fixtures.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn open(app: &Entity<AppState>, incoming: Incoming, window: &mut Window, cx: &mut App) {
    ask(
        app,
        Rc::new(RefCell::new(Waiting(Some(incoming)))),
        window,
        cx,
    );
}

/// Opens the dialog for the question in `waiting`.
fn ask(app: &Entity<AppState>, waiting: Rc<RefCell<Waiting>>, window: &mut Window, cx: &mut App) {
    let Some((kind, prompt, label, env)) = waiting.borrow().0.as_ref().map(|incoming| {
        (
            incoming.kind.clone(),
            incoming.prompt.clone(),
            incoming.context.label.clone(),
            incoming.context.env,
        )
    }) else {
        return;
    };
    let view =
        cx.new(|cx| PromptView::new(app.clone(), waiting, kind.clone(), prompt, env, window, cx));
    let input = view.read(cx).input.clone();
    let title = match &kind {
        PromptKind::Password => words::password_title(&label),
        PromptKind::Passphrase { file } => words::passphrase_title(file),
        PromptKind::HostKey => words::HOST_KEY_TITLE.get().to_owned(),
        PromptKind::Other => words::OTHER_TITLE.get().to_owned(),
    };
    dialog::open(Kind::Form, Size::Small, window, cx, move |dialog, _, _| {
        let enter = view.downgrade();
        // Enter answers, as Continue does; closing would refuse `ssh`.
        let dialog = dialog.on_ok(move |_, window, cx| {
            let enter = enter.clone();
            window.defer(cx, move |window, cx| {
                let _gone = enter.update(cx, |view, cx| view.enter(window, cx));
            });
            false
        });
        (title.clone().into(), dialog.child(view.clone()))
    });
    if kind != PromptKind::HostKey {
        input.update(cx, |input, cx| input.focus(window, cx));
    }
}

/// One question's dialog.
pub(crate) struct PromptView {
    app: Entity<AppState>,
    waiting: Rc<RefCell<Waiting>>,
    kind: PromptKind,
    prompt: String,
    env: Option<ensemblr_core::EnvironmentId>,
    pub(crate) input: Entity<InputState>,
    remember: bool,
}

impl PromptView {
    fn new(
        app: Entity<AppState>,
        waiting: Rc<RefCell<Waiting>>,
        kind: PromptKind,
        prompt: String,
        env: Option<ensemblr_core::EnvironmentId>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let secret = matches!(kind, PromptKind::Password | PromptKind::Passphrase { .. });
        let hint = match kind {
            PromptKind::Password => words::SECRET_PLACEHOLDER,
            PromptKind::Passphrase { .. } => words::PASSPHRASE_PLACEHOLDER,
            PromptKind::HostKey | PromptKind::Other => words::OTHER_PLACEHOLDER,
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, move || hint)
                .masked(secret)
        });
        Self {
            app,
            waiting,
            kind,
            prompt,
            env,
            input,
            // Ticked, as the module says: an unremembered password is asked
            // again whenever `ssh` logs in anew, after a sleep or a dropped link.
            remember: true,
        }
    }

    /// Sends `answer` to `ssh` and closes the dialog, keeping a secret the
    /// user asked to keep.
    fn finish(&mut self, answer: Option<String>, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let (Some(value), true) = (&answer, self.remember) {
            self.keep(value.clone(), cx);
        }
        self.waiting.borrow_mut().answer(answer);
        window.close_dialog(cx);
    }

    fn keep(&self, value: String, cx: &mut Context<'_, Self>) {
        let Some(env) = self.env else {
            // A dialog left open past its Add's end answers no Add.
            let live = self.waiting.borrow().0.as_ref().is_some_and(|incoming| {
                Broker::running().is_some_and(|broker| broker.is_live(&incoming.token))
            });
            if live {
                askpass::park(self.kind.clone(), value);
            }
            return;
        };
        let (Some(key), Some(ssh)) = (
            askpass::key_for(&self.kind, env),
            self.app.read(cx).ssh_places(),
        ) else {
            return;
        };
        let running = ssh.io.run(async move {
            if let Some(store) = askpass::keyring().await {
                askpass::remember(&store, &key, "Ensemblr SSH", &value).await;
            }
        });
        cx.spawn(async move |_, _| {
            let _done = running.await;
        })
        .detach();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let value = self.input.read(cx).value().to_string();
        self.finish(Some(value), window, cx);
    }

    /// What Enter does: sends the answer typed. A host key is trusted
    /// only by a click on Connect, never by a stray Enter.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.kind != PromptKind::HostKey {
            self.submit(window, cx);
        }
    }
}

impl Render for PromptView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let host_key = self.kind == PromptKind::HostKey;
        let secret = matches!(
            self.kind,
            PromptKind::Password | PromptKind::Passphrase { .. }
        );
        let body = if host_key {
            v_flex()
                .gap_3()
                .child(
                    div()
                        .text_body()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::HOST_KEY_BODY),
                )
                .child(
                    code(self.prompt.trim().to_owned(), cx)
                        .p_3()
                        .rounded_lg()
                        .bg(cx.theme().muted),
                )
        } else {
            v_flex()
                .gap_3()
                .when(!secret, |column| {
                    column.child(code(self.prompt.trim().to_owned(), cx))
                })
                .child(Input::new(&self.input))
                .when(secret, |column| {
                    column
                        .child(
                            Checkbox::new("askpass-remember")
                                .label(words::REMEMBER.get())
                                .checked(self.remember)
                                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                    this.remember = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(note(words::SECRET_NOTE, cx))
                })
        };
        let ok = if host_key {
            Button::new("askpass-ok")
                .dense()
                .primary()
                .label(words::HOST_KEY_OK)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.finish(Some(PromptKind::YES.to_owned()), window, cx);
                }))
        } else {
            Button::new("askpass-ok")
                .dense()
                .primary()
                .label(words::SUBMIT)
                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
        };
        v_flex()
            .debug_selector(|| "environment-askpass".to_owned())
            .gap_4()
            .child(body)
            .child(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("askpass-cancel")
                            .dense()
                            .outline()
                            .label(words::CANCEL)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let answer = host_key.then(|| PromptKind::NO.to_owned());
                                this.finish(answer, window, cx);
                            })),
                    )
                    .child(ok)
                    .children(dialog::footer_mark()),
            )
    }
}
