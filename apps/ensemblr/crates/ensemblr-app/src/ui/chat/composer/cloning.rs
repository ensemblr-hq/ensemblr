//! The composer while the Project is cloned to another Environment: the
//! clone's last lines in place of the field, as `gh` and git print them,
//! with Cancel (phase 19, ADR 0189). Nothing else of the Workspace changes
//! until the new one exists.

use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::ComposerView;
use crate::model::environment_picker::Switching;
use crate::strings::picker as words;

impl ComposerView {
    /// The clone's log in the composer's frame, or nothing while no clone
    /// runs.
    pub(super) fn cloning(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let switching = self
            .facts
            .environment
            .as_ref()?
            .switching
            .as_ref()
            .filter(|switching| switching.running())?
            .clone();
        let state = self.state.clone();
        Some(
            ensemblr_ui::composer_frame::frame(cx)
                .id("composer-cloning")
                .debug_selector(|| "composer-cloning".to_owned())
                .w_full()
                .child(
                    v_flex()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .child(
                            h_flex()
                                .gap_2()
                                .justify_between()
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_body()
                                        .child(words::cloning(&switching.to_name)),
                                )
                                .child(
                                    Button::new("composer-cloning-cancel")
                                        .ghost()
                                        .label(words::CANCEL)
                                        .on_click(move |_, _, cx| {
                                            let (app, workspace) = {
                                                let state = state.read(cx);
                                                (state.app().clone(), state.workspace())
                                            };
                                            app.update(cx, |app, cx| {
                                                app.cancel_switch(workspace, cx);
                                            });
                                        }),
                                ),
                        )
                        .child(log(&switching, cx)),
                )
                .into_any_element(),
        )
    }
}

/// The last lines, git's progress in the terminal face, a problem in red.
fn log(switching: &Switching, cx: &gpui::App) -> impl IntoElement + use<> {
    v_flex()
        .probe("composer-cloning-log")
        .min_h(px(0.))
        .gap_1()
        .text_small()
        .font_family(cx.theme().mono_font_family.clone())
        .children(switching.log.iter().map(|line| {
            div()
                .truncate()
                .text_color(if line.problem {
                    cx.theme().danger
                } else {
                    cx.theme().muted_foreground
                })
                .child(line.text.clone())
        }))
        .when(switching.log.is_empty(), |lines| {
            lines.child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::STARTING),
            )
        })
}
