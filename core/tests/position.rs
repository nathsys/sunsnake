use sunsnake_core::*;

fn fen(s: &str) -> Position {
    Position::from_fen(s).expect("test FEN should be valid")
}

/// Plays UCI moves on `p` and returns the halfmove clock after each one.
fn clocks(p: &mut Position, moves: &[&str]) -> Vec<u8> {
    moves
        .iter()
        .map(|m| {
            let mv = parse_move(p, m).unwrap_or_else(|| panic!("illegal move {m}"));
            make_move_dyn(p, mv);
            p.halfmove
        })
        .collect()
}

#[test]
fn halfmove_read_from_fen() {
    assert_eq!(fen("8/8/8/4k3/8/8/8/4K2R w K - 37 80").halfmove, 37);
    assert_eq!(Position::default().halfmove, 0);
}

#[test]
fn halfmove_defaults_to_zero_when_missing_or_invalid() {
    assert_eq!(fen("8/8/8/4k3/8/8/8/4K2R w K -").halfmove, 0, "short FEN without clocks");
    assert_eq!(fen("8/8/8/4k3/8/8/8/4K2R w K - x 1").halfmove, 0, "non-numeric clock");
    assert_eq!(fen("8/8/8/4k3/8/8/8/4K2R w K - -5 1").halfmove, 0, "negative clock");
}

#[test]
fn halfmove_above_255_clamps() {
    assert_eq!(fen("8/8/8/4k3/8/8/8/4K2R w K - 300 1").halfmove, 255);
}

#[test]
fn quiet_piece_moves_increment_pawn_moves_reset() {
    let mut p = Position::default();
    assert_eq!(clocks(&mut p, &["g1f3", "g8f6", "b1c3", "e7e5", "f3g1"]), [1, 2, 3, 0, 1]);
}

#[test]
fn captures_reset_clock() {
    // 1. e4 d5 2. Nc3 Nf6 3. exd5
    let mut p = Position::default();
    assert_eq!(clocks(&mut p, &["e2e4", "d7d5", "b1c3", "g8f6", "e4d5"]), [0, 0, 1, 2, 0]);
    // A piece capturing a piece also resets: Nxd5
    assert_eq!(clocks(&mut p, &["f6d5", "c3d5"]), [0, 0]);
}

#[test]
fn en_passant_resets_clock() {
    let mut p = fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 12 40");
    assert_eq!(clocks(&mut p, &["e5d6"]), [0]);
}

#[test]
fn castling_increments_clock() {
    let mut p = fen("4k3/8/8/8/8/8/8/4K2R w K - 5 30");
    assert_eq!(clocks(&mut p, &["e1g1"]), [6]);
}

#[test]
fn clock_saturates_instead_of_overflowing() {
    let mut p = fen("4k3/8/8/8/8/8/8/4K2R w - - 255 200");
    assert_eq!(clocks(&mut p, &["h1h2", "e8d8"]), [255, 255]);
}

#[test]
fn clock_is_not_part_of_the_hash() {
    let a = fen("4k3/8/8/8/8/8/8/4K2R w - - 0 1");
    let b = fen("4k3/8/8/8/8/8/8/4K2R w - - 42 1");
    assert_eq!(a.hash, b.hash, "same position with different clocks must hash the same");

    // Shuffle knights back and forth: same position, same hash, larger clock.
    let mut p = Position::default();
    let start = p.hash;
    clocks(&mut p, &["g1f3", "g8f6", "f3g1", "f6g8"]);
    assert_eq!((p.hash, p.halfmove), (start, 4));
}
