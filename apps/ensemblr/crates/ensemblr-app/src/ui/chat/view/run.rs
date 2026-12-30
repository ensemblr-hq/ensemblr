//! Every chat tab command, on the shown Workspace's open tab: the root's
//! handlers (`command::chat::handlers`) call [`ChatTabsView::run`].

use ensemblr_core::followup::SendHow;
use ensemblr_ui::timeline::rail::Step;
use gpui::{Context, PathPromptOptions, Window};

use super::ChatTabsView;
use crate::command::chat::ChatTabCommand;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::tabs::TabsModel;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::chat::composer::ComposerView;

impl ChatTabsView {
    /// Runs a chat tab command on the shown Workspace's open tab: the
    /// root's handlers call it (`command::chat::handlers`).
    pub(crate) fn run(
        &mut self,
        command: ChatTabCommand,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match command {
            ChatTabCommand::NewTab => {
                self.focus_next = true;
                self.on_tabs(cx, TabsModel::new_tab);
            }
            ChatTabCommand::CloseTab => {
                if let Some(tabs) = self.current().cloned() {
                    crate::ui::chat::tabs::close_front(&tabs, window, cx);
                }
            }
            ChatTabCommand::ReopenClosedTab => self.on_tabs(cx, TabsModel::reopen_last),
            ChatTabCommand::NextTab => self.on_tabs(cx, |tabs, cx| tabs.step(true, cx)),
            ChatTabCommand::PreviousTab => self.on_tabs(cx, |tabs, cx| tabs.step(false, cx)),
            ChatTabCommand::GoToTab(n) => self.on_tabs(cx, |tabs, cx| tabs.go_to(n, cx)),
            ChatTabCommand::GoToLastTab => self.on_tabs(cx, |tabs, cx| tabs.go_to(9, cx)),
            ChatTabCommand::Send => self.on_composer(window, cx, |view, window, cx| {
                view.send(SendHow::Auto, window, cx);
            }),
            ChatTabCommand::SendNow => self.on_composer(window, cx, |view, window, cx| {
                view.send(SendHow::Steer, window, cx);
            }),
            ChatTabCommand::Queue => self.on_composer(window, cx, |view, window, cx| {
                view.send(SendHow::Queue, window, cx);
            }),
            ChatTabCommand::Stop => self.on_state(cx, ComposerState::stop),
            ChatTabCommand::CollapseToolCalls
            | ChatTabCommand::JumpToLatest
            | ChatTabCommand::PreviousPrompt
            | ChatTabCommand::NextPrompt => self.run_on_timeline(command, window, cx),
            ChatTabCommand::FocusComposer => self.focus_composer(window, cx),
            ChatTabCommand::ToggleModelPicker => {
                self.on_composer(window, cx, ComposerView::toggle_picker);
            }
            ChatTabCommand::CycleThinking => self.on_state(cx, ComposerState::cycle_thinking),
            ChatTabCommand::AttachFile => self.attach_files(cx),
        }
    }

    /// Runs `command` on the open tab's timeline in `window`, if it is one of
    /// those. They all move the transcript, so a chip's open menu closes.
    /// `cx` is the view's.
    fn run_on_timeline(
        &mut self,
        command: ChatTabCommand,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(view) = self.timeline_view().cloned() {
            view.update(cx, |view, cx| view.close_chip_menu(cx));
        }
        match command {
            ChatTabCommand::CollapseToolCalls => {
                self.on_timeline(cx, SessionTimeline::collapse_all);
            }
            ChatTabCommand::JumpToLatest => self.on_timeline(cx, SessionTimeline::jump_to_latest),
            ChatTabCommand::PreviousPrompt => self.jump_prompt(Step::Previous, window, cx),
            ChatTabCommand::NextPrompt => self.jump_prompt(Step::Next, window, cx),
            _ => {}
        }
    }

    /// Asks for files to attach, then attaches them to the open tab, which is
    /// the user's from now ([`ComposerState::claim`]). `cx` shows the picker.
    fn attach_files(&self, cx: &mut Context<'_, Self>) {
        let Some(state) = self.composer_state(cx) else {
            return;
        };
        state.update(cx, ComposerState::claim);
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: true,
            multiple: true,
            prompt: None,
        });
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(paths))) = picked.await {
                cx.update(|cx| state.update(cx, |state, cx| state.attach_paths(paths, cx)));
            }
        })
        .detach();
    }

    /// Jumps the open tab's timeline a `step` between its prompts.
    fn jump_prompt(&self, step: Step, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(view) = self.timeline_view().cloned() {
            view.update(cx, |view, cx| view.jump_prompt(step, window, cx));
        }
    }

    fn on_tabs(
        &self,
        cx: &mut Context<'_, Self>,
        act: impl FnOnce(&mut TabsModel, &mut Context<'_, TabsModel>),
    ) {
        if let Some(tabs) = self.current().cloned() {
            tabs.update(cx, act);
        }
    }

    fn on_state(
        &self,
        cx: &mut Context<'_, Self>,
        act: impl FnOnce(&mut ComposerState, &mut Context<'_, ComposerState>),
    ) {
        if let Some(state) = self.composer_state(cx) {
            state.update(cx, act);
        }
    }

    fn on_timeline(
        &self,
        cx: &mut Context<'_, Self>,
        act: impl FnOnce(&mut SessionTimeline, &mut Context<'_, SessionTimeline>),
    ) {
        let timeline = self
            .current()
            .and_then(|tabs| tabs.read(cx).timeline().cloned());
        if let Some(timeline) = timeline {
            timeline.update(cx, act);
        }
    }

    fn on_composer(
        &self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
        act: impl FnOnce(&mut ComposerView, &mut Window, &mut Context<'_, ComposerView>),
    ) {
        let view = self
            .shown
            .as_ref()
            .and_then(|shown| shown.composer.as_ref())
            .map(|(_, view)| view.clone());
        if let Some(view) = view {
            view.update(cx, |view, cx| act(view, window, cx));
        }
    }
}
