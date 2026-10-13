use std::path::Path;

use super::file_location;

#[test]
fn a_file_only_another_machine_has_says_on_that_machine_instead_of_its_folder() {
    let path = Path::new("/home/ada/Taxes/a.pdf");

    assert_eq!(
        file_location(path, Some("desktop")),
        (
            "On desktop: /home/ada/Taxes/a.pdf".to_owned(),
            "On desktop".to_owned()
        )
    );
}

#[test]
fn a_file_here_says_its_folder_and_its_whole_path() {
    let path = Path::new("/home/ada/Taxes/a.pdf");

    assert_eq!(
        file_location(path, None),
        (
            "/home/ada/Taxes/a.pdf".to_owned(),
            "/home/ada/Taxes".to_owned()
        )
    );
}
