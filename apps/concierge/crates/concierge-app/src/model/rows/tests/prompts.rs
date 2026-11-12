//! The prompts the timeline's rail ticks, and the reply each previews.

use concierge_client::Author;
use ensemblr_ui::timeline::rail::Place;

use super::{finish, says, shown, timeline};
use crate::model::rows::rail_prompts;

#[test]
fn the_rail_ticks_each_prompt_with_the_start_of_its_reply() {
    let mut history = timeline(vec![
        says(Author::User, "Sort my invoices\nby month"),
        says(Author::Claude, "Looking at **March** first."),
        says(Author::Claude, "Done."),
        says(Author::User, "Now April"),
    ]);
    finish(&mut history);
    let rows = shown(&history, false);
    let prompts = rail_prompts(&rows, &history);
    let titles: Vec<&str> = prompts.iter().map(|prompt| prompt.title.as_ref()).collect();
    assert_eq!(titles, ["Sort my invoices", "Now April"]);
    assert_eq!(prompts[0].reply.as_ref(), "Looking at March first.");
    assert_eq!(prompts[1].reply.as_ref(), "");
    // Each tick jumps to its prompt's own row.
    assert!(prompts[0].place < prompts[1].place);
    let Place::Row(row) = prompts[1].place else {
        panic!("every prompt is a row: {prompts:?}");
    };
    assert!(
        matches!(rows[row], crate::model::rows::Row::Item { item: 3, .. }),
        "{rows:?}"
    );
}
