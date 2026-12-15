use std::fmt;
use sunsnake::{Host, uci::process};
use sunsnake_core::*;

#[derive(Default)]
struct Mock {
    out: String,
}

impl fmt::Write for Mock {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.out.push_str(s);
        Ok(())
    }
}

impl Host for Mock {
    fn read_line(&mut self, _: &mut [u8]) -> Option<usize> {
        None
    }

    fn now_ms(&self) -> u32 {
        0
    }
}

fn send(lines: &[&str], pos: &mut Position) -> String {
    let mut host = Mock::default();
    for line in lines {
        process(line, &mut host, pos);
    }
    host.out
}

fn fen(s: &str) -> Position {
    Position::from_fen(s).expect("test FEN should be valid")
}

#[test]
fn handshake() {
    let mut pos = Position::default();
    assert_eq!(send(&["uci"], &mut pos), "id name Sunsnake\nid author nathsys\nuciok\n");
    assert_eq!(send(&["isready"], &mut pos), "readyok\n");
}

#[test]
fn bad_fen_keeps_position() {
    let mut pos = Position::default();
    send(&["position startpos moves e2e4"], &mut pos);
    let before = pos;
    send(&["position fen garbage"], &mut pos);
    assert_eq!(pos, before);
}

/// Position with 2 moves applied.
#[test]
fn startpos_with_moves() {
    let mut pos = Position::default();
    send(&["position startpos moves e2e4 e7e5"], &mut pos);
    assert_eq!(pos, fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2"));
}

/// Position after sending one `position` command to a fresh board.
fn after(cmd: &str) -> Position {
    let mut pos = Position::default();
    send(&[cmd], &mut pos);
    pos
}

/// Only quit should stop the uci loop.
#[test]
fn quit_stops_everything_else_continues() {
    let mut pos = Position::default();
    assert!(!process("quit", &mut Mock::default(), &mut pos));
    for line in ["isready", "", "   ", "bogus", "uci", "position startpos", "go"] {
        assert!(process(line, &mut Mock::default(), &mut pos), "{line:?} should not quit");
    }
}

#[test]
fn junk_is_silent() {
    let mut pos = Position::default();
    assert_eq!(send(&["", "   ", "bogus", "go_fast"], &mut pos), "");
    assert_eq!(pos, Position::default());
}

#[test]
fn startpos_without_moves() {
    let mut pos = Position::default();
    send(&["position startpos moves e2e4 e7e5", "position startpos"], &mut pos);
    assert_eq!(pos, Position::default());
}

#[test]
fn fen_without_moves() {
    let f = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
    assert_eq!(after(&format!("position fen {f}")), fen(f));
}

#[test]
fn fen_with_moves() {
    assert_eq!(
        after("position fen rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1 moves e7e5 g1f3"),
        fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2")
    );
}

#[test]
fn illegal_move_stops_applying() {
    let only_e4 = after("position startpos moves e2e4");
    assert_eq!(after("position startpos moves e2e4 zzzz e7e5"), only_e4);
    assert_eq!(after("position startpos moves e2e4 e2e5 e7e5"), only_e4);
}

#[test]
fn castling() {
    assert_eq!(
        after("position fen r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1 moves e1g1"),
        fen("r3k2r/8/8/8/8/8/8/R4RK1 b kq - 1 1")
    );
}

#[test]
fn promotion() {
    assert_eq!(after("position fen 8/P7/8/8/8/8/8/k6K w - - 0 1 moves a7a8q"), fen("Q7/8/8/8/8/8/8/k6K b - - 0 1"));
}

#[test]
fn en_passant() {
    assert_eq!(
        after("position startpos moves e2e4 a7a6 e4e5 d7d5 e5d6"),
        fen("rnbqkbnr/1pp1pppp/p2P4/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 3")
    );
}

#[test]
fn go_returns_legal_move() {
    let mut pos = Position::default();
    let out = send(&["position startpos moves e2e4", "go"], &mut pos);
    let mv = out.strip_prefix("bestmove ").expect("reply should start with bestmove").trim_end();
    assert!(parse_move(&pos, mv).is_some(), "{mv} is not legal");
}

#[test]
fn go_checkmate() {
    let mut pos = Position::default();
    let out = send(&["position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1 moves a1a8", "go"], &mut pos);
    assert_eq!(out, "bestmove 0000\n");
}

#[test]
fn go_stalemate() {
    let mut pos = Position::default();
    let out = send(&["position fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", "go"], &mut pos);
    assert_eq!(out, "bestmove 0000\n");
}
