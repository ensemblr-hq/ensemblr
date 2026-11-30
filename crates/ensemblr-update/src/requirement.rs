//! Reading a designated requirement out of `codesign`'s output. Pure, so it
//! is tested on every platform.

/// The text `codesign -d -r-` puts before a designated requirement.
const DESIGNATED_PREFIX: &str = "designated => ";

/// Finds the designated requirement in the output of `codesign -d -r- <path>`,
/// which holds the line `designated => <requirement>`. `codesign` writes the
/// line as a comment, `# designated => …`, when the signature carries no
/// explicit requirement and it derives one, as it does for an ad-hoc one.
///
/// Returns `None` when there is no such line or the requirement is empty.
#[must_use]
pub fn parse_designated_requirement(output: &str) -> Option<String> {
    output
        .lines()
        .find_map(|line| {
            line.trim_start_matches("# ")
                .strip_prefix(DESIGNATED_PREFIX)
        })
        .map(str::trim)
        .filter(|requirement| !requirement.is_empty())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_requirement_of_a_developer_id_app_is_read() {
        let output = "Executable=/Applications/Ensemblr.app/Contents/MacOS/Ensemblr\n\
            designated => identifier \"dev.ensemblr.app\" and anchor apple generic and certificate leaf[subject.OU] = MSU5X4VMMP\n";
        assert_eq!(
            parse_designated_requirement(output).as_deref(),
            Some(
                "identifier \"dev.ensemblr.app\" and anchor apple generic and certificate leaf[subject.OU] = MSU5X4VMMP"
            )
        );
    }

    #[test]
    fn an_ad_hoc_apps_cdhash_requirement_is_read() {
        let output = "designated => cdhash H\"0123abcd\"\n";
        assert_eq!(
            parse_designated_requirement(output).as_deref(),
            Some("cdhash H\"0123abcd\"")
        );
    }

    #[test]
    fn a_derived_requirement_written_as_a_comment_is_read() {
        let output = "# designated => cdhash H\"01\" or cdhash H\"02\"\n\nExecutable=/x/App.app/Contents/MacOS/App";
        assert_eq!(
            parse_designated_requirement(output).as_deref(),
            Some("cdhash H\"01\" or cdhash H\"02\"")
        );
    }

    #[test]
    fn a_requirement_with_comments_is_read_whole() {
        let printed = "designated => identifier \"dev.ensemblr.app\" and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] /* exists */ and certificate leaf[field.1.2.840.113635.100.6.1.13] /* exists */ and certificate leaf[subject.OU] = MSU5X4VMMP\n";
        let requirement = parse_designated_requirement(printed).expect("requirement");
        assert!(requirement.contains("/* exists */ and certificate leaf[subject.OU] = MSU5X4VMMP"));
    }

    #[test]
    fn output_without_one_is_none() {
        assert_eq!(parse_designated_requirement(""), None);
        assert_eq!(
            parse_designated_requirement("code object is not signed at all\n"),
            None
        );
        assert_eq!(parse_designated_requirement("designated => \n"), None);
    }
}
