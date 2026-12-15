use sunsnake::eval::evaluate;
use sunsnake_core::Position;

fn eval(fen: &str) -> i32 {
    evaluate(&Position::from_fen(fen).unwrap())
}

#[test]
fn startpos_is_balanced() {
    assert_eq!(eval(sunsnake_core::START_FEN), 0);
}

#[test]
fn score_is_from_side_to_move() {
    assert_eq!(eval("4k3/8/8/8/8/8/8/3QK3 w - - 0 1"), 900);
    assert_eq!(eval("4k3/8/8/8/8/8/8/3QK3 b - - 0 1"), -900);
}

#[test]
fn mirrored_position_scores_the_same() {
    assert_eq!(eval("4k3/8/8/8/8/8/8/3QK3 w - - 0 1"), eval("3qk3/8/8/8/8/8/8/4K3 b - - 0 1"));
}

#[test]
fn each_piece_value() {
    for (piece, value) in [('P', 100), ('N', 320), ('B', 330), ('R', 500), ('Q', 900)] {
        let fen = format!("4k3/8/8/8/8/8/3{piece}4/4K3 w - - 0 1");
        assert_eq!(eval(&fen), value, "extra {piece}");
    }
}

#[test]
fn mixed_material() {
    assert_eq!(eval("4k3/4p3/4n3/8/8/8/8/R3K3 w - - 0 1"), 80);
}
