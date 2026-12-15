use sunsnake_core::{KING, PAWN, Position};

const SCORES: [i32; 6] = [100, 320, 330, 500, 900, 0];

pub fn piece_val(pos: &Position) -> i32 {
    let us = pos.color[pos.player as usize];
    let them = pos.color[pos.player as usize ^ 1];
    let mut ret: i32 = 0;
    for p in PAWN..KING {
        let pb = pos.pieces[p];
        let ours = (pb & us).count_ones() as i32;
        let theirs = (pb & them).count_ones() as i32;
        ret += (ours - theirs) * SCORES[p];
    }
    ret
}

pub fn evaluate(pos: &Position) -> i32 {
    piece_val(pos)
}
