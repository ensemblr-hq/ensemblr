//! The app's keyboard shortcuts and the composers' send key (ADR 0040).
//!
//! Every command the user can rebind has a default keystroke; the user's
//! own choices sit on top of them. Only what the user changed is kept in
//! `shortcuts.json`, so a default that changes in a later version still
//! reaches everyone who never touched it. Global shortcuts aren't here: the
//! desktop owns those (ADR 0020).
//!
//! The main modifier of a shortcut is Ctrl on Linux and ⌘ on macOS, and the
//! keys read the same way on screen as the platform writes them (see
//! [`KeyStyle`]). Whatever differs between the two takes a [`KeyStyle`] in
//! its `_in` form, so the tests check both on any machine; the plain form is
//! the one for the platform this runs on.

pub(crate) mod keys;

use std::collections::BTreeMap;

use serde_json::{Map, Value};

pub(crate) use keys::{KeyStyle, Keys, Modifiers};

/// A command the user can give from the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Command {
    NewChat,
    OpenSettings,
    SearchTasks,
    PreviousTask,
    NextTask,
    PreviousPrompt,
    NextPrompt,
    ToggleSidebar,
    ToggleOutputs,
    Quit,
}

impl Command {
    /// Every command, in the order Settings lists them.
    pub(crate) const ALL: [Self; 10] = [
        Self::NewChat,
        Self::OpenSettings,
        Self::SearchTasks,
        Self::PreviousTask,
        Self::NextTask,
        Self::PreviousPrompt,
        Self::NextPrompt,
        Self::ToggleSidebar,
        Self::ToggleOutputs,
        Self::Quit,
    ];

    /// The name `shortcuts.json` keeps it under. Never change one: the
    /// user's choice would be lost.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::NewChat => "new-chat",
            Self::OpenSettings => "open-settings",
            Self::SearchTasks => "search-tasks",
            Self::PreviousTask => "previous-task",
            Self::NextTask => "next-task",
            Self::PreviousPrompt => "previous-prompt",
            Self::NextPrompt => "next-prompt",
            Self::ToggleSidebar => "toggle-sidebar",
            Self::ToggleOutputs => "toggle-outputs",
            Self::Quit => "quit",
        }
    }

    /// The command whose id is `id`.
    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.id() == id)
    }

    /// What Settings calls it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::NewChat => "New Chat",
            Self::OpenSettings => "Open Settings",
            Self::SearchTasks => "Search every Task",
            Self::PreviousTask => "Previous Task",
            Self::NextTask => "Next Task",
            Self::PreviousPrompt => "Previous Prompt",
            Self::NextPrompt => "Next Prompt",
            Self::ToggleSidebar => "Show or hide the sidebar",
            Self::ToggleOutputs => "Show or hide Outputs",
            // On macOS Concierge stays in the menu bar, and its icon's Quit
            // ends it (ADR 0063).
            Self::Quit if cfg!(target_os = "macos") => "Close all windows",
            Self::Quit => "Quit",
        }
    }

    /// One line on what it does, where the label doesn't say it already.
    pub(crate) const fn description(self) -> Option<&'static str> {
        match self {
            Self::SearchTasks => Some("Puts the cursor in the sidebar's search box."),
            Self::PreviousPrompt | Self::NextPrompt => {
                Some("Scrolls the open Task to the message you wrote before or after.")
            }
            Self::Quit if cfg!(target_os = "macos") => {
                Some("Concierge keeps running in the menu bar. Quit it from the menu-bar icon.")
            }
            Self::Quit => Some("Works from any Concierge window."),
            Self::NewChat
            | Self::OpenSettings
            | Self::PreviousTask
            | Self::NextTask
            | Self::ToggleSidebar
            | Self::ToggleOutputs => None,
        }
    }

    /// The keystroke it has until the user picks another.
    pub(crate) fn default_keys(self) -> Keys {
        self.default_keys_in(KeyStyle::HERE)
    }

    /// [`Command::default_keys`] as `style` has it: Ctrl on Linux, ⌘ on
    /// macOS, where the platform has a secondary modifier.
    pub(crate) fn default_keys_in(self, style: KeyStyle) -> Keys {
        match self {
            Self::NewChat => Keys::secondary_in(style, "n"),
            Self::OpenSettings => Keys::secondary_in(style, ","),
            Self::SearchTasks => Keys::secondary_in(style, "k"),
            Self::PreviousTask => Keys::alt("up"),
            Self::NextTask => Keys::alt("down"),
            // Alt+Up and Down are taken by the Tasks; ⌘⇧ selects text on a Mac.
            Self::PreviousPrompt => Keys::prompt_jump_in(style, "up"),
            Self::NextPrompt => Keys::prompt_jump_in(style, "down"),
            Self::ToggleSidebar => Keys::secondary_in(style, "b"),
            Self::ToggleOutputs => Keys::secondary_alt_in(style, "b"),
            Self::Quit => Keys::secondary_in(style, "q"),
        }
    }
}

/// Keystrokes a text field acts on on Linux, which a shortcut would take
/// from it: gpui-component's editing keys and the composers' send keys.
const TEXT_FIELD_KEYS_LINUX: &[&str] = &[
    "enter",
    "shift-enter",
    "ctrl-enter",
    "escape",
    "tab",
    "shift-tab",
    "space",
    "backspace",
    "shift-backspace",
    "ctrl-backspace",
    "alt-backspace",
    "delete",
    "shift-delete",
    "ctrl-delete",
    "alt-delete",
    "up",
    "down",
    "left",
    "right",
    "shift-up",
    "shift-down",
    "shift-left",
    "shift-right",
    "ctrl-left",
    "ctrl-right",
    "ctrl-shift-left",
    "ctrl-shift-right",
    "alt-left",
    "alt-right",
    "alt-shift-left",
    "alt-shift-right",
    "alt-shift-up",
    "alt-shift-down",
    "home",
    "end",
    "shift-home",
    "shift-end",
    "ctrl-home",
    "ctrl-end",
    "ctrl-shift-home",
    "ctrl-shift-end",
    "pageup",
    "pagedown",
    "ctrl-a",
    "ctrl-c",
    "ctrl-x",
    "ctrl-v",
    "ctrl-z",
    "ctrl-y",
    "ctrl-shift-z",
    // Search and Replace in a field.
    "ctrl-f",
    "ctrl-h",
];

/// The same on macOS: gpui-component's bindings there, which use ⌘ where
/// Linux uses Ctrl, and the composers' send keys.
const TEXT_FIELD_KEYS_MAC: &[&str] = &[
    "enter",
    "shift-enter",
    "cmd-enter",
    "escape",
    "tab",
    "shift-tab",
    "space",
    "backspace",
    "shift-backspace",
    "alt-backspace",
    "cmd-backspace",
    "delete",
    "shift-delete",
    "alt-delete",
    "cmd-delete",
    "up",
    "down",
    "left",
    "right",
    "shift-up",
    "shift-down",
    "shift-left",
    "shift-right",
    "alt-left",
    "alt-right",
    "alt-shift-left",
    "alt-shift-right",
    "alt-shift-up",
    "alt-shift-down",
    "cmd-left",
    "cmd-right",
    "cmd-up",
    "cmd-down",
    "cmd-shift-left",
    "cmd-shift-right",
    "cmd-shift-up",
    "cmd-shift-down",
    "cmd-alt-up",
    "cmd-alt-down",
    "home",
    "end",
    "shift-home",
    "shift-end",
    "pageup",
    "pagedown",
    "ctrl-a",
    "ctrl-e",
    "ctrl-shift-a",
    "ctrl-shift-e",
    "cmd-a",
    "cmd-c",
    "cmd-x",
    "cmd-v",
    "cmd-z",
    "cmd-shift-z",
    // Search in a field.
    "cmd-f",
    "cmd-shift-f",
    // Indenting, and the emoji picker.
    "cmd-[",
    "cmd-]",
    "cmd-.",
    "ctrl-cmd-space",
];

/// The keystrokes text fields act on in `style`.
const fn text_field_keys(style: KeyStyle) -> &'static [&'static str] {
    match style {
        KeyStyle::Linux => TEXT_FIELD_KEYS_LINUX,
        KeyStyle::Mac => TEXT_FIELD_KEYS_MAC,
    }
}

/// Text fields act on `keys`, on this platform.
pub(crate) fn text_fields_use(keys: &Keys) -> bool {
    text_fields_use_in(keys, KeyStyle::HERE)
}

/// Text fields act on `keys` in `style`.
pub(crate) fn text_fields_use_in(keys: &Keys, style: KeyStyle) -> bool {
    text_field_keys(style)
        .iter()
        .any(|text| Keys::parse_in(text, style).is_ok_and(|used| used == *keys))
}

/// Why a command's keystroke doesn't do only what it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clash {
    /// Another command has the same keystroke.
    Command(Command),
    /// Text fields act on it, so it does something else while typing.
    TextFields,
}

impl Clash {
    /// The warning Settings shows under the command.
    pub(crate) fn message(self) -> String {
        match self {
            Self::Command(other) => format!("Also the shortcut for {}", other.label()),
            Self::TextFields => "Text fields use this key".to_owned(),
        }
    }
}

/// Which Enter sends a message from a composer, in the Main window and in
/// the Quick panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SendKey {
    /// Enter sends and Shift+Enter adds a new line. Ctrl+Enter (⌘Enter on
    /// macOS) sends too.
    #[default]
    Enter,
    /// Ctrl+Enter sends and Enter adds a new line. On macOS it is ⌘Enter:
    /// the variant keeps its name, and its id in `shortcuts.json`, so a
    /// choice made on one platform means the same on the other.
    CtrlEnter,
}

impl SendKey {
    /// Both, in the order Settings offers them.
    pub(crate) const ALL: [Self; 2] = [Self::Enter, Self::CtrlEnter];

    /// The name `shortcuts.json` keeps it under. Never change one: the
    /// user's choice would be lost.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::CtrlEnter => "ctrl_enter",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.id() == id)
    }

    /// The keys that send.
    pub(crate) const fn label(self) -> &'static str {
        self.label_in(KeyStyle::HERE)
    }

    /// [`SendKey::label`] as `style` writes it.
    pub(crate) const fn label_in(self, style: KeyStyle) -> &'static str {
        match (self, style) {
            (Self::Enter, _) => "Enter",
            (Self::CtrlEnter, KeyStyle::Linux) => "Ctrl+Enter",
            (Self::CtrlEnter, KeyStyle::Mac) => "⌘Enter",
        }
    }

    /// How to start a new line instead.
    pub(crate) const fn detail(self) -> &'static str {
        self.detail_in(KeyStyle::HERE)
    }

    /// [`SendKey::detail`] as `style` writes it.
    pub(crate) const fn detail_in(self, style: KeyStyle) -> &'static str {
        match (self, style) {
            (Self::Enter, KeyStyle::Linux) => "Shift+Enter adds a new line.",
            (Self::Enter, KeyStyle::Mac) => "⇧Enter adds a new line.",
            (Self::CtrlEnter, _) => "Enter adds a new line.",
        }
    }

    /// The start of the composer's hint.
    pub(crate) const fn hint(self) -> &'static str {
        self.hint_in(KeyStyle::HERE)
    }

    /// [`SendKey::hint`] as `style` writes it.
    pub(crate) const fn hint_in(self, style: KeyStyle) -> &'static str {
        match (self, style) {
            (Self::Enter, _) => "Enter to send",
            (Self::CtrlEnter, KeyStyle::Linux) => "Ctrl+Enter to send",
            (Self::CtrlEnter, KeyStyle::Mac) => "⌘Enter to send",
        }
    }

    /// The Quick panel's hint under an answer.
    pub(crate) const fn quick_panel_hint(self) -> &'static str {
        self.quick_panel_hint_in(KeyStyle::HERE)
    }

    /// [`SendKey::quick_panel_hint`] as `style` writes it.
    pub(crate) const fn quick_panel_hint_in(self, style: KeyStyle) -> &'static str {
        match (self, style) {
            (Self::Enter, _) => "Enter asks · Esc closes",
            (Self::CtrlEnter, KeyStyle::Linux) => "Ctrl+Enter asks · Esc closes",
            (Self::CtrlEnter, KeyStyle::Mac) => "⌘Enter asks · Esc closes",
        }
    }

    /// Whether an Enter with `shift` and `secondary` held, the secondary
    /// modifier being Ctrl on Linux and ⌘ on macOS, sends the message. When
    /// it doesn't, the composer adds a new line.
    pub(crate) const fn sends(self, shift: bool, secondary: bool) -> bool {
        match self {
            Self::Enter => !shift,
            Self::CtrlEnter => secondary && !shift,
        }
    }
}

/// The send key's key in `shortcuts.json`.
const SEND_KEY: &str = "send_key";

/// The key of the shortcuts the user changed in `shortcuts.json`.
const KEYS: &str = "keys";

/// The in-app shortcuts and the send key: the defaults, and what the user
/// changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Shortcuts {
    send_key: SendKey,
    /// The keystrokes the user picked, each different from its command's
    /// default.
    changed: BTreeMap<Command, Keys>,
}

impl Shortcuts {
    /// The keystroke `command` has.
    pub(crate) fn keys(&self, command: Command) -> Keys {
        self.changed
            .get(&command)
            .cloned()
            .unwrap_or_else(|| command.default_keys())
    }

    /// Every command with its keystroke.
    pub(crate) fn bindings(&self) -> impl Iterator<Item = (Command, Keys)> + '_ {
        Command::ALL
            .into_iter()
            .map(|command| (command, self.keys(command)))
    }

    /// `command` has its default keystroke.
    pub(crate) fn is_default(&self, command: Command) -> bool {
        !self.changed.contains_key(&command)
    }

    /// Some command has a keystroke the user picked.
    pub(crate) fn any_changed(&self) -> bool {
        !self.changed.is_empty()
    }

    pub(crate) const fn send_key(&self) -> SendKey {
        self.send_key
    }

    /// These shortcuts with `command` on `keys`. Picking the default
    /// forgets the change.
    #[must_use]
    pub(crate) fn rebind(&self, command: Command, keys: Keys) -> Self {
        let mut changed = self.changed.clone();
        if keys == command.default_keys() {
            changed.remove(&command);
        } else {
            changed.insert(command, keys);
        }
        Self {
            changed,
            ..self.clone()
        }
    }

    /// These shortcuts with `command` back on its default.
    #[must_use]
    pub(crate) fn reset(&self, command: Command) -> Self {
        self.rebind(command, command.default_keys())
    }

    /// These shortcuts with every command back on its default. The send
    /// key stays: it is a choice of its own.
    #[must_use]
    pub(crate) fn reset_all(&self) -> Self {
        Self {
            send_key: self.send_key,
            changed: BTreeMap::new(),
        }
    }

    /// These shortcuts sending with `send_key`.
    #[must_use]
    pub(crate) fn with_send_key(&self, send_key: SendKey) -> Self {
        Self {
            send_key,
            ..self.clone()
        }
    }

    /// Why `command`'s keystroke doesn't do only what it says, if it
    /// doesn't: another command on it first, in Settings' order.
    pub(crate) fn clash(&self, command: Command) -> Option<Clash> {
        let keys = self.keys(command);
        Command::ALL
            .into_iter()
            .find(|other| *other != command && self.keys(*other) == keys)
            .map(Clash::Command)
            .or_else(|| text_fields_use(&keys).then_some(Clash::TextFields))
    }

    /// `shortcuts.json`'s text: only what differs from the defaults.
    pub(crate) fn to_json(&self) -> String {
        let mut saved = Map::new();
        if self.send_key != SendKey::default() {
            saved.insert(
                SEND_KEY.to_owned(),
                Value::String(self.send_key.id().to_owned()),
            );
        }
        if !self.changed.is_empty() {
            let keys = self
                .changed
                .iter()
                .map(|(command, keys)| (command.id().to_owned(), Value::String(keys.to_gpui())))
                .collect();
            saved.insert(KEYS.to_owned(), Value::Object(keys));
        }
        serde_json::to_string_pretty(&Value::Object(saved)).unwrap_or_default()
    }

    /// The shortcuts `text` holds, and a warning for each part of it this
    /// version can't use, which is left out: an unknown command or send
    /// key, or a keystroke that doesn't parse. Only text that isn't a JSON
    /// object is an error.
    pub(crate) fn from_json(text: &str) -> Result<(Self, Vec<String>), serde_json::Error> {
        let saved: Map<String, Value> = serde_json::from_str(text)?;
        let mut warnings = Vec::new();
        let send_key = match saved.get(SEND_KEY) {
            None => SendKey::default(),
            Some(value) => value
                .as_str()
                .and_then(SendKey::from_id)
                .unwrap_or_else(|| {
                    warnings.push(format!("ignoring the send key {value}, which isn't one"));
                    SendKey::default()
                }),
        };
        let mut shortcuts = Self {
            send_key,
            changed: BTreeMap::new(),
        };
        let Some(keys) = saved.get(KEYS) else {
            return Ok((shortcuts, warnings));
        };
        let Some(keys) = keys.as_object() else {
            warnings.push(format!("ignoring \"{KEYS}\", which isn't an object"));
            return Ok((shortcuts, warnings));
        };
        for (id, value) in keys {
            let Some(command) = Command::from_id(id) else {
                warnings.push(format!(
                    "ignoring the shortcut for \"{id}\", a command this version doesn't have"
                ));
                continue;
            };
            match value.as_str().map(Keys::parse) {
                Some(Ok(keys)) => shortcuts = shortcuts.rebind(command, keys),
                Some(Err(error)) => {
                    warnings.push(format!("ignoring the shortcut for \"{id}\": {error}"));
                }
                None => warnings.push(format!(
                    "ignoring the shortcut for \"{id}\", which isn't text"
                )),
            }
        }
        Ok((shortcuts, warnings))
    }
}

#[cfg(test)]
mod tests;
