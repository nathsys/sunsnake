// Evaluation params.
pub const BISHOP_PAIR: [i32; 2] = [20, 44];
pub const PASSED_MG: [i32; 8] = [0, 5, 0, -8, 5, 7, -4, 0];
pub const PASSED_EG: [i32; 8] = [0, -10, -1, 22, 36, 41, 24, 0];
pub const DOUBLED: [i32; 2] = [-3, -28];
pub const ISOLATED: [i32; 2] = [-10, -5];
pub const ROOK_OPEN: [i32; 2] = [40, -1];
pub const ROOK_SEMI_OPEN: [i32; 2] = [6, 19];
pub const SHIELD: [[i32; 2]; 2] = [[13, -8], [11, -5]];
pub const MOBILITY: [[i32; 2]; 4] = [[4, 0], [5, 1], [3, 3], [1, 6]];
pub const MOBILITY_BASE: [i32; 4] = [4, 6, 7, 13];
pub const SEE_VALUE: [i32; 6] = [100, 300, 300, 500, 900, 0];

// Search params.
pub const RFP_MAX_DEPTH: i32 = 6;
pub const NULL_MIN_DEPTH: i32 = 3;
pub const LMR_MIN_DEPTH: i32 = 3;
pub const LMR_MIN_MOVE: usize = 3;

#[inline(always)]
pub const fn rfp_margin(depth: i32) -> i32 {
    85 * depth
}

#[inline(always)]
pub const fn null_reduction(depth: i32) -> i32 {
    2 + depth / 6
}

#[inline(always)]
pub const fn lmr_reduction(depth: i32, i: usize) -> i32 {
    if i >= 6 && depth >= 6 { 2 } else { 1 }
}

#[inline(always)]
pub const fn soft_limit(time: u32, inc: u32) -> u32 {
    time / 40 + inc * 3 / 4
}

#[inline(always)]
pub const fn hard_limit(time: u32, soft: u32) -> u32 {
    let s = soft * 3;
    let t = time / 4;
    if s < t { s } else { t }
}

#[inline(always)]
pub const fn scaled_soft(soft: u32, stable: u32) -> u32 {
    match stable {
        0 => soft.saturating_mul(2),
        1 | 2 => soft,
        _ => soft / 2,
    }
}
