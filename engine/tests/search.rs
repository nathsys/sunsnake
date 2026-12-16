mod common;
use common::Mock;
use sunsnake::search::Search;

use sunsnake_core::*;

/// Best move in UCI notation at a fixed depth, or "0000" when there is none.
fn best(fen: &str, depth: u32) -> String {
    let pos = Position::from_fen(fen).expect("test FEN should be valid");
    Search::new(&mut Mock::default(), None)
        .search(&pos, Some(depth))
        .0
        .map_or("0000".into(), |m| move_to_string(m).to_string())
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

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

/// Search with no depth limit and the given budget/input, return (move, quit).
fn search_with(fen: &str, budget: Option<u32>, input: &[&'static str]) -> (Option<Move>, bool) {
    let pos = Position::from_fen(fen).expect("test FEN should be valid");
    let mut host = Mock::with_input(input);
    Search::new(&mut host, budget).search(&pos, None)
}

#[test]
fn stop_ends_infinite_search() {
    let (m, quit) = search_with(START_FEN, None, &["stop"]);
    assert!(m.is_some(), "stopped search must still return a move");
    assert!(!quit);
}

#[test]
fn quit_ends_search_and_is_reported() {
    let (m, quit) = search_with(START_FEN, None, &["quit"]);
    assert!(m.is_some());
    assert!(quit);
}

#[test]
fn time_budget_ends_search() {
    let (m, _) = search_with(START_FEN, Some(50), &[]);
    assert!(m.is_some());
}

/// Kiwipete's depth-1 search is large enough that the stop arrives before depth 1 completes.
#[test]
fn stop_during_depth_one_still_returns_move() {
    let (m, _) = search_with(KIWIPETE, None, &["stop"]);
    assert!(m.is_some(), "stop during depth 1 must not produce bestmove 0000");
}

#[test]
fn isready_during_search_is_answered() {
    let pos = Position::default();
    let mut host = Mock::with_input(&["isready", "stop"]);
    Search::new(&mut host, None).search(&pos, None);
    assert!(host.out.contains("readyok\n"));
}
