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
pub const LMR_HISTORY_DIV: i32 = 5851;
pub const HISTORY_MAX: i32 = 16384;
pub const LMP_MAX_DEPTH: i32 = 7;
pub const FUTILITY_MAX_DEPTH: i32 = 6;
pub const RAZOR_MAX_DEPTH: i32 = 2;
pub const SEE_PRUNE_MAX_DEPTH: i32 = 4;
pub const HARD_NODE_FACTOR: u64 = 4;
pub const SINGULAR_MIN_DEPTH: i32 = 8;
pub const DOUBLE_MARGIN: i32 = 21;
pub const TRIPLE_MARGIN: i32 = 100;
pub const STORED_CUT_MARGIN: i32 = 200;
pub const QUIESCE_MAX_CAPTURES: usize = 3;
pub const DEEPER_MARGIN: i32 = 42;
pub const CAPTURE_MAX_DEPTH: i32 = 6;
pub const SWING_MARGIN: i32 = 108;
pub const SEE_QUIET_MAX_DEPTH: i32 = 6;
pub const IIR_MIN_DEPTH: i32 = 4;
pub const ASPIRATION_MIN_DEPTH: i32 = 5;
pub const ASPIRATION_DELTA: i32 = 21;
pub const FIFTY_SCALE: i32 = 220;

/// Reverse futility margin, smaller when the eval is improving.
#[inline(always)]
pub const fn rfp_margin(depth: i32, improving: bool) -> i32 {
    80 * depth - if improving { 67 } else { 0 }
}

#[inline(always)]
pub const fn futility_margin(depth: i32) -> i32 {
    107 + 101 * depth
}

/// Futility margin for captures, on top of the captured piece.
#[inline(always)]
pub const fn capture_margin(depth: i32) -> i32 {
    199 + 150 * depth
}

#[inline(always)]
pub const fn razor_margin(depth: i32) -> i32 {
    302 * depth
}

#[inline(always)]
pub const fn null_reduction(depth: i32, lead: i32) -> i32 {
    let extra = lead / 188;
    3 + depth * 5 / 24 + if extra < 3 { extra } else { 3 }
}

/// Late move reduction by depth and move index, 0.94 + ln(depth) * ln(index) / 2.02.
#[inline(always)]
pub const fn lmr_reduction(depth: i32, i: usize) -> i32 {
    let d = if depth < 63 { depth as usize } else { 63 };
    let m = if i < 63 { i } else { 63 };
    let r = (963 + LN[d] * LN[m] / 2069) / 1024;
    if r > depth - 2 { depth - 2 } else { r }
}

#[inline(always)]
pub const fn lmp_limit(depth: i32, improving: bool) -> usize {
    let limit = (5 + depth * depth) as usize;
    if improving { limit } else { limit / 2 + 1 }
}

#[inline(always)]
pub const fn see_prune_margin(depth: i32) -> i32 {
    -104 * depth
}

#[inline(always)]
pub const fn see_quiet_margin(depth: i32) -> i32 {
    -49 * depth
}

#[inline(always)]
pub const fn history_bonus(depth: i32) -> i32 {
    let b = 312 * depth - 250;
    if b < 2009 { b } else { 2009 }
}

/// Our own blitz rating on Lichess.
const RATING: i32 = if cfg!(feature = "big-net") { 2780 } else { 2230 };

/// Trades pieces against an opponent with a higher rating on Lichess.
pub fn style(rating: i32) -> i32 {
    if rating >= RATING + 100 { -60 } else { 0 }
}

#[inline(always)]
pub const fn soft_limit(time: u32, inc: u32) -> u32 {
    time / if cfg!(feature = "big-net") { 28 } else { 45 } + inc * 3 / 4
}

#[inline(always)]
pub const fn hard_limit(time: u32, soft: u32) -> u32 {
    let s = soft as u64 * 37 / 10;
    let t = time / 4;
    if s < t as u64 { s as u32 } else { t }
}

/// Soft limit by how many depths in a row had the same best move, its percentage of the nodes and the drop in score.
#[inline(always)]
pub fn scaled_soft(soft: u32, stable: u32, share: u32, drop: i32) -> u32 {
    let percent = [248, 162, 120, 88, 71, 54][stable.min(5) as usize];
    let scaled = soft as u64 * percent / 100 * (163 - share as u64) / 100;
    (scaled * (100 + (drop * 24 / 25).clamp(-15, 50)) as u64 / 100).min(u32::MAX as u64) as u32
}

/// Natural logarithm of the index, times 1024.
#[rustfmt::skip]
const LN: [i32; 64] = [
    0, 0, 710, 1125, 1420, 1648, 1835, 1993, 2129, 2250, 2358, 2455, 2545, 2627, 2702, 2773,
    2839, 2901, 2960, 3015, 3068, 3118, 3165, 3211, 3254, 3296, 3336, 3375, 3412, 3448, 3483, 3516,
    3549, 3580, 3611, 3641, 3670, 3698, 3725, 3751, 3777, 3803, 3827, 3851, 3875, 3898, 3921, 3943,
    3964, 3985, 4006, 4026, 4046, 4066, 4085, 4104, 4122, 4140, 4158, 4175, 4193, 4210, 4226, 4243,
];
