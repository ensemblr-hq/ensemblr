//! The shortcut reference as plain data (phase 15, Builder B): every
//! command's and binding's keys from the table, by scope (Global, Menus,
//! Workspace, Composer, Board, Dialogs, Autocomplete, Pickers), as this
//! platform writes them, and a filter.
//!
//! A chord with no key context is Global. A context chord takes its
//! context's scope: the Board's, the composers', and the rest of a
//! Workspace's (the sidebar's list, the chat tabs, the dock, the code
//! surface). The keys menus, dialogs, autocomplete and pickers answer
//! themselves come from `strings::shortcuts::BUILT_IN`.

use crate::command::{self, BOARD_CONTEXT, Command, Keys, WINDOW_CONTEXT, chat, menus, review};
use crate::strings::{commands, shortcuts as words};

/// Where a shortcut works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Scope {
    /// Everywhere in the window.
    Global,
    /// In an open menu.
    Menus,
    /// In a Workspace: the sidebar, the chat tabs, the dock, the code.
    Workspace,
    /// In a composer.
    Composer,
    /// On the Board.
    Board,
    /// In a dialog.
    Dialogs,
    /// In the composer's `@`, `/` and `#` suggestions.
    Autocomplete,
    /// In the palette, the model picker and the Open in menu.
    Pickers,
}

impl Scope {
    /// Every scope, in the reference's order.
    pub(crate) const ALL: [Self; 8] = [
        Self::Global,
        Self::Menus,
        Self::Workspace,
        Self::Composer,
        Self::Board,
        Self::Dialogs,
        Self::Autocomplete,
        Self::Pickers,
    ];
}

/// One shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shortcut {
    /// Where it works.
    pub(crate) scope: Scope,
    /// What it does.
    pub(crate) label: String,
    /// Its keys, one cap each.
    pub(crate) caps: Vec<String>,
}

/// The scope a chord bound in `context` works in.
fn scope_of(context: &str) -> Scope {
    match context {
        BOARD_CONTEXT => Scope::Board,
        WINDOW_CONTEXT => Scope::Global,
        chat::COMPOSER_CONTEXT | review::COMPOSER_CONTEXT => Scope::Composer,
        _ => Scope::Workspace,
    }
}

/// `command`'s shortcut on macOS (`mac`) or Linux, if it has keys there.
fn shortcut(command: &Command, mac: bool) -> Option<Shortcut> {
    let (scope, chord) = match command.keys {
        Keys::None => return None,
        Keys::Global(chord) => (Scope::Global, chord),
        Keys::Platform { mac: on_mac, linux } => (Scope::Global, if mac { on_mac } else { linux }),
        Keys::Context(context, chord) => (scope_of(context), chord),
    };
    // `cmd-` chords are the macOS app menu's own.
    if !mac
        && (chord.starts_with("cmd-") || chord.contains("-cmd-") || !menus::on_linux(command.id))
    {
        return None;
    }
    Some(Shortcut {
        scope,
        // The ellipsis stays: "Create Workspace from" without it trails off.
        label: commands::label(command.id).to_owned(),
        caps: words::caps(chord, mac),
    })
}

/// Every shortcut, as `mac` or Linux writes them: the table's, then the
/// built-in ones.
pub(crate) fn reference(mac: bool) -> Vec<Shortcut> {
    let table = command::all().filter_map(|command| shortcut(command, mac));
    let built_in = words::BUILT_IN
        .iter()
        .map(|(scope, label, chord)| Shortcut {
            scope: *scope,
            label: (*label).to_owned(),
            caps: words::caps(chord, mac),
        });
    table.chain(built_in).collect()
}

/// `shortcuts` that match `filter`, by what they do, their keys or their
/// scope, ignoring case, in [`Scope::ALL`]'s order with the empty scopes
/// left out.
pub(crate) fn filtered<'a>(
    shortcuts: &'a [Shortcut],
    filter: &str,
) -> Vec<(Scope, Vec<&'a Shortcut>)> {
    let filter = filter.trim().to_lowercase();
    let matches = |shortcut: &Shortcut| {
        filter.is_empty()
            || shortcut.label.to_lowercase().contains(&filter)
            || words::scope(shortcut.scope)
                .to_lowercase()
                .contains(&filter)
            || shortcut.caps.concat().to_lowercase().contains(&filter)
    };
    Scope::ALL
        .into_iter()
        .map(|scope| {
            let rows: Vec<&Shortcut> = shortcuts
                .iter()
                .filter(|shortcut| shortcut.scope == scope && matches(shortcut))
                .collect();
            (scope, rows)
        })
        .filter(|(_, rows)| !rows.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Scope, filtered, reference};

    #[test]
    fn the_reference_covers_every_chord_of_the_table_in_its_scope() {
        let mac = reference(true);
        let linux = reference(false);

        let find = |rows: &[super::Shortcut], label: &str| {
            rows.iter()
                .find(|shortcut| shortcut.label == label)
                .cloned()
                .unwrap_or_else(|| panic!("no {label}"))
        };
        let palette = find(&mac, "Command Palette…");
        assert_eq!(
            (palette.scope, palette.caps),
            (Scope::Global, vec!["⌘".to_owned(), "K".to_owned()])
        );
        assert_eq!(find(&linux, "Command Palette…").caps, ["Ctrl", "K"]);
        assert_eq!(find(&mac, "Select Left").scope, Scope::Board);
        assert_eq!(find(&mac, "Create Workspace from…").scope, Scope::Global);
        assert!(mac.iter().any(|shortcut| shortcut.label == "Hide Ensemblr"));
        assert!(
            !linux
                .iter()
                .any(|shortcut| shortcut.label == "Hide Ensemblr")
        );
        assert!(
            linux
                .iter()
                .any(|shortcut| shortcut.scope == Scope::Pickers)
        );
    }

    #[test]
    fn the_filter_keeps_matching_rows_in_scope_order() {
        let rows = reference(false);

        let tabs = filtered(&rows, "TAB");

        assert_ne!(tabs, []);
        assert!(tabs.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(tabs.iter().flat_map(|(_, rows)| rows).all(|row| {
            format!("{} {}", row.label, row.caps.concat())
                .to_lowercase()
                .contains("tab")
                || crate::strings::shortcuts::scope(row.scope)
                    .to_lowercase()
                    .contains("tab")
        }));
        assert_eq!(filtered(&rows, "no such shortcut at all"), []);
    }
}
