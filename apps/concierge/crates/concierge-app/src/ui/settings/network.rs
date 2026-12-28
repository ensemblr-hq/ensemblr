//! The Network pane of Settings: the hosts Tasks and Runs below Home
//! access may reach (ADR 0017, ADR 0048). The built-in hosts show read-only
//! as chips; the user's own hosts and each MCP server's take a field to add
//! one and a button to remove each. A host added or removed saves at once.
//! A file the daemon can't change shows read-only with where it comes
//! from, and one it can't read shows its error with a way to open it.

mod hosts;
mod pictures;

use std::collections::HashMap;
use std::path::PathBuf;

use concierge_client::NetworkSettings;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use self::hosts::{Adder, adder, empty_row, host_row, remove_button, server_header};
use super::parts::sections;
use super::parts::{alert, chips, code, fact, group, note_with_code, section};
use crate::model::grants::HELD_BACK;
use crate::model::network::{
    BUILT_IN_LINE, HostList, LOCALHOST_NOTE, PLACEHOLDER, PORTS_NOTE, PROBLEM_NOTE, REFUSED_LINE,
    SERVERS_LINE, YOUR_HOSTS_LINE, editable, shown_path,
};
use crate::model::status::Connection;
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::state::media::MediaSettingsModel;
use crate::state::network::NetworkModel;
use crate::state::value::Setting as _;
use crate::ui::parts::muted;
use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;

/// The pane.
pub(crate) struct NetworkPane {
    model: Entity<NetworkModel>,
    /// *Load images from the web* (ADR 0132).
    media: Entity<MediaSettingsModel>,
    /// Each editable list's field, made the first time the list shows.
    fields: HashMap<HostList, Entity<InputState>>,
    /// The user's home, to show paths under it from `~`.
    home: Option<PathBuf>,
    subscriptions: Vec<Subscription>,
}

impl NetworkPane {
    /// The model of the Pictures section's switch.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(super) const fn media(&self) -> &Entity<MediaSettingsModel> {
        &self.media
    }

    pub(crate) fn new(
        model: Entity<NetworkModel>,
        media: Entity<MediaSettingsModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        // The fields follow the drafts, so a host that was added leaves its
        // field empty.
        let subscriptions = vec![
            cx.observe_in(&model, window, |this, _, window, cx| {
                this.show_drafts(window, cx);
                cx.notify();
            }),
            cx.observe(&media, |_, _, cx| cx.notify()),
        ];
        Self {
            model,
            media,
            fields: HashMap::new(),
            home: std::env::var_os("HOME").map(PathBuf::from),
            subscriptions,
        }
    }

    /// Puts each draft into its field, in `window`, where the two differ.
    /// `cx` reads the drafts and redraws the fields.
    fn show_drafts(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        for (list, field) in &self.fields {
            let draft = self.model.read(cx).draft(list).to_owned();
            if field.read(cx).value() != draft.as_str() {
                field.update(cx, |field, cx| field.set_value(draft, window, cx));
            }
        }
    }

    /// Makes the field for each list in `settings` that doesn't have one.
    fn make_fields(
        &mut self,
        settings: &NetworkSettings,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let lists = std::iter::once(HostList::Allow).chain(
            settings
                .servers
                .iter()
                .map(|server| HostList::Server(server.name.clone())),
        );
        for list in lists {
            if self.fields.contains_key(&list) {
                continue;
            }
            let draft = self.model.read(cx).draft(&list).to_owned();
            let field = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder_following(window, cx, || PLACEHOLDER)
                    .default_value(draft)
            });
            let followed = list.clone();
            self.subscriptions.push(cx.subscribe_in(
                &field,
                window,
                move |this, field, event: &InputEvent, _, cx| match event {
                    InputEvent::Change => {
                        let text = field.read(cx).value().to_string();
                        let list = followed.clone();
                        this.model
                            .update(cx, |model, cx| model.set_draft(list, text, cx));
                    }
                    InputEvent::PressEnter { .. } => {
                        this.model
                            .update(cx, |model, cx| model.add_draft(&followed, cx));
                    }
                    InputEvent::Focus | InputEvent::Blur => {}
                },
            ));
            self.fields.insert(list, field);
        }
    }

    /// The hosts a Task's proxy refused, each with a way to add it.
    fn refused_section(&self, locked: bool, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let suggestions = self.model.read(cx).suggestions(cx);
        if suggestions.is_empty() {
            return None;
        }
        let rows = suggestions
            .into_iter()
            .map(|host| {
                let model = self.model.downgrade();
                let added = host.clone();
                let button = Button::new(gpui::SharedString::from(format!("add-refused-{host}")))
                    .dense()
                    .outline()
                    .label(msg("settings-network-add"))
                    .disabled(locked)
                    .on_click(move |_, _, cx| {
                        let _gone = model.update(cx, |model, cx| {
                            model.add(&HostList::Allow, &added, cx);
                        });
                    });
                host_row(&host, Some(button.into_any_element()), cx)
            })
            .collect();
        let app = self.model.read(cx).app().downgrade();
        // A button in a stretched box centres itself, so it sits in a row.
        // The ghost button's own padding plus this lines its word up with
        // the rows' words.
        let body = v_flex().gap_2().child(group(rows, cx)).child(
            h_flex().pl_2().child(
                Button::new("dismiss-refused")
                    .dense()
                    .ghost()
                    .label(msg("settings-network-dismiss"))
                    .on_click(move |_, _, cx| {
                        let _gone = app.update(cx, AppState::dismiss_refused_hosts);
                    }),
            ),
        );
        Some(
            section(
                msg("settings-network-refused-title").get(),
                Some(REFUSED_LINE.get()),
                body,
                cx,
            )
            .into_any_element(),
        )
    }

    /// The rows of `list`'s hosts and, when the file can be changed, its
    /// field.
    fn list_rows(
        &self,
        settings: &NetworkSettings,
        list: &HostList,
        locked: bool,
        localhost_note: Option<Msg>,
        cx: &Context<'_, Self>,
    ) -> Vec<AnyElement> {
        let can_edit = editable(settings);
        let mut rows: Vec<AnyElement> = list
            .hosts(settings)
            .iter()
            .map(|host| {
                let control = can_edit.then(|| {
                    let model = self.model.downgrade();
                    let (list, removed) = (list.clone(), host.clone());
                    remove_button(&list.clone(), host, locked, move |_, cx| {
                        let _gone = model.update(cx, |model, cx| model.remove(&list, &removed, cx));
                    })
                });
                host_row(host, control, cx)
            })
            .collect();
        if rows.is_empty() {
            rows.push(empty_row(
                if can_edit {
                    msg("settings-network-none-yet")
                } else {
                    msg("settings-network-none")
                },
                cx,
            ));
        }
        if can_edit && let Some(input) = self.fields.get(list) {
            let model = self.model.downgrade();
            let added = list.clone();
            rows.push(adder(
                Adder {
                    list,
                    input,
                    entry: self.model.read(cx).entry(list),
                    locked,
                    localhost_note,
                },
                move |_, cx| {
                    let _gone = model.update(cx, |model, cx| model.add_draft(&added, cx));
                },
                cx,
            ));
        }
        rows
    }

    /// The section of the hosts the user allows.
    fn your_hosts(
        &self,
        settings: &NetworkSettings,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let rows = self.list_rows(settings, &HostList::Allow, locked, Some(LOCALHOST_NOTE), cx);
        section(
            msg("settings-network-your-hosts-title").get(),
            Some(YOUR_HOSTS_LINE.get()),
            group(rows, cx),
            cx,
        )
        .into_any_element()
    }

    /// One group of hosts for each Connector that has its own.
    fn servers(
        &self,
        settings: &NetworkSettings,
        locked: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        if settings.servers.is_empty() {
            return None;
        }
        let groups = settings.servers.iter().map(|server| {
            let list = HostList::Server(server.name.clone());
            let header = server_header(
                &server.name,
                &server.read,
                &server.write,
                self.home.as_deref(),
                cx,
            );
            let rows = std::iter::once(header)
                .chain(self.list_rows(settings, &list, locked, None, cx))
                .collect();
            group(rows, cx)
        });
        let body = v_flex()
            .gap_3()
            .children(groups)
            .children(editable(settings).then(|| note_with_code(&LOCALHOST_NOTE, cx).px_4()));
        Some(
            section(
                msg("settings-network-connectors-title").get(),
                Some(SERVERS_LINE.get()),
                body,
                cx,
            )
            .into_any_element(),
        )
    }

    /// The hosts that are always allowed.
    fn built_in(settings: &NetworkSettings, cx: &Context<'_, Self>) -> AnyElement {
        let rows = vec![
            fact(
                msg("settings-network-every-level"),
                chips(&settings.claude_hosts, cx),
                cx,
            ),
            fact(
                msg("settings-network-folder-access-adds"),
                chips(&settings.folder_access_hosts, cx),
                cx,
            ),
        ];
        section(
            msg("settings-network-built-in-title").get(),
            Some(BUILT_IN_LINE.get()),
            group(rows, cx),
            cx,
        )
        .into_any_element()
    }

    /// Why the file can't be changed and where it comes from.
    fn read_only(&self, settings: &NetworkSettings, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let reason = settings.read_only.clone()?;
        let home = self.home.as_deref();
        let mut facts = Vec::new();
        if let Some(file) = &settings.file {
            facts.push(fact(
                msg("settings-network-file"),
                code(shown_path(file, home), cx),
                cx,
            ));
        }
        if let Some(link) = &settings.link {
            facts.push(fact(
                msg("settings-network-links-to"),
                code(shown_path(link, home), cx),
                cx,
            ));
        }
        Some(
            v_flex()
                .gap_3()
                .child(alert(IconName::Info, cx.theme().info, reason, cx))
                .children((!facts.is_empty()).then(|| group(facts, cx)))
                .into_any_element(),
        )
    }

    /// Why the file couldn't be read, with a way to open it and to read it
    /// again.
    fn problem(settings: &NetworkSettings, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let problem = settings.problem.clone()?;
        let file = settings.file.clone();
        Some(
            v_flex()
                .gap_3()
                // What it stops and how to mend it first; the path and
                // the parser's words, in which serde names the
                // characters it expected in backticks, under it.
                .child(alert(
                    IconName::CircleAlert,
                    cx.theme().danger,
                    PROBLEM_NOTE,
                    cx,
                ))
                .child(note_with_code(&problem, cx))
                .child(
                    h_flex()
                        .gap_2()
                        .children(file.map(|file| {
                            Button::new("open-sandbox-settings")
                                .dense()
                                .outline()
                                .label(msg("settings-network-open-settings-file"))
                                .on_click(move |_, _, cx| cx.open_with_system(&file))
                        }))
                        .child(Self::reload_button(cx)),
                )
                .into_any_element(),
        )
    }

    /// Where the list is kept, when the daemon keeps it there.
    fn kept_in(&self, settings: &NetworkSettings, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let file = settings.file.as_ref().filter(|_| editable(settings))?;
        let shown = shown_path(file, self.home.as_deref());
        Some(
            note_with_code(
                &tr_with(
                    "settings-network-kept-in",
                    &[("path", shown.clone().into())],
                ),
                cx,
            )
            .into_any_element(),
        )
    }

    /// The button that reads the network settings again.
    fn reload_button(cx: &Context<'_, Self>) -> Button {
        Button::new("reload-network")
            .dense()
            .outline()
            .label(msg("settings-network-try-again"))
            .on_click(cx.listener(|this, _, _, cx| this.model.update(cx, NetworkModel::reload)))
    }

    /// What shows while there are no settings to show.
    fn waiting(&self, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        if *model.app().read(cx).connection() != Connection::Ready {
            return muted(NOT_CONNECTED, cx).into_any_element();
        }
        match model.load_failed() {
            Some(failed) => v_flex()
                .gap_3()
                .child(alert(
                    IconName::CircleAlert,
                    cx.theme().danger,
                    tr_with(
                        "settings-network-load-failed",
                        &[("failure", failed.into())],
                    ),
                    cx,
                ))
                .child(div().child(Self::reload_button(cx)))
                .into_any_element(),
            None => muted(msg("settings-network-loading"), cx).into_any_element(),
        }
    }
}

impl Render for NetworkPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(settings) = self.model.read(cx).shown().cloned() else {
            return sections().child(self.waiting(cx));
        };
        if editable(&settings) {
            self.make_fields(&settings, window, cx);
        }
        let model = self.model.read(cx);
        let app = model.app().read(cx);
        // The daemon refuses every change while Claude uses the computer.
        let held_back = app.new_work_held_back();
        let locked = held_back || *app.connection() != Connection::Ready;
        let refusal = model.refusal().map(str::to_owned);
        let readable = settings.problem.is_none();
        sections()
            .text_color(cx.theme().foreground)
            .children(
                held_back
                    .then(|| alert(IconName::Info, cx.theme().muted_foreground, HELD_BACK, cx)),
            )
            .children(
                refusal.map(|refusal| alert(IconName::CircleAlert, cx.theme().danger, refusal, cx)),
            )
            .children(Self::problem(&settings, cx))
            .children(self.read_only(&settings, cx))
            .children(self.refused_section(locked, cx))
            .children(readable.then(|| self.your_hosts(&settings, locked, cx)))
            .children(
                readable
                    .then(|| self.servers(&settings, locked, cx))
                    .flatten(),
            )
            .children(pictures::pictures(&self.media, cx))
            .child(Self::built_in(&settings, cx))
            .child(
                v_flex()
                    .px_4()
                    .gap_1()
                    .child(note_with_code(&PORTS_NOTE, cx))
                    .children(self.kept_in(&settings, cx)),
            )
    }
}
