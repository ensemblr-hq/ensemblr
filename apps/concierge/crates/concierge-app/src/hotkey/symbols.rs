//! A shortcut's keys as macOS writes them: `⌃⌥Space` for the XDG
//! notation's `CTRL+ALT+space`. Plain text, so its tests run anywhere; only
//! macOS shows it.

/// The modifiers in the order macOS lists them: each one's symbol and the
/// names the XDG notation gives it.
const MODIFIERS: [(&str, &[&str]); 4] = [
    ("⌃", &["CTRL", "CONTROL"]),
    ("⌥", &["ALT", "OPTION"]),
    ("⇧", &["SHIFT"]),
    ("⌘", &["LOGO", "SUPER", "CMD", "COMMAND"]),
];

/// `trigger`, in the XDG shortcuts notation, as macOS writes it: the
/// modifiers' symbols in macOS's order, then the key, with nothing between.
pub(super) fn mac_keys(trigger: &str) -> String {
    let tokens: Vec<&str> = trigger
        .split('+')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    let Some((key, held)) = tokens.split_last() else {
        return String::new();
    };
    let modifiers = MODIFIERS.iter().filter(|(_, names)| {
        held.iter()
            .any(|token| names.iter().any(|name| name.eq_ignore_ascii_case(token)))
    });
    modifiers
        .map(|(symbol, _)| (*symbol).to_owned())
        .chain([key_name(key)])
        .collect()
}

/// What a key cap says for the key `key`: a letter in upper case, a named
/// key with a capital, such as `Space`.
fn key_name(key: &str) -> String {
    let mut letters = key.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::mac_keys;

    #[test]
    fn the_quick_panels_keys_read_as_a_mac_writes_them() {
        assert_eq!(mac_keys("CTRL+ALT+space"), "⌃⌥Space");
        assert_eq!(mac_keys("CTRL+ALT+S"), "⌃⌥S");
    }

    #[test]
    fn modifiers_come_in_the_order_a_mac_lists_them() {
        assert_eq!(mac_keys("LOGO+SHIFT+k"), "⇧⌘K");
        assert_eq!(mac_keys("ALT+CTRL+space"), "⌃⌥Space");
    }

    #[test]
    fn a_trigger_with_no_key_reads_as_nothing() {
        assert_eq!(mac_keys(""), "");
        assert_eq!(mac_keys("+"), "");
    }
}
