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

#[test]
fn the_panel_fits_beside_a_wide_history() {
    assert!(super::outputs_fit(1280., 252.));
    assert!(super::outputs_fit(800., 0.));
}

#[test]
fn the_panel_folds_away_in_a_narrow_window() {
    assert!(!super::outputs_fit(1000., 252.));
    assert!(!super::outputs_fit(760., 0.));
}
