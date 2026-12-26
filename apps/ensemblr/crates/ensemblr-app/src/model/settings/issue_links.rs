//! The search over what a repository can take issues from (ADR 0278). What a
//! link takes, and whether something is linked, the daemon has worked out.

use ensemblr_client::integrations::LinkChoice;

/// The `choices` that match every word of `text`, in a name, a key or an
/// organization; all of them for no text.
pub(crate) fn search(choices: &[LinkChoice], text: &str) -> Vec<LinkChoice> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    choices
        .iter()
        .filter(|choice| {
            let said = format!(
                "{} {} {}",
                choice.link.name, choice.key, choice.organization
            )
            .to_lowercase();
            words.iter().all(|word| said.contains(word))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::integrations::{IssueLink, LinkKind};

    use super::*;

    #[test]
    fn a_search_looks_at_the_name_the_key_and_the_organization() {
        let choice = |name: &str, key: &str, organization: &str| LinkChoice {
            link: IssueLink {
                kind: LinkKind::Container,
                id: name.to_owned(),
                name: name.to_owned(),
                teams: Vec::new(),
            },
            key: key.to_owned(),
            organization: organization.to_owned(),
            linked: false,
        };
        let choices = [
            choice("Website", "WEB", "Acme"),
            choice("Website", "SHOP", "Globex"),
            choice("Operations", "OPS", "Acme"),
        ];
        let found = |text| -> Vec<String> {
            let found = search(&choices, text);
            found.into_iter().map(|choice| choice.key).collect()
        };
        assert_eq!(found(""), ["WEB", "SHOP", "OPS"]);
        assert_eq!(found("site ACME"), ["WEB"]);
        assert_eq!(found("ops"), ["OPS"]);
        assert_eq!(found("web globex shop"), ["SHOP"]);
        assert_eq!(found("nothing"), [""; 0]);
    }
}
