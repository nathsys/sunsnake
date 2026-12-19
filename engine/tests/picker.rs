use sunsnake::picker::{MovePicker, move_score};
use sunsnake::see::see_ge;
use sunsnake_core::*;

const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

fn pick_all(picker: MovePicker) -> ([Move; MAX_MOVES], usize) {
    let (mut picked, mut n) = ([0; MAX_MOVES], 0);
    for m in picker {
        picked[n] = m;
        n += 1;
    }
    (picked, n)
}

#[test]
fn picker_returns_every_move_once() {
    let pos = Position::from_fen(KIWIPETE).unwrap();
    let moves = generate_moves_dyn(&pos);
    let his = [[[0; 64]; 6]; 2];
    let picker = MovePicker::new(generate_moves_dyn(&pos), &pos, None, None, &his);
    let (picked, n) = pick_all(picker);
    assert_eq!(n, moves.len());
    for &m in moves.iter() {
        assert_eq!(picked[..n].iter().filter(|&&p| p == m).count(), 1);
    }
}

#[test]
fn picker_orders_tt_move_good_captures_killers_history_then_bad_captures() {
    let pos = Position::from_fen(KIWIPETE).unwrap();
    let moves = generate_moves_dyn(&pos);
    let mut quiets = moves.iter().copied().filter(|&m| m & (CAPTURE | PROMOTION) == 0);
    let (tt_move, k0, k1, hist) =
        (quiets.next(), quiets.next().unwrap(), quiets.next().unwrap(), quiets.next().unwrap());
    let killers = [k0, k1];
    let mut his = [[[0; 64]; 6]; 2];
    let (from, to, _) = decode(hist);
    his[pos.player as usize][pos.piece_on(from)][to] = 500;

    let picker = MovePicker::new(generate_moves_dyn(&pos), &pos, tt_move, Some(&killers), &his);
    let (picked, n) = pick_all(picker);
    assert_eq!(Some(picked[0]), tt_move);
    let good = |m: Move| m & CAPTURE != 0 && see_ge(&pos, m, 0);
    let bad = |m: Move| m & CAPTURE != 0 && !see_ge(&pos, m, 0);
    let (n_good, n_bad) = (moves.iter().filter(|&&m| good(m)).count(), moves.iter().filter(|&&m| bad(m)).count());
    assert!(n_good > 0 && n_bad > 0, "position should have good and bad captures");
    assert!(picked[1..=n_good].iter().all(|&m| good(m)));
    assert_eq!(picked[n_good + 1], k0);
    assert_eq!(picked[n_good + 2], k1);
    assert_eq!(picked[n_good + 3], hist);
    assert!(picked[n - n_bad..n].iter().all(|&m| bad(m)));
    for w in picked[1..n].windows(2) {
        assert!(move_score(&pos, w[0], Some(&killers), &his) >= move_score(&pos, w[1], Some(&killers), &his));
    }
}

#[test]
fn skipping_bad_captures_returns_only_good_ones() {
    let pos = Position::from_fen(KIWIPETE).unwrap();
    let his = [[[0; 64]; 6]; 2];
    let picker = MovePicker::new(generate_captures_dyn(&pos), &pos, None, None, &his).skip_bad_captures();
    let (picked, n) = pick_all(picker);
    let good = generate_captures_dyn(&pos).iter().filter(|&&m| see_ge(&pos, m, 0)).count();
    assert_eq!(n, good);
    assert!(picked[..n].iter().all(|&m| see_ge(&pos, m, 0)));
}
