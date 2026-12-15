use crate::eval::evaluate;
use sunsnake_core::*;

pub const INF: i32 = 32_000;
pub const MATE: i32 = 30_000;

fn negamax(pos: &Position, depth: i32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
    if depth <= 0 {
        return evaluate(pos);
    }

    let moves = generate_moves_dyn(pos);
    if moves.is_empty() {
        return if pos.in_check() { -MATE + ply } else { 0 };
    }

    for &m in moves.iter() {
        let mut child = *pos;
        make_move_dyn(&mut child, m);
        let score = -negamax(&child, depth - 1, -beta, -alpha, ply + 1);
        if score >= beta {
            return score;
        }
        if score > alpha {
            alpha = score
        }
    }

    alpha
}

pub fn search(pos: &Position, depth: i32) -> Option<Move> {
    let mut best = None;
    let moves = generate_moves_dyn(pos);

    let (mut alpha, beta) = (-INF, INF);

    for &m in moves.iter() {
        let mut child = *pos;
        make_move_dyn(&mut child, m);
        let score = -negamax(&child, depth - 1, -beta, -alpha, 1);
        if score > alpha {
            alpha = score;
            best = Some(m.clone());
        }
    }

    best
}
