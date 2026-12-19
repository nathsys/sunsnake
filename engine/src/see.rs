use crate::params::SEE_VALUE;
use sunsnake_core::{EP_CAPTURE, KING, Move, NONE, PAWN, Position, decode};

/// Returns whether the exchange on the move's target square gains at least threshold.
pub fn see_ge(pos: &Position, m: Move, threshold: i32) -> bool {
    let (from, to, flag) = decode(m);
    let captured = if flag == EP_CAPTURE { PAWN } else { pos.piece_on(to) };

    let mut balance = if captured == NONE { 0 } else { SEE_VALUE[captured] } - threshold;
    if balance < 0 {
        return false;
    }

    balance -= SEE_VALUE[pos.piece_on(from)];
    if balance >= 0 {
        return true;
    }

    let mut occ = pos.occ ^ (1 << from) | (1 << to);
    if flag == EP_CAPTURE {
        // The captured pawn stands beside the moving pawn.
        occ ^= 1 << (from / 8 * 8 + to % 8);
    }
    let mut attackers = pos.attackers_to(to, occ);
    let us = pos.player as usize;
    let mut side = us ^ 1;

    loop {
        let mine = attackers & occ & pos.color[side];
        if mine == 0 {
            break;
        }
        let mut piece = PAWN;
        while mine & pos.pieces[piece] == 0 {
            piece += 1;
        }
        let candidates = mine & pos.pieces[piece];
        occ ^= candidates & candidates.wrapping_neg();
        attackers |= pos.attackers_to(to, occ);

        side ^= 1;
        balance = -balance - 1 - SEE_VALUE[piece];
        if balance >= 0 {
            // A king capture into a defended square is illegal, so the king side loses instead.
            if piece == KING && attackers & occ & pos.color[side] != 0 {
                side ^= 1;
            }
            break;
        }
    }

    side != us
}
