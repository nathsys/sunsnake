use sunsnake::history::{HISTORY_CAP, History};
use sunsnake_core::*;

/// Plays UCI moves from `p`, pushing each position's hash before the move (like the search and UCI code do).
fn play(p: &mut Position, h: &mut History, moves: &[&str]) {
    for m in moves {
        let mv = parse_move(p, m).unwrap_or_else(|| panic!("illegal move {m}"));
        h.push(p.hash);
        make_move_dyn(p, mv);
    }
}

#[test]
fn knight_shuffle_back_to_start_is_a_repetition() {
    let (mut p, mut h) = (Position::default(), History::default());
    play(&mut p, &mut h, &["g1f3", "g8f6", "f3g1", "f6g8"]);
    assert_eq!(p.hash, Position::default().hash);
    assert!(h.is_repetition(p.hash, p.halfmove));
}

#[test]
fn different_position_is_not_a_repetition() {
    let (mut p, mut h) = (Position::default(), History::default());
    play(&mut p, &mut h, &["g1f3", "g8f6", "f3g1", "b8c6"]);
    assert!(!h.is_repetition(p.hash, p.halfmove));
}

#[test]
fn zero_halfmove_is_never_a_repetition() {
    let (mut p, mut h) = (Position::default(), History::default());
    play(&mut p, &mut h, &["g1f3", "g8f6", "f3g1", "f6g8"]);
    assert!(!h.is_repetition(p.hash, 0), "nothing before an irreversible move can repeat");
}

#[test]
fn opponent_positions_do_not_count() {
    // Odd plies back have the other side to move; a matching hash there must be ignored.
    let mut h = History::default();
    for x in [7, 1, 2] {
        h.push(x); // ply 3 = 7, ply 2 = 1, ply 1 = 2
    }
    assert!(!h.is_repetition(7, 100), "ply 3 has the other side to move");
    assert!(!h.is_repetition(1, 100), "ply 2 cannot repeat in legal chess and is skipped");
}

#[test]
fn halfmove_window_boundary() {
    // Stack newest-first: ply 1..=8. Put the target at ply 6, and at ply 8 in a second history.
    let build = |target_ply: usize| {
        let mut h = History::default();
        for ply in (1..=8).rev() {
            h.push(if ply == target_ply { 42 } else { 1000 + ply as u64 });
        }
        h
    };
    assert!(build(6).is_repetition(42, 6), "match exactly halfmove plies back counts");
    assert!(!build(8).is_repetition(42, 6), "match beyond the halfmove window does not");
    assert!(build(8).is_repetition(42, 8));
}

#[test]
fn pop_undoes_push() {
    let (mut p, mut h) = (Position::default(), History::default());
    play(&mut p, &mut h, &["g1f3", "g8f6", "f3g1", "f6g8"]);
    h.pop();
    h.pop();
    h.pop();
    h.pop();
    assert!(!h.is_repetition(p.hash, p.halfmove), "after popping everything, nothing repeats");
    h.pop(); // popping an empty history must not panic
}

#[test]
fn clear_empties_the_history() {
    let (mut p, mut h) = (Position::default(), History::default());
    play(&mut p, &mut h, &["g1f3", "g8f6", "f3g1", "f6g8"]);
    h.clear();
    assert!(!h.is_repetition(p.hash, p.halfmove));
}

#[test]
fn pushing_past_capacity_does_not_panic() {
    let mut h = History::default();
    for i in 0..(HISTORY_CAP as u64 + 50) {
        h.push(i);
    }
    h.pop();
}
