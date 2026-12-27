mod common;
use common::{Mock, parse_score};
use sunsnake::{
    Host,
    history::History,
    learned::Learned,
    search::{Limits, MATE, Search},
    tt::Tt,
    uci::{Game, process},
};

use sunsnake_core::*;

/// Best move in UCI notation at a fixed depth, or "0000" when there is none.
fn best(fen: &str, depth: u32) -> String {
    let pos = Position::from_fen(fen).expect("test FEN should be valid");
    Search::new(&mut Mock::default(), &mut History::default(), &mut Learned::default(), &Tt::default(), None)
        .search(&pos, Some(depth))
        .0
        .map_or("0000".into(), |(m, _)| move_to_string(m).to_string())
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

/// Search without a depth limit.
fn search_with(fen: &str, limits: Option<Limits>, input: &[&'static str]) -> (Option<Move>, bool) {
    let pos = Position::from_fen(fen).expect("test FEN should be valid");
    let mut host = Mock::with_input(input);
    let (best, quit) = Search::new(&mut host, &mut History::default(), &mut Learned::default(), &Tt::default(), limits)
        .search(&pos, None);
    (best.map(|(m, _)| m), quit)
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
    let (m, _) = search_with(START_FEN, Some(Limits { soft: 25, hard: 50 }), &[]);
    assert!(m.is_some());
}

/// Host that checks the input every 64 positions and sends stop at the 20th check.
#[derive(Default)]
struct Eager {
    out: String,
    checks: u64,
}

impl std::fmt::Write for Eager {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.out.push_str(s);
        Ok(())
    }
}

impl Host for Eager {
    const CHECK_INTERVAL: u64 = 64;

    fn read_line(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.checks += 1;
        buf[..4].copy_from_slice(b"stop");
        (self.checks == 20).then_some(4)
    }

    fn wait_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn now_ms(&self) -> u32 {
        0
    }
}

#[test]
fn stop_ends_search_at_the_next_check() {
    let mut host = Eager::default();
    let (m, _) = Search::new(&mut host, &mut History::default(), &mut Learned::default(), &Tt::default(), None)
        .search(&Position::default(), None);
    assert!(m.is_some());
    assert_eq!(host.checks, 20, "searched on after stop");
    let nodes = |l: &str| l.split(" nodes ").nth(1)?.split(' ').next()?.parse::<u64>().ok();
    assert!(host.out.lines().filter_map(nodes).all(|n| n <= 20 * 64));
}

/// Stop arrives during depth 1.
#[test]
fn stop_during_depth_one_still_returns_move() {
    let (m, _) = search_with(KIWIPETE, None, &["stop"]);
    assert!(m.is_some(), "stop during depth 1 must not produce bestmove 0000");
}

#[test]
fn isready_during_search_is_answered() {
    let pos = Position::default();
    let mut host = Mock::with_input(&["isready", "stop"]);
    Search::new(&mut host, &mut History::default(), &mut Learned::default(), &Tt::default(), None).search(&pos, None);
    assert!(host.out.contains("readyok\n"));
}

/// Game after a UCI position command.
fn game(position_cmd: &str) -> Game<'static> {
    let mut game = Game::default();
    process(position_cmd, &mut Mock::default(), &mut game);
    game
}

/// Best move and score of a fixed depth search.
fn search_game(game: &mut Game, depth: u32) -> (String, i32) {
    let mut host = Mock::default();
    let pos = game.pos;
    let (m, _) = Search::new(&mut host, &mut game.history, &mut game.learned, &game.tt, None).search(&pos, Some(depth));
    let score = host.out.lines().rev().find_map(parse_score).expect("no info line with a score");
    (m.map_or("0000".into(), |(m, _)| move_to_string(m).to_string()), score)
}

/// Black is a queen down.
const KNIGHTS: &str = "position fen 4k1n1/8/8/8/8/8/8/3QK1N1 w - - 0 1";

#[test]
fn search_leaves_history_unchanged() {
    let mut g = game(&format!("{KNIGHTS} moves g1f3 g8f6"));
    let before = g.history.len();
    let pos = g.pos;
    Search::new(&mut Mock::default(), &mut g.history, &mut g.learned, &g.tt, None).search(&pos, Some(4));
    assert_eq!(g.history.len(), before, "every push in the search needs a matching pop");
    let mut g2 = game(&format!("{KNIGHTS} moves g1f3 g8f6 f3g1 f6g8"));
    Search::new(&mut Mock::default(), &mut g2.history, &mut g2.learned, &g2.tt, None).search(&pos, Some(4));
    assert!(g2.history.is_repetition(g2.pos.hash, g2.pos.halfmove));
}

/// Losing side repeats.
#[test]
fn losing_side_takes_the_repetition() {
    let (m, score) = search_game(&mut game(&format!("{KNIGHTS} moves g1f3 g8f6 f3g1")), 3);
    assert_eq!(m, "f6g8", "black should repeat the position");
    assert_eq!(score, 0, "repeating is a draw");
}

/// Same position without history.
#[test]
fn without_history_there_is_no_repetition() {
    let mut g = game("position fen 4k3/8/5n2/8/8/8/8/3QK1N1 b - - 3 2");
    let (_, score) = search_game(&mut g, 3);
    assert!(score < -500, "black is a queen down, got {score}");
}

/// Winning side avoids repeating.
#[test]
fn winning_side_avoids_the_repetition() {
    let (m, score) = search_game(&mut game(&format!("{KNIGHTS} moves g1f3 g8f6 f3g1 f6g8 g1f3 g8f6")), 3);
    assert_ne!(m, "f3g1", "white should not repeat while a queen up");
    assert!(score > 500, "white keeps its winning score, got {score}");
}

/// Losing side reaches 100 halfmoves.
#[test]
fn fifty_move_rule_saves_the_losing_side() {
    let (_, score) = search_game(&mut game("position fen 4k3/8/8/8/8/8/8/3QK3 b - - 99 80"), 3);
    assert_eq!(score, 0, "the 50-move rule makes every black move a draw");
}

/// Same position with a low clock.
#[test]
fn fifty_move_rule_does_not_trigger_early() {
    let (_, score) = search_game(&mut game("position fen 4k3/8/8/8/8/8/8/3QK3 b - - 10 80"), 3);
    assert!(score < -500, "black is a queen down, got {score}");
}

/// Winning side resets the clock.
#[test]
fn winning_side_resets_the_clock_with_a_pawn_move() {
    let (m, score) = search_game(&mut game("position fen 4k3/8/8/8/8/8/4P3/3QK3 w - - 99 80"), 3);
    assert!(m.starts_with("e2"), "expected a pawn move, got {m}");
    assert!(score > 500, "got {score}");
}

/// Root returns a move in a drawn position.
#[test]
fn root_still_returns_a_move_when_already_drawn() {
    let mut g = game("position fen 4k3/8/8/8/8/8/8/3QK3 w - - 100 80");
    let (m, _) = search_game(&mut g, 3);
    assert!(parse_move(&g.pos, &m).is_some(), "{m} is not legal");
}

/// Perpetual check below the root.
#[test]
fn finds_perpetual_check_inside_the_search() {
    let (m, score) = search_game(&mut game("position fen 7k/RR6/R7/5q2/8/6PP/7K/8 b - - 0 1"), 6);
    assert_eq!(m, "f5f2");
    assert_eq!(score, 0, "perpetual check is a draw");
}

/// Best move and score of a search capped at a node count, without a depth limit.
fn search_nodes(fen: &str, nodes: u64) -> Option<(Move, i32)> {
    let pos = Position::from_fen(fen).expect("test FEN should be valid");
    Search::new(&mut Mock::default(), &mut History::default(), &mut Learned::default(), &Tt::default(), None)
        .with_node_limit(nodes)
        .search(&pos, None)
        .0
}

#[test]
fn returns_mate_score() {
    let pos = Position::from_fen("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1").unwrap();
    let (best, _) =
        Search::new(&mut Mock::default(), &mut History::default(), &mut Learned::default(), &Tt::default(), None)
            .search(&pos, Some(2));
    let (m, score) = best.expect("should find a move");
    assert_eq!(move_to_string(m).to_string(), "a1a8");
    assert!(score >= MATE - 10, "score {score} is not a mate score");
}

#[test]
fn node_limit_stops_deepening() {
    let (_, score) = search_nodes(START_FEN, 1000).expect("should find a move");
    assert!(score.abs() <= 100, "startpos score {score} out of range");
}

#[test]
fn node_limit_finds_mate() {
    let (m, score) = search_nodes("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 1000).expect("should find a move");
    assert_eq!(move_to_string(m).to_string(), "a1a8");
    assert!(score >= MATE - 10);
}
