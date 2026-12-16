use crate::pst::{MAX_PHASE, PHASE, PST_EG, PST_MG};
use sunsnake_core::{KING, PAWN, Position, bits};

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
    }

    let us = pos.player as usize;
    let them = us ^ 1;
    let mg_score = mg[us] - mg[them];
    let eg_score = eg[us] - eg[them];
    let phase = phase.min(MAX_PHASE);

    (mg_score * phase + eg_score * (MAX_PHASE - phase)) / MAX_PHASE
}
