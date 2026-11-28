//! The Connectors pane of Settings (ADR 0056): every MCP server Claude Code
//! loads, one row each, with its kind, its status, its tools and the
//! default every Task starts from. A change goes out at once. The rows a
//! Task's notice named are tinted, and their tools show. The Ensemblr
//! Connector isn't one of them: the Ensemblr Bridge pane has it (ADR 0186).

mod row;

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window,
};
use gpui_component::ActiveTheme as _;

use self::row::{RowState, connector_row};
use super::parts::sections;
use super::parts::{group, section};
use crate::model::connectors::{DEFAULTS_LINE, EMPTY, NO_CLAUDE_CODE, listed};
use crate::state::connectors::ConnectorsModel;
use crate::ui::connectors::{alerts, empty, not_shown};

/// The pane.
pub(crate) struct ConnectorsPane {
    model: Entity<ConnectorsModel>,
    /// The Connectors the last notice named, already opened.
    opened: Vec<String>,
    _subscriptions: Vec<Subscription>,
}

impl ConnectorsPane {
    pub(crate) fn new(model: Entity<ConnectorsModel>, cx: &mut Context<'_, Self>) -> Self {
        let app = model.read(cx).app().clone();
        let subscriptions = vec![
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.observe(&app, |this, _, cx| this.open_pointed(cx)),
        ];
        let mut this = Self {
            model,
            opened: Vec::new(),
            _subscriptions: subscriptions,
        };
        this.open_pointed(cx);
        this
    }

    /// The Connectors the notice the user followed here named.
    fn pointed(&self, cx: &Context<'_, Self>) -> Vec<String> {
        self.model
            .read(cx)
            .app()
            .read(cx)
            .pointed_connectors()
            .to_vec()
    }

    /// Shows the tools of the Connectors a notice named, once per notice.
    fn open_pointed(&mut self, cx: &mut Context<'_, Self>) {
        let pointed = self.pointed(cx);
        if self.opened == pointed {
            return;
        }
        self.model.update(cx, |model, cx| {
            for name in &pointed {
                if !model.is_expanded(name) {
                    model.toggle(name, cx);
                }
            }
        });
        self.opened = pointed;
    }

    /// The Connectors section, or nothing before the first answer.
    fn rows(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let report = model.shown()?;
        let locked = model.is_locked(cx);
        let pointed = self.pointed(cx);
        let mut rows: Vec<AnyElement> = listed(&report)
            .map(|info| {
                let state = RowState {
                    model: &self.model,
                    locked,
                    pointed: pointed.contains(&info.name),
                };
                connector_row(info, &state, cx)
            })
            .collect();
        if model.app().read(cx).lacks_claude_code() {
            rows.push(empty(NO_CLAUDE_CODE.get(), cx));
        } else if rows.is_empty() {
            rows.push(empty(EMPTY.get(), cx));
        }
        Some(
            section(
                crate::words::msg("settings-connectors-default-title").get(),
                Some(DEFAULTS_LINE.get()),
                group(rows, cx),
                cx,
            )
            .into_any_element(),
        )
    }
}

impl Render for ConnectorsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let body = self.rows(cx).unwrap_or_else(|| not_shown(&self.model, cx));
        sections()
            .text_color(cx.theme().foreground)
            .children(alerts(&self.model, cx))
            .child(body)
    }
}
