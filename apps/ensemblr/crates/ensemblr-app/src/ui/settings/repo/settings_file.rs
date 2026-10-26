//! Repository → Settings file: the root checkout's stranded edits, Preview
//! merge, Publish onto a Workspace, then, confirmed apart, Restore the
//! checkout's copy (phase 15 §1.10, §2.6, Builder A). The daemon merges;
//! the pane shows what it would change, and where each copy from before
//! went.

use ensemblr_client::settings::{DiffLine, DiffLineKind, MergePreview};
use ensemblr_core::WorkspaceId;
use ensemblr_ui::settings_parts::{alert_of, code, group, note_with_code, section, with_code};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, Hsla, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, rgb,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::{column, follow, last_failure, live_targets, loaded, on_left, target_picker};
use crate::model::settings::repo::Target;
use crate::state::repo_settings::{Merge, RepoSettings};
use crate::strings::repo_settings as words;
use crate::ui::settings::row::{RowState, setting_row};

/// The diff's colours, from the design language's §2.4: the sign, and
/// the line's fill, light then dark.
const ADDED: [(u32, u32); 2] = [(0x1c_6e37, 0xe6_eee7), (0x6c_cf87, 0x28_372b)];
const REMOVED: [(u32, u32); 2] = [(0xb0_212e, 0xf4_e6e6), (0xff_8c92, 0x3f_2c2c)];

/// The pane.
pub(in super::super) struct SettingsFilePane {
    state: Entity<RepoSettings>,
    /// The Workspace the edits would go to; the first live one until the
    /// user picks.
    chosen: Option<WorkspaceId>,
    /// Restore was asked for and waits for its confirmation.
    confirming: bool,
    _subscriptions: Vec<Subscription>,
}

impl SettingsFilePane {
    pub(in super::super) fn new(state: Entity<RepoSettings>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![follow(&state, cx)];
        Self {
            state,
            chosen: None,
            confirming: false,
            _subscriptions: subscriptions,
        }
    }

    /// The Workspace picked, else the first live one.
    fn target<'a>(&self, targets: &'a [Target]) -> Option<&'a Target> {
        targets
            .iter()
            .find(|target| Some(target.id) == self.chosen)
            .or_else(|| targets.first())
    }

    /// The publish rows: the Workspace, Preview, and what it found.
    fn publish(&self, stranded: bool, targets: &[Target], cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let pending = state.pending();
        let target = self.target(targets).cloned();
        let entity = cx.entity();
        let picker = target_picker(
            "settings-file-publish-to",
            targets,
            target.as_ref().map(|target| target.id),
            pending,
            move |id, _, cx| {
                entity.update(cx, |this, cx| {
                    this.chosen = Some(id);
                    cx.notify();
                });
            },
        );
        let previewing = target.clone();
        let preview = Button::new("settings-file-preview")
            .small()
            .outline()
            .label(words::PREVIEW)
            .disabled(pending || !stranded || target.is_none())
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(target) = &previewing {
                    let workspace = target.id;
                    this.state
                        .update(cx, |state, cx| state.preview(workspace, cx));
                }
            }));
        let (label, description) = words::PUBLISH_TO;
        let mut rows = vec![setting_row(
            label,
            Some(description.into()),
            picker,
            &RowState::default(),
            cx,
        )];
        rows.push(
            v_flex()
                .gap_3()
                .px_3()
                .py_2p5()
                .child(on_left(preview))
                .children(Self::outcome(state.merge(), targets, pending, cx))
                .into_any_element(),
        );
        group(rows, cx).into_any_element()
    }

    /// What the last preview or publish said.
    fn outcome(
        merge: &Merge,
        targets: &[Target],
        pending: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let name = |workspace: WorkspaceId| {
            targets
                .iter()
                .find(|target| target.id == workspace)
                .map_or_else(String::new, |target| target.name.clone())
        };
        match merge {
            Merge::Idle | Merge::Restored { .. } => None,
            Merge::Previewed {
                workspace,
                preview: MergePreview::NothingToMerge,
            } => Some(
                note_with_code(&words::nothing_to_merge(&name(*workspace)), cx).into_any_element(),
            ),
            Merge::Previewed {
                workspace,
                preview: MergePreview::Conflicted { count },
            } => Some(warning(&words::conflicted(*count, &name(*workspace)), cx)),
            Merge::Previewed {
                workspace,
                preview: MergePreview::Clean { diff, .. },
            } => {
                let workspace = name(*workspace);
                let publish = Button::new("settings-file-publish")
                    .small()
                    .primary()
                    .label(words::publish(&workspace))
                    .disabled(pending)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.state.update(cx, RepoSettings::publish);
                    }));
                Some(
                    v_flex()
                        .gap_2()
                        .child(note_with_code(&words::preview_heading(&workspace), cx))
                        .child(diff_view(diff, cx))
                        .child(on_left(publish))
                        .into_any_element(),
                )
            }
            Merge::Published {
                workspace,
                snapshot,
            } => Some(
                note_with_code(&words::published(&name(*workspace), snapshot), cx)
                    .into_any_element(),
            ),
        }
    }

    /// The Restore row, and its question once asked.
    fn restore(&self, stranded: bool, cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let pending = state.pending();
        let ask = Button::new("settings-file-restore")
            .small()
            .ghost()
            .label(words::RESTORE_BUTTON)
            .disabled(pending || self.confirming || !stranded)
            .on_click(cx.listener(|this, _, _, cx| {
                this.confirming = true;
                cx.notify();
            }));
        let question = self.confirming.then(|| {
            v_flex()
                .gap_2()
                .px_3()
                .pb_2p5()
                .child(note_with_code(words::RESTORE_QUESTION, cx))
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            Button::new("settings-file-restore-cancel")
                                .small()
                                .outline()
                                .label(words::CANCEL)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirming = false;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("settings-file-restore-confirm")
                                .small()
                                .danger()
                                .label(words::RESTORE_CONFIRM)
                                .disabled(pending)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirming = false;
                                    this.state.update(cx, RepoSettings::restore);
                                })),
                        ),
                )
        });
        let restored = match state.merge() {
            Merge::Restored { snapshot } => Some(
                div()
                    .px_3()
                    .pb_2p5()
                    .child(note_with_code(&words::restored(snapshot), cx)),
            ),
            _ => None,
        };
        let (label, description) = words::RESTORE;
        v_flex()
            .child(setting_row(
                label,
                Some(description.into()),
                ask.into_any_element(),
                &RowState::default(),
                cx,
            ))
            .children(question)
            .children(restored)
            .into_any_element()
    }
}

/// A warning over the rows, its words with code in them.
fn warning(text: &str, cx: &App) -> AnyElement {
    alert_of(
        IconName::TriangleAlert,
        cx.theme().warning,
        with_code(text, cx.theme().foreground, cx),
        cx,
    )
}

/// The merge's diff against the Workspace's file: each line on its fill,
/// its sign in the diff's colour.
fn diff_view(lines: &[DiffLine], cx: &App) -> AnyElement {
    let dark = usize::from(cx.theme().is_dark());
    let colours = |pair: [(u32, u32); 2]| -> (Hsla, Hsla) {
        let (sign, fill) = pair[dark];
        (rgb(sign).into(), rgb(fill).into())
    };
    v_flex()
        .py_1()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .overflow_hidden()
        .children(lines.iter().map(|line| {
            let (sign, colour) = match line.kind {
                DiffLineKind::Added => ("+", Some(colours(ADDED))),
                DiffLineKind::Removed => ("-", Some(colours(REMOVED))),
                DiffLineKind::Context => (" ", None),
            };
            h_flex()
                .gap_2()
                .px_2()
                .when_some(colour, |line, (_, fill)| line.bg(fill))
                .child(
                    code(sign, cx)
                        .w_3()
                        .flex_none()
                        .when_some(colour, |sign, (ink, _)| sign.text_color(ink)),
                )
                .child(code(line.text.clone(), cx).flex_1().min_w_0())
        }))
        .into_any_element()
}

impl Render for SettingsFilePane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let view = match loaded(state, cx) {
            Ok(view) => view,
            Err(empty) => return column(vec![empty]),
        };
        let targets = live_targets(state, cx);
        let stranded = view.stranded;
        // A state, not a fault: the conflict below is the one warning.
        let status = if stranded {
            alert_of(
                IconName::Info,
                cx.theme().muted_foreground,
                with_code(words::STRANDED, cx.theme().foreground, cx),
                cx,
            )
        } else {
            note_with_code(words::NOT_STRANDED, cx).into_any_element()
        };
        // The status names the checkout's file; the other panes' line about
        // the layers says nothing here.
        let mut sections: Vec<AnyElement> = last_failure(state, cx).into_iter().collect();
        sections.push(
            section(
                words::STRANDED_SECTION,
                None,
                v_flex()
                    .gap_3()
                    .child(status)
                    .child(self.publish(stranded, &targets, cx))
                    .child(group(vec![self.restore(stranded, cx)], cx)),
                cx,
            )
            .into_any_element(),
        );
        column(sections)
    }
}
