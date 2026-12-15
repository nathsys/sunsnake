mod common;
use common::Mock;
use sunsnake::search::Search;

use sunsnake_core::*;

/// Best move in UCI notation at a fixed depth, or "0000" when there is none.
fn best(fen: &str, depth: i32) -> String {
    let pos = Position::from_fen(fen).expect("test FEN should be valid");
    Search::new(&mut Mock::default()).search(&pos, depth).map_or("0000".into(), |m| move_to_string(m).to_string())
}

#[test]
fn mate_in_one() {
    assert_eq!(best("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 2), "a1a8");
}

#[test]
fn scholars_mate() {
    let fen = "r1bqkbnr/pppp1ppp/2n5/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 2 3";
    assert_eq!(best(fen, 4), "h5f7");
}

#[test]
fn takes_free_queen() {
    assert_eq!(best("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 2), "d1d5");
}

#[test]
fn avoids_defended_pawn() {
    // Qxd5 wins a pawn but loses the queen to cxd5.
    assert_ne!(best("4k3/8/2p5/3p4/8/8/8/3QK3 w - - 0 1", 2), "d1d5");
}

#[test]
fn sees_recapture_beyond_horizon() {
    // At depth 1, plain search thinks Qxd5 wins a pawn; quiescence sees cxd5.
    assert_ne!(best("4k3/8/2p5/3p4/8/8/8/3QK3 w - - 0 1", 1), "d1d5");
}

#[test]
fn no_legal_moves() {
    // checkmate.
    assert_eq!(best("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", 3), "0000");
    // stalemate.
    assert_eq!(best("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3), "0000");
}

#[test]
fn shallow_depths_still_return_a_move() {
    for depth in [0, 1] {
        let mv = best(START_FEN, depth);
        let pos = Position::default();
        assert!(parse_move(&pos, &mv).is_some(), "depth {depth}: {mv} is not legal");
    }
}
