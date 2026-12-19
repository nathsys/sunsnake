use sunsnake::see::see_ge;
use sunsnake_core::{Position, parse_move};

fn see(fen: &str, mv: &str, threshold: i32) -> bool {
    let pos = Position::from_fen(fen).unwrap();
    let m = parse_move(&pos, mv).unwrap_or_else(|| panic!("{mv} is not legal"));
    see_ge(&pos, m, threshold)
}

#[test]
fn free_pawn_wins_a_pawn() {
    let fen = "4k3/8/8/3p4/8/8/8/3QK3 w - - 0 1";
    assert!(see(fen, "d1d5", 100));
    assert!(!see(fen, "d1d5", 101));
}

#[test]
fn pawn_takes_defended_pawn_is_even() {
    let fen = "4k3/8/4p3/3p4/4P3/8/8/4K3 w - - 0 1";
    assert!(see(fen, "e4d5", 0));
    assert!(!see(fen, "e4d5", 1));
}

#[test]
fn queen_takes_defended_pawn_loses() {
    let fen = "4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1";
    assert!(!see(fen, "d1d5", 0));
    assert!(see(fen, "d1d5", -800));
}

#[test]
fn knight_takes_rook_defended_by_pawn_still_wins() {
    let fen = "4k3/8/4p3/3r4/8/4N3/8/4K3 w - - 0 1";
    assert!(see(fen, "e3d5", 200));
    assert!(!see(fen, "e3d5", 201));
}

#[test]
fn xray_rook_behind_supports_the_capture() {
    // Rxd5 Rxd5 Rxd5 wins the pawn because the second rook backs up the first.
    let fen = "3rk3/8/8/3p4/8/8/3R4/3RK3 w - - 0 1";
    assert!(see(fen, "d2d5", 100));
    let without_backup = "3rk3/8/8/3p4/8/8/3R4/4K3 w - - 0 1";
    assert!(!see(without_backup, "d2d5", 0));
}

#[test]
fn king_cannot_recapture_into_a_defended_square() {
    // After Nxf7 the king cannot take back because the bishop guards f7.
    let fen = "4k3/5p2/8/6N1/2B5/8/8/4K3 w - - 0 1";
    assert!(see(fen, "g5f7", 100));
}

#[test]
fn en_passant_counts_as_winning_a_pawn() {
    let fen = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1";
    assert!(see(fen, "e5d6", 100));
}

#[test]
fn quiet_move_to_attacked_square_loses_the_piece() {
    let fen = "4k3/8/4p3/8/8/8/8/3QK3 w - - 0 1";
    assert!(!see(fen, "d1d5", 0));
    assert!(see(fen, "d1d4", 0));
}

#[test]
fn hidden_rook_joins_the_exchange() {
    // Nxd5 Rxd5 Rxd5 Rxd5: black's rook on d8 only attacks d5 once the rook in front has captured.
    let fen = "3rk3/3r4/8/3p4/8/2N5/3R4/4K3 w - - 0 1";
    assert!(!see(fen, "c3d5", 0));
    assert!(see(fen, "c3d5", -200));
    assert!(!see(fen, "c3d5", -199));
}
