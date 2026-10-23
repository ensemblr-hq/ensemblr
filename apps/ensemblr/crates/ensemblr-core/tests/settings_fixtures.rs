//! The real `.ensemblr/settings.toml` files: this repository's and Ensemblr
//! 0.2's own, copied as they are.

const REAL: [(&str, &str); 2] = [
    (
        "concierge",
        include_str!("fixtures/concierge.settings.toml"),
    ),
    (
        "ensemblr-0.2",
        include_str!("fixtures/ensemblr-0.2.settings.toml"),
    ),
];

#[test]
fn a_real_file_survives_toml_edit_byte_for_byte() {
    for (name, text) in REAL {
        let document: toml_edit::DocumentMut = text.parse().unwrap();

        assert_eq!(document.to_string(), text, "{name}");
    }
}
