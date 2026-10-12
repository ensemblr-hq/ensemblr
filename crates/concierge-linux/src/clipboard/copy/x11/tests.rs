use super::*;

fn atoms() -> Atoms {
    Atoms {
        CLIPBOARD: 10,
        TARGETS: 11,
        INCR: 12,
    }
}

fn transfer(length: usize) -> Transfer {
    Transfer {
        requestor: 1,
        property: 2,
        target: 3,
        bytes: vec![0; length].into(),
        sent: 0,
        done: false,
        last_read: Instant::now(),
    }
}

#[test]
fn a_piece_fits_in_the_largest_request_the_server_takes() {
    assert_eq!(chunk_size(262_140), 262_140 - CHANGE_PROPERTY_HEADER);
    assert_eq!(chunk_size(16 << 20), MAX_CHUNK);
    assert_eq!(chunk_size(0), 1);
}

#[test]
fn a_picture_is_sent_in_pieces_and_ends_with_an_empty_one() {
    let mut transfer = transfer(10);

    let pieces: Vec<_> = std::iter::from_fn(|| transfer.next_piece(4)).collect();

    assert_eq!(pieces, [0..4, 4..8, 8..10, 10..10]);
}

#[test]
fn a_picture_the_size_of_a_piece_still_ends_with_an_empty_one() {
    let mut transfer = transfer(8);

    let pieces: Vec<_> = std::iter::from_fn(|| transfer.next_piece(4)).collect();

    assert_eq!(pieces, [0..4, 4..8, 8..8]);
}

#[test]
fn targets_lists_itself_and_every_type_the_picture_is_offered_as() {
    let offered = [(20, Arc::from(&b"png"[..])), (21, Arc::from(&b"jpeg"[..]))];

    assert_eq!(
        answer(atoms().TARGETS, &atoms(), &offered),
        Answer::Targets(vec![11, 20, 21])
    );
}

#[test]
fn a_paste_gets_the_picture_as_the_type_it_asks_for() {
    let offered = [(20, Arc::from(&b"png"[..])), (21, Arc::from(&b"jpeg"[..]))];

    assert_eq!(answer(21, &atoms(), &offered), Answer::Data(&offered[1].1));
}

#[test]
fn a_type_the_picture_isnt_offered_as_is_refused() {
    let offered = [(20, Arc::from(&b"png"[..]))];

    assert_eq!(answer(99, &atoms(), &offered), Answer::Refuse);
}
