use sunsnake::eval::{ADJACENT_FILES, PASSED_MASK, evaluate};
use sunsnake_core::{FILE_H, Position, START_FEN};

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

fn eval(fen: &str) -> i32 {
    evaluate(&Position::from_fen(fen).unwrap())
}

/// Same position with the colours swapped.
fn flip(fen: &str) -> String {
    let f: Vec<&str> = fen.split_whitespace().collect();
    let swap = |s: &str| {
        s.chars()
            .map(|c| if c.is_ascii_uppercase() { c.to_ascii_lowercase() } else { c.to_ascii_uppercase() })
            .collect::<String>()
    };
    let board = f[0].split('/').rev().map(swap).collect::<Vec<_>>().join("/");
    let side = if f[1] == "w" { "b" } else { "w" };
    let castling = if f[2] == "-" { "-".to_string() } else { swap(f[2]) };
    let ep = match f[3].as_bytes() {
        [file, b'3'] => format!("{}6", *file as char),
        [file, b'6'] => format!("{}3", *file as char),
        _ => "-".to_string(),
    };
    format!("{board} {side} {castling} {ep} {}", f[4..].join(" "))
}

/// Same position with the other side to move.
fn other_side(fen: &str) -> String {
    let f: Vec<&str> = fen.split_whitespace().collect();
    format!("{} {} {} - {}", f[0], if f[1] == "w" { "b" } else { "w" }, f[2], f[4..].join(" "))
}

const POSITIONS: [&str; 7] = [
    START_FEN,
    KIWIPETE,
    "4k3/8/8/8/8/8/8/3QK3 w - - 0 1",
    "4k3/4p3/4n3/8/8/8/8/R3K3 w - - 0 1",
    "r1bq1rk1/pp2nppp/2n1p3/2ppP3/3P2Q1/P1PB4/2P2PPP/R1B1K1NR w KQ - 0 1",
    "2n1k1n1/8/8/8/8/8/8/2B1KB2 w - - 0 1",
    "4k3/pp3p2/8/2P5/1P3P2/1P6/7p/4K3 b - - 0 1",
];

#[test]
fn startpos_is_balanced() {
    assert_eq!(eval(START_FEN), 0);
}

#[test]
fn score_is_from_side_to_move() {
    for fen in POSITIONS {
        assert_eq!(eval(fen), -eval(&other_side(fen)), "{fen}");
    }
}

#[test]
fn colour_flip_scores_the_same() {
    for fen in POSITIONS {
        assert_eq!(eval(fen), eval(&flip(fen)), "{fen}");
    }
}

#[test]
fn extra_queen_is_clearly_winning() {
    let score = eval("4k3/8/8/8/8/8/8/3QK3 w - - 0 1");
    assert!((800..1100).contains(&score), "got {score}");
}

#[test]
fn piece_values_are_ordered() {
    let extra = |piece: char| eval(&format!("4k3/8/8/8/8/8/3{piece}4/4K3 w - - 0 1"));
    let (p, n, b, r, q) = (extra('P'), extra('N'), extra('B'), extra('R'), extra('Q'));
    assert!(0 < p && p < n && p < b, "pawn {p}, knight {n}, bishop {b}");
    assert!(n < r && b < r && r < q, "knight {n}, bishop {b}, rook {r}, queen {q}");
}

#[test]
fn rook_beats_knight_and_pawn() {
    assert!(eval("4k3/4p3/4n3/8/8/8/8/R3K3 w - - 0 1") > 0);
}

#[test]
fn knight_prefers_the_centre() {
    assert!(eval("4k3/8/8/8/3N4/8/8/4K3 w - - 0 1") > eval("4k3/8/8/8/8/8/8/N3K3 w - - 0 1"));
}

#[test]
fn passed_pawn_gains_value_as_it_advances() {
    assert!(eval("k7/4P3/8/8/8/8/8/K7 w - - 0 1") > eval("k7/8/8/8/8/8/4P3/K7 w - - 0 1"));
}

#[test]
fn endgame_king_prefers_the_centre() {
    assert!(eval("k7/8/8/8/3K4/8/8/7R w - - 0 1") > eval("k7/8/8/8/8/8/8/K6R w - - 0 1"));
}

#[test]
fn flip_helper_is_its_own_inverse() {
    for fen in POSITIONS {
        assert_eq!(flip(&flip(fen)), fen);
    }
}

/// Pieces swapped between positions cancel out, so only the pair bonus remains.
#[test]
fn bishop_pair_gets_a_bonus() {
    let pair = eval("4k3/8/8/8/8/8/8/2B1KB2 w - - 0 1") - eval("4k3/8/8/8/8/8/8/2B1KN2 w - - 0 1");
    let no_pair = eval("4k3/8/8/8/8/8/8/1N2KB2 w - - 0 1") - eval("4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1");
    assert!(pair - no_pair >= 10, "pair bonus {}", pair - no_pair);
}

/// Square index from a name like "e4", with h1 as bit 0.
fn sq(name: &str) -> usize {
    let b = name.as_bytes();
    (b[1] - b'1') as usize * 8 + (b'h' - b[0]) as usize
}

fn squares(names: &[&str]) -> u64 {
    names.iter().fold(0, |bb, n| bb | 1 << sq(n))
}

#[test]
fn passed_mask_covers_front_and_neighbour_files() {
    let front = ["d5", "e5", "f5", "d6", "e6", "f6", "d7", "e7", "f7", "d8", "e8", "f8"];
    assert_eq!(PASSED_MASK[0][sq("e4")], squares(&front));
    let behind = ["d3", "e3", "f3", "d2", "e2", "f2", "d1", "e1", "f1"];
    assert_eq!(PASSED_MASK[1][sq("e4")], squares(&behind));
}

#[test]
fn passed_mask_does_not_wrap_at_board_edges() {
    assert_eq!(PASSED_MASK[0][sq("a6")], squares(&["a7", "b7", "a8", "b8"]));
    assert_eq!(PASSED_MASK[0][sq("h6")], squares(&["g7", "h7", "g8", "h8"]));
    assert_eq!(PASSED_MASK[0][sq("e8")], 0);
    assert_eq!(PASSED_MASK[1][sq("e1")], 0);
}

#[test]
fn passed_masks_mirror_between_colours() {
    for s in 0..64 {
        assert_eq!(PASSED_MASK[1][s], PASSED_MASK[0][s ^ 56].swap_bytes(), "square {s}");
    }
}

#[test]
fn adjacent_files_are_the_neighbours() {
    let file = |f: u8| FILE_H << (b'h' - f);
    assert_eq!(ADJACENT_FILES[sq("e1")], file(b'd') | file(b'f'));
    assert_eq!(ADJACENT_FILES[sq("a1")], file(b'b'));
    assert_eq!(ADJACENT_FILES[sq("h1")], file(b'g'));
}

#[test]
fn doubled_pawns_are_worse_than_connected_pawns() {
    assert!(eval("4k3/8/8/8/8/3P4/3P4/4K3 w - - 0 1") < eval("4k3/8/8/8/8/3P4/2P5/4K3 w - - 0 1"));
}

#[test]
fn isolated_pawn_is_worse_than_supported_pawn() {
    assert!(eval("4k3/8/8/8/8/8/P2P4/4K3 w - - 0 1") < eval("4k3/8/8/8/8/8/2PP4/4K3 w - - 0 1"));
}
