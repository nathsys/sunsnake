#![cfg(feature = "switches")]
mod common;
use common::Mock;
use sunsnake::{
    ideas::{NAMES, set},
    uci::{Game, process},
};

/// Output of a short search by a new game.
fn search() -> String {
    let mut host = Mock::default();
    let mut game = Game::default();
    process("position startpos moves e2e4 e7e5", &mut host, &mut game);
    process("go depth 6", &mut host, &mut game);
    host.out
}

#[test]
fn every_idea_can_be_turned_off() {
    let all = search();
    for name in NAMES {
        set(name, false);
        assert!(search().contains("bestmove "), "no move without {name}");
        set(name, true);
        assert_eq!(search(), all, "{name} did not turn on again");
    }
    process("setoption name LateMoveReductions value false", &mut Mock::default(), &mut Game::default());
    assert_ne!(search(), all);
}
