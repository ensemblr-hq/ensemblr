//! The Skills pane of Settings (ADR 0090): the Concierge Skills every agent
//! gets, each with a switch, Edit and Delete…, and New Skill; the editor
//! for the whole `SKILL.md` when one is being written; and, read-only
//! under them, the skills each installed Harness keeps itself. The daemon
//! does the work; the pane presents it.

mod confirm;
mod editor;
mod rows;

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::PathBuf;

use ensemblr_ui::parts::Dense as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div,
};
use gpui_component::button::Button;
use gpui_component::input::EditorState;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use self::editor::editor_card;
use self::rows::{concierge_row, harness_group};
use super::parts::{Waiting, alert, group, note, note_with_code, waiting};
use crate::model::skills::{CONCIERGE_LINE, HARNESSES_LINE, INTRO, NONE_YET};
use crate::state::skills::{Phase, SkillsModel};
use crate::ui::parts::muted;

/// What the pane says before it has the list.
const WAITING: Waiting = Waiting {
    retry: "retry-skills",
    failed: "Couldn't list the Skills",
    loading: "Reading the Skills…",
};

/// The pane.
pub(crate) struct SkillsPane {
    model: Entity<SkillsModel>,
    /// The editor's box, which keeps the text while the user types.
    editor: Entity<EditorState>,
    /// The editor text the box was last given.
    shown: u64,
    _subscriptions: Vec<Subscription>,
}

impl SkillsPane {
    pub(crate) fn new(
        model: Entity<SkillsModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("markdown")
                .auto_close(false)
                .placeholder("---\nname: my-skill\ndescription: When to use it\n---")
        });
        let subscriptions = vec![cx.observe_in(&model, window, |this, _, window, cx| {
            this.follow(window, cx);
            cx.notify();
        })];
        let mut this = Self {
            model,
            editor,
            shown: 0,
            _subscriptions: subscriptions,
        };
        this.follow(window, cx);
        this
    }

    /// The editor's box, to type in.
    #[cfg(test)]
    pub(crate) const fn editor(&self) -> &Entity<EditorState> {
        &self.editor
    }

    /// Puts the text the model gave the editor in the box, and gives the
    /// box the keyboard.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
        let revision = model.editor_revision();
        if revision == self.shown {
            return;
        }
        self.shown = revision;
        let Some(editing) = model.editor().filter(|e| e.phase == Phase::Ready) else {
            return;
        };
        let seed = editing.seed.clone();
        self.editor.update(cx, |editor, cx| {
            editor.set_value(seed, window, cx);
            editor.focus(window, cx);
        });
    }

    /// A title over `body`, with the line under it and `action` at the
    /// right.
    fn titled(
        title: &'static str,
        line: &'static str,
        action: Option<AnyElement>,
        body: AnyElement,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .items_start()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(note(line, cx)),
                    )
                    .children(action.map(|action| div().flex_none().child(action))),
            )
            .child(body)
            .into_any_element()
    }

    /// The Concierge Skills, or that there are none.
    fn concierge(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let list = self.model.read(cx).list()?;
        let editing = self.model.read(cx).editor().is_some();
        let new = Button::new("new-skill")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label("New Skill")
            .disabled(editing)
            .on_click({
                let model = self.model.clone();
                move |_, _, cx| model.update(cx, SkillsModel::begin_new)
            })
            .into_any_element();
        let body = if list.concierge.is_empty() {
            muted(NONE_YET, cx).into_any_element()
        } else {
            group(
                list.concierge
                    .iter()
                    .map(|skill| concierge_row(skill, &self.model, cx))
                    .collect(),
                cx,
            )
            .into_any_element()
        };
        Some(Self::titled(
            "Concierge Skills",
            CONCIERGE_LINE,
            Some(new),
            body,
            cx,
        ))
    }

    /// Each installed Harness's own skills, one group each.
    fn harnesses(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let list = self.model.read(cx).list()?;
        if list.harnesses.is_empty() {
            return None;
        }
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let groups = v_flex().gap_3().children(
            list.harnesses
                .iter()
                .map(|skills| harness_group(skills, &self.model, home.as_deref(), cx)),
        );
        Some(Self::titled(
            "Each agent's own skills",
            HARNESSES_LINE,
            None,
            groups.into_any_element(),
            cx,
        ))
    }
}

impl Render for SkillsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let refusal = self.model.read(cx).refusal().map(|refusal| {
            let model = self.model.clone();
            v_flex()
                .gap_2()
                .child(alert(
                    IconName::CircleAlert,
                    cx.theme().danger,
                    refusal.to_owned(),
                    cx,
                ))
                .child(
                    h_flex().child(
                        Button::new("dismiss-skills-refusal")
                            .dense()
                            .outline()
                            .label("Dismiss")
                            .on_click(move |_, _, cx| {
                                model.update(cx, SkillsModel::dismiss_refusal);
                            }),
                    ),
                )
        });
        let editor = self
            .model
            .read(cx)
            .editor()
            .map(|editing| editor_card(editing, &self.editor, &self.model, cx));
        let concierge = self.concierge(cx);
        let waiting = concierge
            .is_none()
            .then(|| waiting(&self.model, &WAITING, cx));
        v_flex()
            .w_full()
            .gap_8()
            .text_color(cx.theme().foreground)
            .child(note_with_code(INTRO, cx))
            .children(refusal)
            .children(editor)
            .children(concierge)
            .children(waiting)
            .children(self.harnesses(cx))
    }
}

#[cfg(test)]
mod tests;
