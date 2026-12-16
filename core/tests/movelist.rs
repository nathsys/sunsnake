use sunsnake_core::*;

#[test]
fn move_to_front_keeps_order_of_the_rest() {
    let mut list = generate_moves_dyn(&Position::default());
    let before: Vec<Move> = list.to_vec();
    assert!(before.len() > 4, "start position should have plenty of moves");

    list.move_to_front(Some(before[3]));

    assert_eq!(list.len(), before.len(), "length must not change");
    assert_eq!(list[0], before[3], "chosen move goes first");
    assert_eq!(&list[1..4], &before[0..3], "moves before it shift back by one, in order");
    assert_eq!(&list[4..], &before[4..], "moves after it are untouched");
}

#[test]
fn move_to_front_of_first_move_is_a_no_op() {
    let mut list = generate_moves_dyn(&Position::default());
    let before: Vec<Move> = list.to_vec();
    list.move_to_front(Some(before[0]));
    assert_eq!(&list[..], &before[..]);
}

#[test]
fn move_to_front_ignores_none_and_missing_moves() {
    let mut list = generate_moves_dyn(&Position::default());
    let before: Vec<Move> = list.to_vec();

    list.move_to_front(None);
    assert_eq!(&list[..], &before[..], "None leaves the list unchanged");

    let missing = encode(0, 0, QUIET); // h1h1, never legal
    assert!(!before.contains(&missing));
    list.move_to_front(Some(missing));
    assert_eq!(&list[..], &before[..], "a move not in the list leaves it unchanged");
}

#[test]
fn move_to_front_chains() {
    let mut list = generate_moves_dyn(&Position::default());
    let (a, b) = (list[5], list[7]);
    list.move_to_front(Some(a)).move_to_front(Some(b));
    assert_eq!((list[0], list[1]), (b, a), "last call wins the front, previous one is second");
}
