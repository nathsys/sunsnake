use sunsnake::picker::{MovePicker, move_score};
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
fn picker_orders_tt_move_captures_killers_then_history() {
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
    let captures = moves.iter().filter(|&&m| m & CAPTURE != 0).count();
    assert!(picked[1..=captures].iter().all(|&m| m & CAPTURE != 0));
    assert_eq!(picked[captures + 1], k0);
    assert_eq!(picked[captures + 2], k1);
    assert_eq!(picked[captures + 3], hist);
    for w in picked[1..n].windows(2) {
        assert!(move_score(&pos, w[0], Some(&killers), &his) >= move_score(&pos, w[1], Some(&killers), &his));
    }
}
