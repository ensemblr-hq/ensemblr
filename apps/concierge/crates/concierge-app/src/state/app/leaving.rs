//! Leaving an editor whose draft would be lost: what the user asked for waits
//! while they keep editing, throw the draft away or save it first.
//!
//! The editor on screen registers its save with [`AppState::editing`], says
//! what its draft is with [`AppState::drafting`], and answers every save with
//! [`AppState::save_finished`]. Whatever would take the draft away asks
//! through [`AppState::leave`].

use std::rc::Rc;

use gpui::{App, Context, EntityId, EventEmitter};

use super::AppState;
use crate::model::selection::{Selection, SettingsSection, Switch};

/// What an editor says its draft is.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Draft {
    /// Leaving loses nothing.
    #[default]
    Clean,
    /// Leaving would lose what the user typed or chose.
    Unsaved,
    /// A save of it is on its way.
    Saving,
}

/// Saves the registered editor's draft, ending in [`AppState::save_finished`].
type Save = Rc<dyn Fn(&mut App)>;

/// The editor on screen, its draft, and the question about leaving it.
#[derive(Default)]
pub(super) struct Leaving {
    editor: Option<(EntityId, Save)>,
    draft: Draft,
    /// What the user asked for, and whether it now waits for the save.
    waiting: Option<(Switch, bool)>,
}

/// The Main window should close: the user answered the question that held it.
pub(crate) struct CloseMain;

impl EventEmitter<CloseMain> for AppState {}

impl AppState {
    /// Makes `editor` the one leaving asks about, saved by `save`. Its draft
    /// starts clean, and a question about the one before it is over.
    pub(crate) fn editing(
        &mut self,
        editor: EntityId,
        save: impl Fn(&mut App) + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .leaving
            .editor
            .as_ref()
            .is_none_or(|(id, _)| *id != editor)
        {
            self.leaving.draft = Draft::Clean;
            if self.leaving.waiting.take().is_some() {
                cx.notify();
            }
        }
        self.leaving.editor = Some((editor, Rc::new(save)));
    }

    /// Takes in what `editor` says its draft is. One that turns clean ends a
    /// question nobody has answered. Another editor's word is ignored.
    pub(crate) fn drafting(&mut self, editor: EntityId, draft: Draft, cx: &mut Context<'_, Self>) {
        if !self.is_editor(editor) || self.leaving.draft == draft {
            return;
        }
        self.leaving.draft = draft;
        if draft == Draft::Clean && matches!(self.leaving.waiting, Some((_, false))) {
            self.leaving.waiting = None;
            cx.notify();
        }
    }

    /// Takes in how a save of `editor`'s draft ended. What waited for it
    /// happens when it `saved`, unless newer edits are left to ask about;
    /// after a failure the user stays with the draft. Returns whether the app
    /// left for what was waiting.
    pub(crate) fn save_finished(
        &mut self,
        editor: EntityId,
        saved: bool,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !self.is_editor(editor) {
            return false;
        }
        let Some((to, saving)) = self.leaving.waiting.take() else {
            return false;
        };
        cx.notify();
        let unsaved = self.leaving.draft == Draft::Unsaved;
        if saving && saved && !unsaved {
            self.go_after_asking(to, cx);
            return true;
        }
        if (saving && saved) || (!saving && (!saved || unsaved)) {
            self.leaving.waiting = Some((to, false));
        }
        false
    }

    /// Goes to `to` now, unless the draft would be lost: then the user is
    /// asked first, or, with a save on its way, `to` waits for it. A second
    /// destination asked for meanwhile is dropped. Returns true when the Main
    /// window may close at once, which is the caller's to do.
    pub(crate) fn leave(&mut self, to: Switch, cx: &mut Context<'_, Self>) -> bool {
        if let Switch::Open(selection) = &to {
            if *selection == self.selection {
                return false;
            }
            if self.settings_open() && matches!(selection, Some(Selection::Settings(_))) {
                if !matches!(self.leaving.waiting, Some((_, true))) {
                    self.leaving.waiting = None;
                    self.open(*selection, cx);
                }
                return false;
            }
        }
        if self.leaving.waiting.is_some() {
            return false;
        }
        if self.leaving.draft == Draft::Clean {
            return self.go(to, cx);
        }
        if self.settings_open() {
            self.open(Some(Selection::Settings(SettingsSection::Skills)), cx);
        }
        self.leaving.waiting = Some((to, self.leaving.draft == Draft::Saving));
        cx.notify();
        false
    }

    /// Whether the user has to say what becomes of the draft, or is waiting
    /// for its save.
    pub(crate) const fn is_asking_to_discard(&self) -> bool {
        self.leaving.waiting.is_some()
    }

    /// Whether what the user asked for waits for the save.
    pub(crate) const fn is_saving_to_switch(&self) -> bool {
        matches!(self.leaving.waiting, Some((_, true)))
    }

    /// The user chose to keep editing. A save already on its way goes on.
    pub(crate) fn keep_editing(&mut self, cx: &mut Context<'_, Self>) {
        if self.leaving.waiting.take().is_some() {
            cx.notify();
        }
    }

    /// The user chose to throw the draft away and go on. A restart may still
    /// fail or be called off, so it leaves the draft where it is.
    pub(crate) fn discard_edits(&mut self, cx: &mut Context<'_, Self>) {
        let Some((to, false)) = self.leaving.waiting.clone() else {
            return;
        };
        self.leaving.waiting = None;
        if !matches!(to, Switch::Restart(..)) {
            self.leaving.draft = Draft::Clean;
        }
        cx.notify();
        self.go_after_asking(to, cx);
    }

    /// The user chose to save the draft first: the editor saves it, once, and
    /// what they asked for waits for that.
    pub(crate) fn save_edits(&mut self, cx: &mut Context<'_, Self>) {
        let (Some((_, saving)), Some((_, save))) =
            (self.leaving.waiting.as_mut(), self.leaving.editor.as_ref())
        else {
            return;
        };
        if std::mem::replace(saving, true) {
            return;
        }
        let save = Rc::clone(save);
        cx.defer(move |cx| save(cx));
        cx.notify();
    }

    /// Drops the draft and any question, for what takes the editor away with
    /// nothing left to ask: it was saved, thrown away or deleted.
    pub(super) fn forget_draft(&mut self) {
        self.leaving.draft = Draft::Clean;
        self.leaving.waiting = None;
    }

    /// Whether `editor` is the registered one.
    fn is_editor(&self, editor: EntityId) -> bool {
        self.leaving
            .editor
            .as_ref()
            .is_some_and(|(id, _)| *id == editor)
    }

    /// Does what `to` says. Returns true for closing the Main window, which
    /// is the caller's to do.
    fn go(&mut self, to: Switch, cx: &mut Context<'_, Self>) -> bool {
        match to {
            Switch::Open(selection) => self.open(selection, cx),
            Switch::CloseWindow => return true,
            Switch::Quit => cx.defer(crate::app::quit_after_edits),
            Switch::Restart(version, window) => {
                self.continue_update_restart(version, window, cx);
            }
        }
        false
    }

    /// [`Self::go`] once the user answered the question. What it opens may
    /// have been deleted meanwhile, and nobody is left to hear that the Main
    /// window should close, so it says so with [`CloseMain`].
    fn go_after_asking(&mut self, to: Switch, cx: &mut Context<'_, Self>) {
        let to = match to {
            Switch::Open(selection) => {
                Switch::Open(selection.filter(|selection| self.exists(*selection)))
            }
            other => other,
        };
        if self.go(to, cx) {
            cx.emit(CloseMain);
        }
    }

    /// Whether what `selection` names is still there to open.
    pub(super) fn exists(&self, selection: Selection) -> bool {
        match selection {
            Selection::Task(task) => self.tasks.get(task).is_some(),
            Selection::Automation(automation) => self.automations().get(automation).is_some(),
            Selection::Project(project) => self.projects.contains(project),
            Selection::NewAutomation(_) | Selection::Settings(_) => true,
        }
    }
}

#[cfg(test)]
mod tests;
