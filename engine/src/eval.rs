use crate::{
    params::{
        BISHOP_PAIR, DOUBLED, ISOLATED, MOBILITY, MOBILITY_BASE, PASSED_EG, PASSED_MG, ROOK_OPEN, ROOK_SEMI_OPEN,
        SHIELD,
    },
    pst::{MAX_PHASE, PHASE, PST_EG, PST_MG},
};
use sunsnake_core::{
    BISHOP, BitBoard, Black, FILE_H, KING, KNIGHT, PAWN, Player, Position, QUEEN, RANK_1, ROOK, White, bishop_attacks,
    bits, knight_attacks, pawn_attacks, rook_attacks,
};

/// Neighbouring files per file, with file 0 being the h-file.
pub const ADJACENT_FILES: [BitBoard; 8] = adjacent_files();

const fn adjacent_files() -> [BitBoard; 8] {
    let mut m = [0; 8];
    let mut file = 0;
    while file < 8 {
        if file > 0 {
            m[file] |= FILE_H << (file - 1);
        }
        if file < 7 {
            m[file] |= FILE_H << (file + 1);
        }
        file += 1;
    }
    m
}

/// Squares in front of a pawn on its own and neighbouring files, per colour and square.
pub const PASSED_MASK: [[BitBoard; 64]; 2] = passed_masks();

const fn passed_masks() -> [[BitBoard; 64]; 2] {
    let mut m = [[0; 64]; 2];
    let mut sq = 0;
    while sq < 64 {
        let (file, rank) = (sq % 8, sq / 8);
        let mut files = FILE_H << file;
        if file > 0 {
            files |= FILE_H << (file - 1);
        }
        if file < 7 {
            files |= FILE_H << (file + 1);
        }
        let ahead_white = if rank < 7 { !0 << (8 * (rank + 1)) } else { 0 };
        let ahead_black = (1u64 << (8 * rank)) - 1;
        m[0][sq] = files & ahead_white;
        m[1][sq] = files & ahead_black;
        sq += 1;
    }
    m
}

fn pawn_structure(pos: &Position, colour: usize) -> [i32; 2] {
    let ours = pos.pieces[PAWN] & pos.color[colour];
    let theirs = pos.pieces[PAWN] & pos.color[colour ^ 1];
    let [mut mg, mut eg] = [0; 2];
    for s in bits(ours) {
        // Passed pawns.
        if PASSED_MASK[colour][s] & theirs == 0 {
            let rank = if colour == Player::White as usize { s / 8 } else { 7 - s / 8 };
            mg += PASSED_MG[rank];
            eg += PASSED_EG[rank];
        }

        // Isolated pawns, penalty for missing a pawn on adjacent files.
        if ours & ADJACENT_FILES[s % 8] == 0 {
            mg += ISOLATED[0];
            eg += ISOLATED[1];
        }
    }
    // Doubled pawns, penalty per extra pawn on a file.
    for file in 0..8 {
        let n = (ours & (FILE_H << file)).count_ones() as i32;
        if n > 1 {
            mg += DOUBLED[0] * (n - 1);
            eg += DOUBLED[1] * (n - 1);
        }
    }
    [mg, eg]
}

pub fn mobility(pos: &Position, colour: usize) -> [i32; 2] {
    let [mut mg, mut eg] = [0; 2];
    let enemy_pawns = pos.pieces[PAWN] & pos.color[colour ^ 1];
    let enemy_pawn_att =
        if colour == 0 { pawn_attacks::<Black>(enemy_pawns) } else { pawn_attacks::<White>(enemy_pawns) };
    let safe = !pos.color[colour] & !enemy_pawn_att;
    for piece in KNIGHT..=QUEEN {
        for s in bits(pos.pieces[piece] & pos.color[colour]) {
            let attacks = match piece {
                KNIGHT => knight_attacks(s),
                BISHOP => bishop_attacks(s, pos.occ),
                ROOK => rook_attacks(s, pos.occ),
                QUEEN => bishop_attacks(s, pos.occ) | rook_attacks(s, pos.occ),
                _ => 0u64,
            };
            let count = (attacks & safe).count_ones() as i32;
            let i = piece - KNIGHT;
            let n = count - MOBILITY_BASE[i];
            mg += n * MOBILITY[i][0];
            eg += n * MOBILITY[i][1];
        }
    }

    [mg, eg]
}

/// Shield squares one and two ranks in front of a king, per colour, distance and square.
pub const SHIELD_MASK: [[[BitBoard; 64]; 2]; 2] = shield_masks();

const fn shield_masks() -> [[[BitBoard; 64]; 2]; 2] {
    let mut m = [[[0; 64]; 2]; 2];
    let mut sq = 0;
    while sq < 64 {
        let (file, rank) = (sq % 8, sq / 8);
        let mut files = FILE_H << file;
        if file > 0 {
            files |= FILE_H << (file - 1);
        }
        if file < 7 {
            files |= FILE_H << (file + 1);
        }
        let mut d = 0;
        while d < 2 {
            if rank + d < 7 {
                m[0][d][sq] = files & RANK_1 << (8 * (rank + d + 1));
            }
            if rank > d {
                m[1][d][sq] = files & RANK_1 << (8 * (rank - d - 1));
            }
            d += 1;
        }
        sq += 1;
    }
    m
}

pub fn rook_bonus(pos: &Position, colour: usize) -> [i32; 2] {
    let [mut mg, mut eg] = [0; 2];
    for s in bits(pos.pieces[ROOK] & pos.color[colour]) {
        let pawns = pos.pieces[PAWN] & FILE_H << (s % 8);
        if pawns == 0 {
            // No pawns.
            mg += ROOK_OPEN[0];
            eg += ROOK_OPEN[1];
        } else if pawns & pos.color[colour] == 0 {
            // Only enemy pawns.
            mg += ROOK_SEMI_OPEN[0];
            eg += ROOK_SEMI_OPEN[1];
        }
    }
    [mg, eg]
}

pub fn king_safety(pos: &Position, colour: usize) -> [i32; 2] {
    let ours = pos.pieces[PAWN] & pos.color[colour];
    let ksq = (pos.pieces[KING] & pos.color[colour]).trailing_zeros() as usize;
    let near = (SHIELD_MASK[colour][0][ksq] & ours).count_ones() as i32;
    let far = (SHIELD_MASK[colour][1][ksq] & ours).count_ones() as i32;
    [near * SHIELD[0][0] + far * SHIELD[1][0], near * SHIELD[0][1] + far * SHIELD[1][1]]
}

pub fn evaluate(pos: &Position) -> i32 {
    let [mut mg, mut eg] = [[0, 0]; 2];
    let mut phase = 0;

    for colour in 0..2 {
        // PeSTO.
        for piece in PAWN..=KING {
            for s in bits(pos.pieces[piece] & pos.color[colour]) {
                mg[colour] += PST_MG[colour][piece][s];
                eg[colour] += PST_EG[colour][piece][s];
                phase += PHASE[piece];
            }
        }

        // Bishop pair bonus.
        if (pos.pieces[BISHOP] & pos.color[colour]).count_ones() >= 2 {
            mg[colour] += BISHOP_PAIR[0];
            eg[colour] += BISHOP_PAIR[1];
        }

        // Pawn structure.
        let [pmg, peg] = pawn_structure(pos, colour);
        mg[colour] += pmg;
        eg[colour] += peg;

        // Mobility.
        let [mmg, meg] = mobility(pos, colour);
        mg[colour] += mmg;
        eg[colour] += meg;
        let [rmg, reg] = rook_bonus(pos, colour);
        mg[colour] += rmg;
        eg[colour] += reg;
        let [kmg, keg] = king_safety(pos, colour);
        mg[colour] += kmg;
        eg[colour] += keg;
    }

    let us = pos.player as usize;
    let them = us ^ 1;
    let mg_score = mg[us] - mg[them];
    let eg_score = eg[us] - eg[them];
    let phase = phase.min(MAX_PHASE);

    (mg_score * phase + eg_score * (MAX_PHASE - phase)) / MAX_PHASE
}
