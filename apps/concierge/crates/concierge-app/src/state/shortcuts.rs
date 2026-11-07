//! [`ShortcutsModel`]: the app's one owner of the in-app shortcuts and the
//! send key. It reads `shortcuts.json` as the app starts, puts every
//! shortcut in GPUI's keymap, and on each change rebinds what changed,
//! writes the file and tells the composers.
//!
//! The keymap only grows: GPUI can clear it, but that would also drop
//! gpui-component's own bindings. A command moved off a keystroke gets an
//! `Unbind` of its action on the old keystroke, then a binding on the new
//! one. A later binding outranks an earlier `Unbind`, so moving back works
//! too (`docs/gpui.md`, "Shortcuts").

use std::collections::BTreeMap;
use std::sync::Arc;

use gpui::{
    App, AppContext as _, Context, DummyKeyboardMapper, Entity, Global, KeyBinding, SharedString,
    Unbind,
};

use crate::model::shortcuts::{Command, KeyStyle, Keys, SendKey, Shortcuts};
use crate::shortcuts::ShortcutsFile;

/// Makes the binding of `command` to `keys`, a keystroke in GPUI's text,
/// with the command's action. `None` when GPUI doesn't take the keystroke.
pub(crate) type Binder = fn(Command, &str) -> Option<KeyBinding>;

/// How keys are written for a person to read in `cx`: the shared
/// [`ensemblr_ui::keys::KeyStyle`], which a snapshot sets from its chrome.
pub(crate) fn key_style(cx: &App) -> KeyStyle {
    KeyStyle::mac(ensemblr_ui::keys::mac(cx))
}

/// The app's one owner of the shortcuts.
struct ShortcutsGlobal(Entity<ShortcutsModel>);

impl Global for ShortcutsGlobal {}

/// The shortcuts, kept current in the keymap and the file.
pub(crate) struct ShortcutsModel {
    shortcuts: Shortcuts,
    file: Option<Arc<ShortcutsFile>>,
    /// How many times the user changed the shortcuts.
    changes: u64,
    binder: Binder,
    /// What each command is bound to in the keymap now, with its action's
    /// name, to unbind it by.
    bound: BTreeMap<Command, (Keys, SharedString)>,
}

/// Loads the shortcuts from `file`, binds them, and makes them the app's.
/// A file the UI can't read leaves the defaults, and the next change
/// writes over it.
pub(crate) fn start(
    file: Option<ShortcutsFile>,
    binder: Binder,
    cx: &mut App,
) -> Entity<ShortcutsModel> {
    let shortcuts = file.as_ref().map_or_else(Shortcuts::default, load);
    let model = cx.new(|cx| {
        let mut model = ShortcutsModel {
            shortcuts,
            file: file.map(Arc::new),
            changes: 0,
            binder,
            bound: BTreeMap::new(),
        };
        model.bind(cx);
        model
    });
    cx.set_global(ShortcutsGlobal(model.clone()));
    model
}

/// What `file` holds, or the defaults when it can't be read.
fn load(file: &ShortcutsFile) -> Shortcuts {
    match file.load() {
        Ok((shortcuts, warnings)) => {
            for warning in warnings {
                tracing::warn!(path = %file.path().display(), "{warning}");
            }
            shortcuts
        }
        Err(error) => {
            tracing::warn!(
                path = %file.path().display(),
                %error,
                "couldn't read the keyboard shortcuts; using the defaults"
            );
            Shortcuts::default()
        }
    }
}

/// The app's shortcuts, once [`start`] has run.
pub(crate) fn shortcuts(cx: &App) -> Option<Entity<ShortcutsModel>> {
    cx.try_global::<ShortcutsGlobal>()
        .map(|global| global.0.clone())
}

/// The key that sends from a composer: the default until [`start`] has run.
pub(crate) fn send_key(cx: &App) -> SendKey {
    shortcuts(cx).map_or_else(SendKey::default, |model| {
        model.read(cx).shortcuts.send_key()
    })
}

/// The keystroke `command` has now: its default until [`start`] has run.
pub(crate) fn keys(command: Command, cx: &App) -> Keys {
    shortcuts(cx).map_or_else(
        || command.default_keys(),
        |model| model.read(cx).shortcuts.keys(command),
    )
}

impl ShortcutsModel {
    pub(crate) const fn shortcuts(&self) -> &Shortcuts {
        &self.shortcuts
    }

    /// Puts `command` on `keys`, from now on.
    pub(crate) fn rebind(&mut self, command: Command, keys: Keys, cx: &mut Context<'_, Self>) {
        self.change(self.shortcuts.rebind(command, keys), cx);
    }

    /// Puts `command` back on its default keystroke.
    pub(crate) fn reset(&mut self, command: Command, cx: &mut Context<'_, Self>) {
        self.change(self.shortcuts.reset(command), cx);
    }

    /// Puts every command back on its default keystroke.
    pub(crate) fn reset_all(&mut self, cx: &mut Context<'_, Self>) {
        self.change(self.shortcuts.reset_all(), cx);
    }

    /// Sends from both composers with `send_key`.
    pub(crate) fn set_send_key(&mut self, send_key: SendKey, cx: &mut Context<'_, Self>) {
        self.change(self.shortcuts.with_send_key(send_key), cx);
    }

    /// Takes `shortcuts`, binds what changed, and writes the file off the
    /// UI thread.
    fn change(&mut self, shortcuts: Shortcuts, cx: &mut Context<'_, Self>) {
        if shortcuts == self.shortcuts {
            return;
        }
        self.shortcuts = shortcuts;
        self.bind(cx);
        cx.notify();
        let Some(file) = self.file.clone() else {
            return;
        };
        self.changes += 1;
        let change = self.changes;
        let shortcuts = self.shortcuts.clone();
        cx.background_spawn(async move {
            if let Err(error) = file.save(change, &shortcuts) {
                tracing::warn!(
                    path = %file.path().display(),
                    %error,
                    "couldn't save the keyboard shortcuts"
                );
            }
        })
        .detach();
    }

    /// Brings the keymap in line with the shortcuts: each command whose
    /// keystroke changed is unbound from the old one and bound to the new.
    fn bind(&mut self, cx: &mut App) {
        let mut added = Vec::new();
        for (command, keys) in self.shortcuts.bindings() {
            if self
                .bound
                .get(&command)
                .is_some_and(|(bound, _)| *bound == keys)
            {
                continue;
            }
            let Some(binding) = (self.binder)(command, &keys.to_gpui()) else {
                tracing::warn!(
                    command = command.id(),
                    keys = %keys,
                    "GPUI doesn't take this keystroke; the shortcut stays as it was"
                );
                continue;
            };
            let name = SharedString::from(binding.action().name());
            if let Some((old, old_name)) = self.bound.remove(&command) {
                added.extend(unbinding(&old, old_name));
            }
            added.push(binding);
            self.bound.insert(command, (keys, name));
        }
        if !added.is_empty() {
            cx.bind_keys(added);
        }
    }
}

/// The binding that takes the action `name` off `keys`.
fn unbinding(keys: &Keys, name: SharedString) -> Option<KeyBinding> {
    KeyBinding::load(
        &keys.to_gpui(),
        Box::new(Unbind(name)),
        None,
        false,
        None,
        &DummyKeyboardMapper,
    )
    .ok()
}

#[cfg(test)]
mod tests;
