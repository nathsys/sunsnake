// Evaluation params.
pub const BISHOP_PAIR: [i32; 2] = [30, 50];
pub const PASSED_MG: [i32; 8] = [0, 5, 10, 20, 35, 60, 100, 0];
pub const PASSED_EG: [i32; 8] = [0, 10, 20, 40, 70, 120, 200, 0];
pub const DOUBLED: [i32; 2] = [-10, -20];
pub const ISOLATED: [i32; 2] = [-10, -15];
pub const MOBILITY: [[i32; 2]; 4] = [[4, 4], [5, 5], [2, 4], [1, 2]];
pub const MOBILITY_BASE: [i32; 4] = [4, 6, 7, 13];
pub const TEMPO: i32 = 15;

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
