mod common;
use common::{Mock, parse_score};
use sunsnake::search::{Limits, MATE};
use sunsnake::tt::{Slot, Tt};
use sunsnake::uci::{Game, MOVE_OVERHEAD, Options, process, run, time_budget};
use sunsnake_core::*;

fn send(lines: &[&str], game: &mut Game) -> String {
    let mut host = Mock::default();
    for line in lines {
        process(line, &mut host, game);
    }
    host.out
}

fn fen(s: &str) -> Position {
    Position::from_fen(s).expect("test FEN should be valid")
}

#[test]
fn handshake() {
    let mut game = Game::default();
    // Without the options that the switches feature adds.
    let out = send(&["uci"], &mut game);
    let out: String = out.split_inclusive('\n').filter(|l| !l.contains("type check")).collect();
    assert_eq!(
        out,
        concat!(
            "id name Sunsnake ",
            env!("CARGO_PKG_VERSION"),
            "\nid author nathsys\noption name Hash type spin default 16 min 1 max 65536\noption name Threads type spin default 1 min 1 max 64\noption name UCI_Opponent type string default <empty>\nuciok\n"
        )
    );
    assert_eq!(send(&["isready"], &mut game), "readyok\n");
}

#[test]
fn bad_fen_keeps_position() {
    let mut game = Game::default();
    send(&["position startpos moves e2e4"], &mut game);
    let before = game.pos;
    send(&["position fen garbage"], &mut game);
    assert_eq!(game.pos, before);
}

/// Position with 2 moves applied.
#[test]
fn startpos_with_moves() {
    let mut game = Game::default();
    send(&["position startpos moves e2e4 e7e5"], &mut game);
    assert_eq!(game.pos, fen("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq e6 0 2"));
}

/// Position after sending one `position` command to a fresh board.
fn after(cmd: &str) -> Position {
    let mut game = Game::default();
    send(&[cmd], &mut game);
    game.pos
}

/// Only quit should stop the uci loop.
#[test]
fn quit_stops_everything_else_continues() {
    let mut game = Game::default();
    assert!(!process("quit", &mut Mock::default(), &mut game));
    for line in ["isready", "", "   ", "bogus", "uci", "position startpos", "go depth 3"] {
        assert!(process(line, &mut Mock::default(), &mut game), "{line:?} should not quit");
    }
}

#[test]
fn junk_is_silent() {
    let mut game = Game::default();
    assert_eq!(send(&["", "   ", "bogus", "go_fast"], &mut game), "");
    assert_eq!(game.pos, Position::default());
}

#[test]
fn startpos_without_moves() {
    let mut game = Game::default();
    send(&["position startpos moves e2e4 e7e5", "position startpos"], &mut game);
    assert_eq!(game.pos, Position::default());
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
    let mut game = Game::default();
    let out = send(&["position startpos moves e2e4", "go depth 3"], &mut game);
    let mv = out.lines().find_map(|l| l.strip_prefix("bestmove ")).expect("no bestmove line");
    assert!(parse_move(&game.pos, mv).is_some(), "{mv} is not legal");
}

#[test]
fn go_checkmate() {
    let mut game = Game::default();
    let out = send(&["position fen 6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1 moves a1a8", "go"], &mut game);
    assert_eq!(out, "bestmove 0000\n");
}

#[test]
fn go_stalemate() {
    let mut game = Game::default();
    let out = send(&["position fen 7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", "go"], &mut game);
    assert_eq!(out, "bestmove 0000\n");
}

#[test]
fn quit_during_go_exits() {
    let mut game = Game::default();
    let mut host = Mock::with_input(&["quit"]);
    assert!(!process("go infinite", &mut host, &mut game), "quit during search should end the loop");
    assert!(host.out.contains("bestmove "), "bestmove must still be printed");
}

/// The ponder move is a legal reply to the best move.
#[test]
fn ponder_move_is_legal_reply() {
    let buf: Vec<Slot> = (0..1 << 16).map(|_| Slot::default()).collect();
    let mut game = Game { tt: Tt::new(&buf), ..Default::default() };
    let out = send(&["position startpos moves e2e4", "go depth 6"], &mut game);
    let line = out.lines().find(|l| l.starts_with("bestmove ")).expect("no bestmove line");
    let mut words = line.split_whitespace().skip(1);
    let best = parse_move(&game.pos, words.next().unwrap()).expect("best move should be legal");
    assert_eq!(words.next(), Some("ponder"), "{line}");
    let mut child = game.pos;
    make_move_dyn(&mut child, best);
    let reply = words.next().expect("no ponder move");
    assert!(parse_move(&child, reply).is_some(), "{reply} is not legal in {line}");
}

/// A ponder search that finishes early waits for ponderhit before answering.
#[test]
fn ponder_waits_for_ponderhit() {
    let mut game = Game::default();
    let mut host = Mock::with_input(&["isready", "ponderhit"]);
    process("go ponder depth 3", &mut host, &mut game);
    assert!(host.input.is_empty(), "ponderhit was never read");
    let ready = host.out.find("readyok").expect("isready not answered while pondering");
    let best = host.out.find("bestmove ").expect("no bestmove line");
    assert!(ready < best, "bestmove came before ponderhit");
    assert_eq!(host.out.matches("bestmove ").count(), 1);
}

/// Stop ends a ponder search with one bestmove.
#[test]
fn stop_ends_ponder() {
    let mut game = Game::default();
    let mut host = Mock::with_input(&["stop"]);
    process("go ponder depth 3", &mut host, &mut game);
    assert!(host.input.is_empty(), "stop was never read");
    assert_eq!(host.out.matches("bestmove ").count(), 1);
}

/// After ponderhit the normal time budget ends the search.
#[test]
fn ponderhit_uses_time_budget() {
    let mut game = Game::default();
    let mut host = Mock::with_input(&["ponderhit"]);
    process("go ponder wtime 1000 btime 1000", &mut host, &mut game);
    assert_eq!(host.out.matches("bestmove ").count(), 1);
}

#[test]
fn go_movetime_returns_legal_move() {
    let mut game = Game::default();
    let out = send(&["position startpos moves e2e4", "go movetime 20"], &mut game);
    let mv = out.lines().find_map(|l| l.strip_prefix("bestmove ")).expect("no bestmove line");
    assert!(parse_move(&game.pos, mv).is_some(), "{mv} is not legal");
}

/// Position moves fill the history.
#[test]
fn position_moves_fill_history() {
    let mut game = Game::default();
    send(&["position startpos moves g1f3 g8f6 f3g1 f6g8"], &mut game);
    assert!(game.history.is_repetition(game.pos.hash, game.pos.halfmove));
}

/// A new position clears the history.
#[test]
fn new_position_command_clears_history() {
    let mut game = Game::default();
    send(
        &[
            "position startpos moves g1f3 g8f6 f3g1 f6g8",
            "position fen rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 10 6",
        ],
        &mut game,
    );
    assert!(!game.history.is_repetition(game.pos.hash, game.pos.halfmove));
}

#[test]
fn ucinewgame_clears_history() {
    let mut game = Game::default();
    send(&["position startpos moves g1f3 g8f6 f3g1 f6g8", "ucinewgame"], &mut game);
    game.pos.halfmove = 10;
    assert!(!game.history.is_repetition(game.pos.hash, game.pos.halfmove));
}

/// Long games do not fill the history.
#[test]
fn long_game_still_detects_repetition_after_pawn_move() {
    let mut moves = String::from("position startpos moves");
    for _ in 0..70 {
        moves.push_str(" g1f3 g8f6 f3g1 f6g8");
    }
    moves.push_str(" e2e4 e7e5 g1f3 g8f6 f3g1 f6g8");
    let mut game = Game::default();
    send(&[&moves], &mut game);
    assert!(game.history.is_repetition(game.pos.hash, game.pos.halfmove));
}

/// Score of the last info line.
fn last_score(out: &str) -> i32 {
    out.lines().rev().find_map(parse_score).unwrap()
}

/// Mate distance stays correct when the table is reused on the next move.
#[test]
fn mate_distance_survives_table_reuse() {
    let buf: Vec<Slot> = (0..1 << 16).map(|_| Slot::default()).collect();
    let mut game = Game { tt: Tt::new(&buf), ..Default::default() };
    let start = "position fen 2r4k/6pp/8/3Q4/8/8/8/3R2K1 w - - 0 1";

    let out = send(&[start, "go depth 8"], &mut game);
    assert_eq!(last_score(&out), MATE - 3);
    assert!(out.contains("bestmove d5d8"));

    let out = send(&[&format!("{start} moves d5d8 c8d8"), "go depth 8"], &mut game);
    assert_eq!(last_score(&out), MATE - 1);
    assert!(out.contains("bestmove d1d8"));
}

/// Null-move pruning misses this zugzwang mate.
#[test]
#[ignore]
fn finds_zugzwang_mate() {
    let mut game = Game::default();
    let out = send(&["position fen kbK5/pp6/1P6/8/8/8/8/R7 w - - 0 1", "go depth 6"], &mut game);
    assert_eq!(last_score(&out), MATE - 3);
    assert!(out.contains("bestmove a1a6"));
}

#[test]
fn run_exits_when_input_closes() {
    let mut host = Mock::with_input(&["uci", "isready"]);
    assert!(!run(&mut host, Tt::default(), &mut Options::default()));
    assert!(host.out.ends_with("readyok\n"));
}

/// A new hash size ends the loop so the host can reallocate the table.
#[test]
fn setoption_hash_asks_for_a_new_table() {
    let mut host = Mock::with_input(&["setoption name Hash value 64", "isready"]);
    let mut options = Options::default();
    assert!(run(&mut host, Tt::default(), &mut options));
    assert_eq!(options.hash_mb, 64);
    assert_eq!(host.input, ["isready"], "the loop should stop right after setoption");
}

/// Setting the current size again keeps the table.
#[test]
fn setoption_same_hash_keeps_table() {
    let mut host = Mock::with_input(&["setoption name Hash value 16", "isready"]);
    let mut options = Options::default();
    assert!(!run(&mut host, Tt::default(), &mut options));
    assert_eq!(options.hash_mb, 16);
    assert!(host.out.ends_with("readyok\n"));
}

/// Trades pieces only against stronger opponents.
#[test]
fn opponent_rating_sets_the_style() {
    let style = |line| {
        let mut options = Options::default();
        run(&mut Mock::with_input(&[line]), Tt::default(), &mut options);
        options.style
    };
    assert!(style("setoption name UCI_Opponent value BOT 3200 computer Strong Bot") < 0);
    assert_eq!(style("setoption name UCI_Opponent value none 1200 human Weak"), 0);
    assert_eq!(style("setoption name UCI_Opponent value none none human Unknown"), 0);
}

/// Threads is kept without reallocating the table, clamped to the supported range.
#[test]
fn setoption_threads() {
    let mut host = Mock::with_input(&["setoption name Threads value 4", "isready"]);
    let mut options = Options::default();
    assert!(!run(&mut host, Tt::default(), &mut options));
    assert_eq!(options.threads, 4);
    let mut host = Mock::with_input(&["setoption name Threads value 1000"]);
    run(&mut host, Tt::default(), &mut options);
    assert_eq!(options.threads, 64);
}

/// Several threads still give one legal best move and ponder move.
#[test]
fn go_with_threads_returns_legal_move() {
    let buf: Vec<Slot> = (0..1 << 16).map(|_| Slot::default()).collect();
    let mut game = Game { tt: Tt::new(&buf), ..Default::default() };
    game.options.threads = 4;
    let out = send(&["position startpos moves e2e4", "go depth 8"], &mut game);
    assert_eq!(out.matches("bestmove ").count(), 1);
    let line = out.lines().find(|l| l.starts_with("bestmove ")).unwrap();
    let mut words = line.split_whitespace().skip(1);
    let best = parse_move(&game.pos, words.next().unwrap()).expect("best move should be legal");
    let mut child = game.pos;
    make_move_dyn(&mut child, best);
    if let (Some("ponder"), Some(reply)) = (words.next(), words.next()) {
        assert!(parse_move(&child, reply).is_some(), "{reply} is not legal in {line}");
    }
}

/// Helper threads stop when a pondering search ends on ponderhit.
#[test]
fn ponderhit_with_threads_ends() {
    let mut game = Game::default();
    game.options.threads = 3;
    let mut host = Mock::with_input(&["ponderhit"]);
    process("go ponder wtime 1000 btime 1000", &mut host, &mut game);
    assert_eq!(host.out.matches("bestmove ").count(), 1);
}

/// Out of range hash sizes are clamped and other options are ignored.
#[test]
fn setoption_clamps_and_ignores_unknown() {
    let mut host = Mock::with_input(&["setoption name Ponder value true", "setoption name hash value 0"]);
    let mut options = Options::default();
    assert!(run(&mut host, Tt::default(), &mut options));
    assert_eq!(options.hash_mb, 1);
}

#[test]
fn budget_without_time_is_unlimited() {
    assert_eq!(time_budget(None, None, 0), None);
}

#[test]
fn budget_keeps_overhead_for_movetime() {
    let t = 1000 - MOVE_OVERHEAD;
    assert_eq!(time_budget(Some(1000), None, 0), Some(Limits { soft: t, hard: t }));
}

#[test]
fn budget_normal_clock() {
    let soft = if cfg!(feature = "big-net") { 2142 } else { 1333 } + 750;
    assert_eq!(time_budget(None, Some(60_000), 1000), Some(Limits { soft, hard: soft * 37 / 10 }));
}

#[test]
fn budget_never_exceeds_remaining_time() {
    let l = time_budget(None, Some(500), 2000).unwrap();
    assert!(l.hard + MOVE_OVERHEAD < 500, "got {l:?}");
    assert!(l.soft <= l.hard, "got {l:?}");
}

#[test]
fn budget_has_a_minimum() {
    let min = Some(Limits { soft: 5, hard: 5 });
    assert_eq!(time_budget(None, Some(0), 0), min);
    assert_eq!(time_budget(Some(10), None, 0), min);
}

#[test]
fn reports_mate_in_moves() {
    let out = send(&["position fen 2r4k/6pp/8/3Q4/8/8/8/3R2K1 w - - 0 1", "go depth 6"], &mut Game::default());
    assert!(out.contains("score mate 2 "), "{out}");
}

#[test]
fn reports_being_mated_as_negative() {
    let out =
        send(&["position fen 2r4k/6pp/8/3Q4/8/8/8/3R2K1 w - - 0 1 moves d5d8", "go depth 6"], &mut Game::default());
    assert!(out.contains("score mate -1 "), "{out}");
}

#[test]
fn info_has_time_and_nps() {
    let out = send(&["position startpos", "go depth 3"], &mut Game::default());
    let line = out.lines().find(|l| l.starts_with("info depth 3")).unwrap();
    assert!(line.contains(" time ") && line.contains(" nps "), "{line}");
}

#[test]
fn move_history_lasts_until_a_new_game() {
    let mut game = Game::default();
    let learned = |game: &Game| game.learned.quiet.as_flattened().as_flattened().as_flattened().iter().any(|&h| h != 0);
    send(&["position startpos", "go depth 5"], &mut game);
    assert!(learned(&game));
    send(&["position startpos moves e2e4"], &mut game);
    assert!(learned(&game));
    send(&["ucinewgame"], &mut game);
    assert!(!learned(&game));
}
