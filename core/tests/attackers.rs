use sunsnake_core::Position;

/// Square index from a name like "e4", with h1 as bit 0.
fn sq(name: &str) -> usize {
    let b = name.as_bytes();
    (b[1] - b'1') as usize * 8 + (b'h' - b[0]) as usize
}

fn squares(names: &[&str]) -> u64 {
    names.iter().fold(0, |bb, n| bb | 1 << sq(n))
}

fn attackers(fen: &str, target: &str) -> u64 {
    let pos = Position::from_fen(fen).unwrap();
    pos.attackers_to(sq(target), pos.occ)
}

#[test]
fn finds_attackers_of_both_colours() {
    let fen = "4k3/8/3p1n2/4p3/3P1B2/5N2/8/4K2R w - - 0 1";
    assert_eq!(attackers(fen, "e5"), squares(&["d4", "f4", "f3", "d6"]));
}

#[test]
fn pawns_attack_diagonally_forward_only() {
    let fen = "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1";
    assert_eq!(attackers(fen, "d5"), squares(&["e4"]));
    assert_eq!(attackers(fen, "e4"), squares(&["d5"]));
    assert_eq!(attackers(fen, "e6"), 0);
}

#[test]
fn removing_a_slider_reveals_the_one_behind() {
    let pos = Position::from_fen("4k3/4r3/8/8/8/8/4R3/4R1K1 w - - 0 1").unwrap();
    assert_eq!(pos.attackers_to(sq("e5"), pos.occ), squares(&["e7", "e2"]));
    let occ = pos.occ & !(1 << sq("e2"));
    assert_eq!(pos.attackers_to(sq("e5"), occ), squares(&["e7", "e1"]));
}

#[test]
fn kings_and_knights_are_included() {
    let fen = "8/8/8/3k4/8/4N3/8/4K3 w - - 0 1";
    assert_eq!(attackers(fen, "d4"), squares(&["d5"]));
    assert_eq!(attackers(fen, "d2"), squares(&["e1"]));
    assert_eq!(attackers(fen, "c4"), squares(&["d5", "e3"]));
}
