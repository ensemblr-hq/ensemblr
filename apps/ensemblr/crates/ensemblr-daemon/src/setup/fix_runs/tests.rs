use super::device_code;

fn lines(text: &[&str]) -> Vec<String> {
    text.iter().map(|line| (*line).to_owned()).collect()
}

#[test]
fn the_code_and_address_come_from_what_gh_prints_without_a_terminal() {
    let printed = lines(&[
        "",
        "! First copy your one-time code: ABCD-1234",
        "Open this URL to continue in your web browser: https://github.com/login/device",
    ]);

    assert_eq!(
        device_code(&printed),
        Some((
            "ABCD-1234".to_owned(),
            "https://github.com/login/device".to_owned()
        ))
    );
}

#[test]
fn the_code_waits_for_both_lines() {
    assert_eq!(device_code(&lines(&[])), None);
    assert_eq!(
        device_code(&lines(&["! First copy your one-time code: ABCD-1234"])),
        None
    );
}
