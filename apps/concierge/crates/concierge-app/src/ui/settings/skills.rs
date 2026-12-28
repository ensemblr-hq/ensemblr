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
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::Button;
use gpui_component::input::{EditorState, InputEvent};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use self::editor::editor_card;
use self::rows::{concierge_row, harness_group};
use super::parts::sections;
use super::parts::{Waiting, alert, group, note, waiting};
use crate::model::skills::{CONCIERGE_LINE, HARNESSES_LINE, NONE_YET};
use crate::state::app::Draft;
use crate::state::skills::{Phase, SkillsModel};
use crate::ui::parts::muted;
use crate::words::msg;
use ensemblr_lang::Msg;

/// What the pane says before it has the list.
const WAITING: Waiting = Waiting {
    retry: "retry-skills",
    failed: msg("settings-skills-waiting-failed"),
    loading: msg("settings-skills-waiting-loading"),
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
    /// Builds the editor for `model` in `window`, registering its save and
    /// field subscriptions with `cx`; returns the retained pane.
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
        let subscriptions = vec![
            cx.observe_in(&model, window, |this, _, window, cx| {
                this.follow(window, cx);
                this.report_draft(cx);
                cx.notify();
            }),
            cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.report_draft(cx);
                }
            }),
        ];
        let id = model.entity_id();
        let app = model.read(cx).app().clone();
        let (saving, typed, settled) = (model.downgrade(), editor.downgrade(), app.downgrade());
        app.update(cx, |app, cx| {
            app.editing(
                id,
                move |cx| {
                    let text = typed
                        .upgrade()
                        .map(|typed| typed.read(cx).value().to_string());
                    let sent = text
                        .and_then(|text| saving.update(cx, |model, cx| model.save(text, cx)).ok());
                    if sent.is_none() {
                        let _gone = settled.update(cx, |app, cx| app.save_finished(id, false, cx));
                    }
                },
                cx,
            );
        });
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
    #[cfg(any(test, feature = "ui-snapshots"))]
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

    /// Tells the app what leaving Settings would cost: the text or the
    /// Account the user changed, or a save still on its way.
    fn report_draft(&self, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
        let draft = match model.editor() {
            Some(editing) if editing.phase == Phase::Saving => Draft::Saving,
            Some(editing)
                if editing.phase == Phase::Ready
                    && (model.has_picked_account()
                        || self.editor.read(cx).value().as_ref() != editing.seed) =>
            {
                Draft::Unsaved
            }
            _ => Draft::Clean,
        };
        let (id, app) = (self.model.entity_id(), model.app().clone());
        app.update(cx, |app, cx| app.drafting(id, draft, cx));
    }

    /// A title over `body`, with the line under it and `action` at the
    /// right.
    fn titled(
        title: &'static str,
        line: Msg,
        action: Option<AnyElement>,
        body: AnyElement,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        v_flex()
            .gap_3()
            .child(
                // Inset as a section's heading is, to the rows' words.
                h_flex()
                    .items_start()
                    .pl_4()
                    .gap_3()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(div().text_section().child(title))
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
            .label(msg("settings-skills-new"))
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
            msg("settings-skills-concierge-title").get(),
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
            msg("settings-skills-harnesses-title").get(),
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
                            .label(msg("settings-skills-dismiss"))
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
        sections()
            .text_color(cx.theme().foreground)
            .children(refusal)
            .children(editor)
            .children(concierge)
            .children(waiting)
            .children(self.harnesses(cx))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lifetime_tests {
    use super::*;
    use crate::state::app::AppState;
    use gpui::TestAppContext;

    struct Blank;

    impl Render for Blank {
        /// Draws an empty host in the supplied window and context.
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            div()
        }
    }

    #[gpui::test]
    fn registering_a_skill_editor_does_not_keep_its_app_alive(cx: &mut TestAppContext) {
        cx.update(ensemblr_ui::theme::init);
        let runtime = crate::runtime::start().expect("runtime");
        let app = cx.new(|_| AppState::new(crate::runtime::Io::new(runtime.handle().clone())));
        let weak = app.downgrade();
        let model = cx.new(|cx| SkillsModel::new(app.clone(), cx));
        let (_, window) = cx.add_window_view(|_, _| Blank);
        window.update(|window, cx| {
            let pane = cx.new(|cx| SkillsPane::new(model.clone(), window, cx));
            drop(pane);
        });
        drop(model);
        drop(app);
        window.update(|_, _| {});
        window.run_until_parked();
        assert!(weak.upgrade().is_none());
    }
}
