use crate::{
    params::BISHOP_PAIR,
    pst::{MAX_PHASE, PHASE, PST_EG, PST_MG},
};
use sunsnake_core::{BISHOP, KING, PAWN, Position, bits};

pub fn evaluate(pos: &Position) -> i32 {
    let [mut mg, mut eg] = [[0, 0]; 2];
    let mut phase = 0;

    for colour in 0..2 {
        for piece in PAWN..=KING {
            for s in bits(pos.pieces[piece] & pos.color[colour]) {
                mg[colour] += PST_MG[colour][piece][s];
                eg[colour] += PST_EG[colour][piece][s];
                phase += PHASE[piece];
            }
        }
        if (pos.pieces[BISHOP] & pos.color[colour]).count_ones() >= 2 {
            mg[colour] += BISHOP_PAIR[0];
            eg[colour] += BISHOP_PAIR[1];
        }
    }

    let us = pos.player as usize;
    let them = us ^ 1;
    let mg_score = mg[us] - mg[them];
    let eg_score = eg[us] - eg[them];
    let phase = phase.min(MAX_PHASE);

    (mg_score * phase + eg_score * (MAX_PHASE - phase)) / MAX_PHASE
}
