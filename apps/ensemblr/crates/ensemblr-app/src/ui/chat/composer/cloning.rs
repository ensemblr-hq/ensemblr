//! The composer while the Project is cloned to another Environment: one
//! line with a spinner in place of the field, and Cancel (phase 19, ADR
//! 0189). A failure shows above the toolbar instead. Nothing else of the
//! Workspace changes until the new one exists.

use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::spinner::Spinner;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex};

use super::ComposerView;
use crate::strings::picker as words;

impl ComposerView {
    /// The clone's line in the composer's frame, or nothing while no clone
    /// runs.
    pub(super) fn cloning(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let switching = self
            .facts
            .environment
            .as_ref()?
            .switching
            .as_ref()
            .filter(|switching| switching.running())?;
        let state = self.state.clone();
        let muted = cx.theme().muted_foreground;
        Some(
            ensemblr_ui::composer_frame::frame(cx)
                .id("composer-cloning")
                .debug_selector(|| "composer-cloning".to_owned())
                .w_full()
                .child(
                    h_flex()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .child(Spinner::new().small().color(muted))
                        .child(
                            div()
                                .flex_1()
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
                                    app.update(cx, |app, cx| app.cancel_switch(workspace, cx));
                                }),
                        ),
                )
                .into_any_element(),
        )
    }
}
